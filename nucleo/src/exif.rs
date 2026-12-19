//! Lectura y limpieza de EXIF (estructura TIFF).
//!
//! La limpieza de privacidad se hace "en sitio", sin cambiar el largo de los
//! datos: se quitan las entradas de la tabla (IFD) y se ponen a cero sus valores.
//! Así ningún desplazamiento del archivo cambia.

use super::{Pista, Privados, xmp::RE_GENERADOR};

const GPS_IFD: u16 = 0x8825;
const EXIF_IFD: u16 = 0x8769;
const MAKE: u16 = 0x010F;
const MODEL: u16 = 0x0110;
const ARTIST: u16 = 0x013B;
const XP_AUTHOR: u16 = 0x9C9D;
const FECHA_ORIGINAL: u16 = 0x9003;
const DUENO: u16 = 0xA430;
const SERIE_CUERPO: u16 = 0xA431;
const MODELO_OBJETIVO: u16 = 0xA434;
const SERIE_OBJETIVO: u16 = 0xA435;
const GPS_LATITUD: u16 = 0x0002;
const GPS_LONGITUD: u16 = 0x0004;

const AUTOR_IFD0: [u16; 2] = [ARTIST, XP_AUTHOR];
const PRIVADOS_EXIF: [u16; 3] = [DUENO, SERIE_CUERPO, SERIE_OBJETIVO];

#[derive(Debug, Clone, Copy)]
struct Entrada {
    /// Posición de la entrada (12 bytes) dentro del TIFF.
    pos: usize,
    tag: u16,
    tipo: u16,
    cuenta: u32,
}

struct Tiff<'a> {
    d: &'a [u8],
    le: bool,
}

