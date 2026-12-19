//! Lectura liviana del manifiesto C2PA para mostrar qué contiene.
//!
//! El manifiesto está en CBOR dentro de cajas JUMBF. No hace falta
//! decodificarlo entero: basta con buscar algunas claves conocidas y leer el
//! texto que les sigue.

use regex::bytes::Regex;
use std::sync::LazyLock;

/// Lo que se puede contar de un manifiesto C2PA.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InfoC2pa {
    /// Cuántos manifiestos (ediciones firmadas) hay.
    pub ediciones: usize,
    /// Herramientas que dejaron registro, por ejemplo "Generate Fill".
    pub herramientas: Vec<String>,
    /// Quién firmó, por ejemplo "Adobe Firefly".
    pub firmante: Option<String>,
    /// Tipo de origen de IPTC, por ejemplo `compositeWithTrainedAlgorithmicMedia`.
    pub tipo: Option<String>,
    /// Acciones registradas, en orden de fecha.
    pub historial: Vec<Accion>,
}

/// Una acción del manifiesto, por ejemplo una edición con "Generate Fill".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Accion {
    /// Nombre C2PA, por ejemplo `c2pa.edited`.
    pub accion: String,
    /// Fecha y hora UTC, por ejemplo "2026-12-09 23:47:40".
    pub cuando: Option<String>,
    pub herramienta: Option<String>,
}

/// "Generate Fill 1" → "Generate Fill"
fn sin_numero(h: &str) -> String {
    h.trim_end_matches(|c: char| c.is_ascii_digit()).trim().to_string()
}

/// "2026-12-09T23:47:40.003Z" → "2026-12-09 23:47:40"
fn fecha_corta(f: &str) -> String {
    f.get(..19).map(|s| s.replacen('T', " ", 1)).unwrap_or_else(|| f.to_string())
}

/// Recorre las acciones (`action`, `when`, `softwareAgent`) del manifiesto.
fn historial(d: &[u8]) -> Vec<Accion> {
    let k_accion = clave_cbor("action");
    let k_cuando = clave_cbor("when");
    let k_agente = clave_cbor("softwareAgent");
    let k_nombre = clave_cbor("name");
    let inicios: Vec<usize> = posiciones(d, &k_accion).collect();
    let mut v: Vec<Accion> = Vec::new();
    for (n, &p) in inicios.iter().enumerate() {
        let Some((accion, fin)) = texto_cbor(d, p + k_accion.len()) else { continue };
        if !accion.starts_with("c2pa.") {
            continue;
        }
        // Lo que sigue hasta la próxima acción pertenece a esta.
        let limite = inicios.get(n + 1).copied().unwrap_or(d.len()).min(fin + 600);
        let tramo = &d[fin..limite];
        let cuando = posiciones(tramo, &k_cuando)
            .next()
            .and_then(|q| texto_cbor(tramo, q + k_cuando.len()))
            .map(|(t, _)| fecha_corta(&t));
        let herramienta = posiciones(tramo, &k_agente).next().and_then(|q| {
            let i = q + k_agente.len();
            if let Some((t, _)) = texto_cbor(tramo, i) {
                return Some(sin_numero(&t));
            }
            let ventana = &tramo[i..tramo.len().min(i + 80)];
            let r = posiciones(ventana, &k_nombre).next()?;
            texto_cbor(ventana, r + k_nombre.len()).map(|(t, _)| sin_numero(&t))
        });
        let a = Accion { accion, cuando, herramienta };
        if !v.contains(&a) {
            v.push(a);
        }
    }
    v.sort_by(|a, b| a.cuando.cmp(&b.cuando));
    v
}

static RE_MANIFIESTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"urn:(?:c2pa|uuid):[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
        .unwrap()
});

/// Firmantes conocidos, del más específico al más general.
const FIRMANTES: &[&str] = &[
    "Adobe Firefly",
    "Adobe",
    "OpenAI",
    "Google",
    "Microsoft",
    "Samsung",
    "Truepic",
    "Leica",
    "Sony",
    "Nikon",
    "Canon",
];

/// Lee un texto CBOR en `i`. Devuelve el texto y dónde termina.
fn texto_cbor(d: &[u8], i: usize) -> Option<(String, usize)> {
    // Puede venir precedido de una etiqueta CBOR (p. ej. 0xC0 = fecha y hora).
    let i = match *d.get(i)? {
        0xC0..=0xD7 => i + 1,
        0xD8 => i + 2,
        _ => i,
    };
    let b = *d.get(i)?;
    let (largo, inicio) = match b {
        0x60..=0x77 => ((b - 0x60) as usize, i + 1),
        0x78 => (*d.get(i + 1)? as usize, i + 2),
        0x79 => (u16::from_be_bytes([*d.get(i + 1)?, *d.get(i + 2)?]) as usize, i + 3),
        _ => return None,
    };
    let bytes = d.get(inicio..inicio + largo)?;
    Some((String::from_utf8(bytes.to_vec()).ok()?, inicio + largo))
}

/// La clave tal como se codifica en CBOR (cabecera + texto).
fn clave_cbor(clave: &str) -> Vec<u8> {
    let mut v = if clave.len() < 24 {
        vec![0x60 + clave.len() as u8]
    } else {
        vec![0x78, clave.len() as u8]
    };
    v.extend_from_slice(clave.as_bytes());
    v
}

fn posiciones<'a>(d: &'a [u8], aguja: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    d.windows(aguja.len())
        .enumerate()
        .filter(move |(_, w)| *w == aguja)
        .map(|(i, _)| i)
}

/// Valores de texto que siguen a una clave. Si el valor es un mapa,
/// busca dentro su clave `name`.
fn valores(d: &[u8], clave: &str) -> Vec<String> {
    let k = clave_cbor(clave);
    let nombre = clave_cbor("name");
    let mut v = Vec::new();
    for p in posiciones(d, &k) {
        let i = p + k.len();
        if let Some((t, _)) = texto_cbor(d, i) {
            v.push(t);
        } else if matches!(d.get(i), Some(0xA0..=0xB7)) {
            // Mapa: busca "name" en los siguientes bytes.
            let ventana = &d[i..d.len().min(i + 80)];
            if let Some(q) = posiciones(ventana, &nombre).next()
                && let Some((t, _)) = texto_cbor(ventana, q + nombre.len())
            {
                v.push(t);
            }
        }
    }
    v
}

pub fn info(datos: &[u8]) -> InfoC2pa {
    if datos.is_empty() {
        return InfoC2pa::default();
    }
    let mut manifiestos: Vec<&[u8]> = RE_MANIFIESTO.find_iter(datos).map(|m| m.as_bytes()).collect();
    manifiestos.sort();
    manifiestos.dedup();

    let mut herramientas: Vec<String> = Vec::new();
    for h in valores(datos, "softwareAgent") {
        let h = sin_numero(&h);
        if !h.is_empty() && !herramientas.contains(&h) {
            herramientas.push(h);
        }
    }

    let tipo = valores(datos, "digitalSourceType")
        .into_iter()
        .filter_map(|u| u.rsplit('/').next().map(str::to_string))
        .next();

    let firmante = FIRMANTES
        .iter()
        .find(|f| posiciones(datos, f.as_bytes()).next().is_some())
        .map(|f| f.to_string());

    InfoC2pa { ediciones: manifiestos.len().max(1), herramientas, firmante, tipo, historial: historial(datos) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Un trozo de manifiesto con la misma forma que los de Photoshop.
    pub fn manifiesto_de_prueba() -> Vec<u8> {
        let mut d = b"jumbjumdc2pa urn:c2pa:923d7b0e-018c-484a-8801-40f8fd71c461 ".to_vec();
        d.extend(clave_cbor("action"));
        d.extend(clave_cbor("c2pa.edited"));
        d.extend(clave_cbor("when"));
        d.extend([0xC0, 0x78, 27]); // fecha con etiqueta CBOR, como en Photoshop
        d.extend(b"2026-12-09T23:47:40.003286Z");
        d.extend(clave_cbor("softwareAgent"));
        d.push(0xA1);
        d.extend(clave_cbor("name"));
        d.extend(clave_cbor("Generate Fill 1"));
        d.extend(clave_cbor("digitalSourceType"));
        let url = "http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia";
        d.extend([0x78, url.len() as u8]);
        d.extend(url.as_bytes());
        d.extend(clave_cbor("allActionsIncluded"));
        d.extend(b" Adobe Firefly C2PA urn:c2pa:923d7b0e-018c-484a-8801-40f8fd71c461");
        d
    }

    #[test]
    fn lee_herramienta_tipo_y_firmante() {
        let i = info(&manifiesto_de_prueba());
        assert_eq!(i.ediciones, 1);
        assert_eq!(i.herramientas, vec!["Generate Fill".to_string()]);
        assert_eq!(i.tipo.as_deref(), Some("compositeWithTrainedAlgorithmicMedia"));
        assert_eq!(i.firmante.as_deref(), Some("Adobe Firefly"));
        assert_eq!(
            i.historial,
            vec![Accion {
                accion: "c2pa.edited".into(),
                cuando: Some("2026-12-09 23:47:40".into()),
                herramienta: Some("Generate Fill".into()),
            }]
        );
    }
}