impl<'a> Tiff<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let le = match d.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Self { d, le })
    }

    fn u16(&self, p: usize) -> Option<u16> {
        let b: [u8; 2] = self.d.get(p..p + 2)?.try_into().ok()?;
        Some(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    fn u32(&self, p: usize) -> Option<u32> {
        let b: [u8; 4] = self.d.get(p..p + 4)?.try_into().ok()?;
        Some(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    fn ifd0(&self) -> Option<usize> {
        self.u32(4).map(|v| v as usize)
    }

    fn entradas(&self, ifd: usize) -> Option<Vec<Entrada>> {
        let n = self.u16(ifd)? as usize;
        if n > 1000 || ifd + 2 + n * 12 + 4 > self.d.len() {
            return None;
        }
        (0..n)
            .map(|i| {
                let pos = ifd + 2 + i * 12;
                Some(Entrada {
                    pos,
                    tag: self.u16(pos)?,
                    tipo: self.u16(pos + 2)?,
                    cuenta: self.u32(pos + 4)?,
                })
            })
            .collect()
    }

    /// Dónde están los valores de una entrada (dentro de ella o en otra parte).
    fn valor(&self, e: &Entrada) -> Option<std::ops::Range<usize>> {
        let tam = match e.tipo {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 | 13 => 4,
            5 | 10 | 12 => 8,
            _ => return None,
        };
        let total = tam * e.cuenta as usize;
        let inicio = if total <= 4 { e.pos + 8 } else { self.u32(e.pos + 8)? as usize };
        let fin = inicio.checked_add(total)?;
        (fin <= self.d.len()).then_some(inicio..fin)
    }

    fn texto(&self, ifd: usize, tag: u16) -> Option<String> {
        let e = self.entradas(ifd)?.into_iter().find(|e| e.tag == tag)?;
        let bytes = &self.d[self.valor(&e)?];
        let texto = if (0x9C9B..=0x9C9F).contains(&e.tag) {
            // XPAuthor está en UTF-16LE.
            let u: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        };
        let texto = texto.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
        (!texto.is_empty()).then_some(texto)
    }

    fn sub_ifd(&self, ifd: usize, tag: u16) -> Option<usize> {
        let e = self.entradas(ifd)?.into_iter().find(|e| e.tag == tag)?;
        self.u32(e.pos + 8).map(|v| v as usize)
    }
}

/// Datos descriptivos para mostrar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Descripcion {
    pub camara: Option<String>,
    pub objetivo: Option<String>,
    pub fecha: Option<String>,
    /// Coordenadas, por ejemplo "-33.0333, -71.6167".
    pub gps: Option<String>,
    pub serie: Option<String>,
    pub autor: Option<String>,
}

impl Tiff<'_> {
    /// Grados decimales a partir de 3 racionales (grados, minutos, segundos).
    fn coordenada(&self, ifd: usize, tag: u16, tag_ref: u16) -> Option<f64> {
        let e = self.entradas(ifd)?.into_iter().find(|e| e.tag == tag && e.tipo == 5 && e.cuenta >= 3)?;
        let r = self.valor(&e)?;
        let racional = |i: usize| -> Option<f64> {
            let num = self.u32(r.start + i * 8)? as f64;
            let den = self.u32(r.start + i * 8 + 4)? as f64;
            Some(if den == 0.0 { 0.0 } else { num / den })
        };
        let grados = racional(0)? + racional(1)? / 60.0 + racional(2)? / 3600.0;
        let negativo = matches!(self.texto(ifd, tag_ref).as_deref(), Some("S") | Some("W"));
        Some(if negativo { -grados } else { grados })
    }
}

pub fn descripcion(tiff: &[u8]) -> Descripcion {
    let Some(t) = Tiff::new(tiff) else { return Descripcion::default() };
    let Some(ifd0) = t.ifd0() else { return Descripcion::default() };
    let marca = t.texto(ifd0, MAKE);
    let modelo = t.texto(ifd0, MODEL);
    let camara = match (marca, modelo) {
        // Muchas cámaras repiten la marca en el modelo ("Canon" + "Canon EOS R5").
        (Some(ma), Some(mo)) if mo.to_lowercase().starts_with(&ma.to_lowercase()) => Some(mo),
        (Some(ma), Some(mo)) => Some(format!("{ma} {mo}")),
        (ma, mo) => mo.or(ma),
    };
    let exif = t.sub_ifd(ifd0, EXIF_IFD);
    let objetivo = exif.and_then(|e| t.texto(e, MODELO_OBJETIVO));
    let fecha = exif.and_then(|e| t.texto(e, FECHA_ORIGINAL)).map(|f| {
        // "2026:12:05 19:07:33" → "2026-12-05 19:07"
        let f = f.replacen(':', "-", 2);
        f.get(..16).map(str::to_string).unwrap_or(f)
    });
    let gps = t.sub_ifd(ifd0, GPS_IFD).and_then(|g| {
        let lat = t.coordenada(g, GPS_LATITUD, 0x0001)?;
        let lon = t.coordenada(g, GPS_LONGITUD, 0x0003)?;
        Some(format!("{lat:.4}, {lon:.4}"))
    });
    let serie = exif.and_then(|e| t.texto(e, SERIE_CUERPO).or_else(|| t.texto(e, SERIE_OBJETIVO)));
    let autor = AUTOR_IFD0
        .iter()
        .find_map(|&tag| t.texto(ifd0, tag))
        .or_else(|| exif.and_then(|e| t.texto(e, DUENO)));
    Descripcion { camara, objetivo, fecha, gps, serie, autor }
}

/// Nombres de generadores de IA en los campos de texto del EXIF.
pub fn pistas(tiff: &[u8]) -> Vec<Pista> {
    const CAMPOS_IFD0: [(u16, &str); 4] =
        [(0x0131, "Software"), (0x010E, "ImageDescription"), (0x9C9C, "XPComment"), (0x9C9F, "XPSubject")];
    const COMENTARIO: u16 = 0x9286;
    let Some(t) = Tiff::new(tiff) else { return Vec::new() };
    let Some(ifd0) = t.ifd0() else { return Vec::new() };
    let mut textos: Vec<(&str, String)> =
        CAMPOS_IFD0.iter().filter_map(|&(tag, nombre)| t.texto(ifd0, tag).map(|v| (nombre, v))).collect();
    if let Some(exif) = t.sub_ifd(ifd0, EXIF_IFD)
        && let Some(v) = t.texto(exif, COMENTARIO)
    {
        // UserComment empieza con 8 bytes que indican el juego de caracteres.
        let v = v.get(8..).unwrap_or("").trim_matches(|c: char| c == '\0' || c.is_whitespace());
        textos.push(("UserComment", v.to_string()));
    }
    textos
        .into_iter()
        .filter(|(_, v)| RE_GENERADOR.is_match(v.as_bytes()))
        .map(|(campo, valor)| Pista { campo: campo.into(), valor })
        .collect()
}

/// Orientación EXIF (1 = normal, 3 = 180°, 6 = 90° horario, 8 = 90° antihorario).
pub fn orientacion(tiff: &[u8]) -> u16 {
    const ORIENTACION: u16 = 0x0112;
    let Some(t) = Tiff::new(tiff) else { return 1 };
    t.ifd0()
        .and_then(|ifd0| t.entradas(ifd0))
        .and_then(|e| e.into_iter().find(|e| e.tag == ORIENTACION))
        .and_then(|e| t.u16(e.pos + 8))
        .unwrap_or(1)
}

pub fn privados(tiff: &[u8]) -> Privados {
    let mut p = Privados::default();
    let Some(t) = Tiff::new(tiff) else { return p };
    let Some(ifd0) = t.ifd0() else { return p };
    if let Some(gps) = t.sub_ifd(ifd0, GPS_IFD)
        && let Some(entradas) = t.entradas(gps)
    {
        p.gps = entradas.iter().any(|e| e.tag == GPS_LATITUD || e.tag == GPS_LONGITUD);
    }
    p.autor = AUTOR_IFD0.iter().any(|&tag| t.texto(ifd0, tag).is_some());
    if let Some(exif) = t.sub_ifd(ifd0, EXIF_IFD) {
        p.serie = [SERIE_CUERPO, SERIE_OBJETIVO].iter().any(|&tag| t.texto(exif, tag).is_some());
        p.autor |= t.texto(exif, DUENO).is_some();
    }
    p
}

/// ¿El EXIF solo contiene la orientación (o nada)? Así queda tras la limpieza
/// profunda, y no cuenta como metadato.
pub fn solo_orientacion(tiff: &[u8]) -> bool {
    const ORIENTACION: u16 = 0x0112;
    let Some(t) = Tiff::new(tiff) else { return false };
    let Some(ifd0) = t.ifd0() else { return false };
    let Some(entradas) = t.entradas(ifd0) else { return false };
    let siguiente = t.u32(ifd0 + 2 + entradas.len() * 12).unwrap_or(0);
    siguiente == 0 && entradas.iter().all(|e| e.tag == ORIENTACION)
}

/// Un EXIF mínimo que solo guarda la orientación de la foto.
pub fn tiff_solo_orientacion(orientacion: u16) -> Vec<u8> {
    let mut v = b"II*\0".to_vec();
    v.extend_from_slice(&8u32.to_le_bytes()); // IFD0 en el byte 8
    v.extend_from_slice(&1u16.to_le_bytes()); // 1 entrada
    v.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
    v.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    v.extend_from_slice(&1u32.to_le_bytes()); // 1 valor
    v.extend_from_slice(&orientacion.to_le_bytes());
    v.extend_from_slice(&[0, 0]);
    v.extend_from_slice(&0u32.to_le_bytes()); // sin IFD siguiente
    v
}

/// Vacía el EXIF sin mover bytes: pone a cero todas las tablas y sus valores
/// (IFD0, Exif, GPS, Interop e IFD1 con su miniatura) y deja IFD0 sin entradas.
pub fn vaciar_en_sitio(tiff: &mut [u8]) -> bool {
    const INTEROP: u16 = 0xA005;
    const MINIATURA: u16 = 0x0201;
    const LARGO_MINIATURA: u16 = 0x0202;
    let (ifd0, rangos) = {
        let Some(t) = Tiff::new(tiff) else { return false };
        let Some(ifd0) = t.ifd0() else { return false };
        let Some(e0) = t.entradas(ifd0) else { return false };
        let mut ifds = vec![ifd0];
        if let Some(ifd1) = t.u32(ifd0 + 2 + e0.len() * 12).map(|v| v as usize).filter(|&v| v != 0) {
            ifds.push(ifd1);
        }
        for tag in [EXIF_IFD, GPS_IFD] {
            if let Some(sub) = t.sub_ifd(ifd0, tag) {
                ifds.push(sub);
            }
        }
        if let Some(sub) = t.sub_ifd(ifd0, EXIF_IFD).and_then(|e| t.sub_ifd(e, INTEROP)) {
            ifds.push(sub);
        }
        let mut rangos = Vec::new();
        for &ifd in &ifds {
            let Some(entradas) = t.entradas(ifd) else { continue };
            for e in &entradas {
                if let Some(r) = t.valor(e) {
                    rangos.push(r);
                }
            }
            // Miniatura JPEG de IFD1.
            let buscar = |tag: u16| entradas.iter().find(|e| e.tag == tag).and_then(|e| t.u32(e.pos + 8));
            if let (Some(ini), Some(largo)) = (buscar(MINIATURA), buscar(LARGO_MINIATURA)) {
                let (ini, largo) = (ini as usize, largo as usize);
                if ini.checked_add(largo).is_some_and(|f| f <= tiff.len()) {
                    rangos.push(ini..ini + largo);
                }
            }
            rangos.push(ifd..ifd + 2 + entradas.len() * 12 + 4);
        }
        (ifd0, rangos)
    };
    for r in rangos {
        tiff[r].fill(0);
    }
    // IFD0 queda con 0 entradas y sin IFD siguiente.
    tiff[ifd0..ifd0 + 6].fill(0);
    true
}

/// Quita del TIFF la ubicación GPS, los números de serie y el autor.
/// Devuelve `true` si cambió algo. Si la estructura no es válida, no toca nada.
pub fn limpiar_privados(tiff: &mut [u8]) -> bool {
    let (ifd0, exif, gps) = {
        let Some(t) = Tiff::new(tiff) else { return false };
        let Some(ifd0) = t.ifd0() else { return false };
        if t.entradas(ifd0).is_none() {
            return false;
        }
        (ifd0, t.sub_ifd(ifd0, EXIF_IFD), t.sub_ifd(ifd0, GPS_IFD))
    };
    let mut cambio = false;

    // GPS: se borran sus valores y su tabla, y luego el puntero desde IFD0.
    if let Some(gps) = gps {
        let t = Tiff::new(tiff).unwrap();
        if let Some(entradas) = t.entradas(gps) {
            let rangos: Vec<_> = entradas.iter().filter_map(|e| t.valor(e)).collect();
            let tabla = gps..gps + 2 + entradas.len() * 12 + 4;
            for r in rangos {
                tiff[r].fill(0);
            }
            tiff[tabla].fill(0);
        }
        cambio |= quitar_entradas(tiff, ifd0, &[GPS_IFD]);
    }
    cambio |= quitar_entradas(tiff, ifd0, &AUTOR_IFD0);
    if let Some(exif) = exif {
        cambio |= quitar_entradas(tiff, exif, &PRIVADOS_EXIF);
    }
    cambio
}

/// Quita de una tabla IFD las entradas con esos tags y pone a cero sus valores.
fn quitar_entradas(tiff: &mut [u8], ifd: usize, tags: &[u16]) -> bool {
    let mut cambio = false;
    loop {
        let t = Tiff::new(tiff).unwrap();
        let Some(entradas) = t.entradas(ifd) else { return cambio };
        let Some(i) = entradas.iter().position(|e| tags.contains(&e.tag)) else { return cambio };
        let e = entradas[i];
        let valor = if e.tag == GPS_IFD || e.tag == EXIF_IFD { None } else { t.valor(&e) };
        let n = entradas.len();
        let le = t.le;

        if let Some(r) = valor {
            tiff[r].fill(0);
        }
        // Sube las entradas siguientes y el puntero al siguiente IFD 12 bytes.
        let desde = e.pos + 12;
        let hasta = ifd + 2 + n * 12 + 4;
        tiff.copy_within(desde..hasta, e.pos);
        tiff[hasta - 12..hasta].fill(0);
        let nuevo = (n - 1) as u16;
        let b = if le { nuevo.to_le_bytes() } else { nuevo.to_be_bytes() };
        tiff[ifd..ifd + 2].copy_from_slice(&b);
        cambio = true;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Construye un TIFF little-endian con IFD0 (Make, Model, Artist, punteros),
    /// un IFD Exif (serie y fecha) y un IFD GPS.
    pub fn tiff_de_prueba() -> Vec<u8> {
        let mut d = vec![0u8; 400];
        d[..4].copy_from_slice(b"II*\0");
        d[4..8].copy_from_slice(&8u32.to_le_bytes());
        let escribir = |d: &mut Vec<u8>, pos: usize, tag: u16, tipo: u16, cuenta: u32, valor: u32| {
            d[pos..pos + 2].copy_from_slice(&tag.to_le_bytes());
            d[pos + 2..pos + 4].copy_from_slice(&tipo.to_le_bytes());
            d[pos + 4..pos + 8].copy_from_slice(&cuenta.to_le_bytes());
            d[pos + 8..pos + 12].copy_from_slice(&valor.to_le_bytes());
        };
        let poner = |d: &mut Vec<u8>, pos: usize, s: &[u8]| d[pos..pos + s.len()].copy_from_slice(s);
        // IFD0 en 8: 5 entradas → termina en 8+2+60+4 = 74
        d[8..10].copy_from_slice(&5u16.to_le_bytes());
        escribir(&mut d, 10, MAKE, 2, 5, 200);
        escribir(&mut d, 22, MODEL, 2, 10, 210);
        escribir(&mut d, 34, ARTIST, 2, 8, 230);
        escribir(&mut d, 46, EXIF_IFD, 4, 1, 100);
        escribir(&mut d, 58, GPS_IFD, 4, 1, 150);
        d[70..74].copy_from_slice(&0u32.to_le_bytes());
        poner(&mut d, 200, b"SONY\0");
        poner(&mut d, 210, b"ILCE-7RM4\0");
        poner(&mut d, 230, b"Nicolas\0");
        // Exif IFD en 100: 2 entradas
        d[100..102].copy_from_slice(&2u16.to_le_bytes());
        escribir(&mut d, 102, FECHA_ORIGINAL, 2, 20, 250);
        escribir(&mut d, 114, SERIE_CUERPO, 2, 8, 280);
        poner(&mut d, 250, b"2026:12:05 19:07:33\0");
        poner(&mut d, 280, b"5012345\0");
        // GPS IFD en 150: latitud (3 racionales = 24 bytes)
        d[150..152].copy_from_slice(&1u16.to_le_bytes());
        escribir(&mut d, 152, GPS_LATITUD, 5, 3, 300);
        poner(&mut d, 300, &[33, 0, 0, 0, 1, 0, 0, 0, 26, 0, 0, 0, 1, 0, 0, 0, 30, 0, 0, 0, 1, 0, 0, 0]);
        d
    }

    #[test]
    fn lee_descripcion_y_privados() {
        let t = tiff_de_prueba();
        let d = descripcion(&t);
        assert_eq!(d.camara.as_deref(), Some("SONY ILCE-7RM4"));
        assert_eq!(d.fecha.as_deref(), Some("2026-12-05 19:07"));
        assert_eq!(d.gps, None); // el TIFF de prueba solo tiene latitud
        assert_eq!(d.serie.as_deref(), Some("5012345"));
        assert_eq!(d.autor.as_deref(), Some("Nicolas"));
        assert_eq!(privados(&t), Privados { gps: true, serie: true, autor: true });
    }

    #[test]
    fn vacia_todo_sin_cambiar_el_largo() {
        let mut t = tiff_de_prueba();
        let largo = t.len();
        assert!(!solo_orientacion(&t));
        assert!(vaciar_en_sitio(&mut t));
        assert_eq!(t.len(), largo);
        assert!(solo_orientacion(&t));
        assert_eq!(descripcion(&t), Descripcion::default());
        assert!(t[8..].iter().all(|&b| b == 0));
    }

    #[test]
    fn exif_minimo_de_orientacion() {
        let t = tiff_solo_orientacion(6);
        assert!(solo_orientacion(&t));
        assert_eq!(orientacion(&t), 6);
    }

    #[test]
    fn limpia_privados_sin_cambiar_el_largo() {
        let mut t = tiff_de_prueba();
        let largo = t.len();
        assert!(limpiar_privados(&mut t));
        assert_eq!(t.len(), largo);
        assert_eq!(privados(&t), Privados::default());
        // Lo demás sigue intacto.
        let d = descripcion(&t);
        assert_eq!(d.camara.as_deref(), Some("SONY ILCE-7RM4"));
        assert_eq!(d.fecha.as_deref(), Some("2026-12-05 19:07"));
        // Ni la serie, ni el nombre, ni la latitud quedan en los bytes.
        let texto = String::from_utf8_lossy(&t);
        assert!(!texto.contains("5012345") && !texto.contains("Nicolas"));
        assert!(t[300..324].iter().all(|&b| b == 0));
        // Una segunda pasada no cambia nada.
        assert!(!limpiar_privados(&mut t));
    }
}
