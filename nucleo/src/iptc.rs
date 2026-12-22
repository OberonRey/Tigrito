//! IPTC-IIM: autor y ubicación en el bloque de Photoshop (APP13) de los JPEG.
//!
//! El bloque es una lista de recursos `8BIM`. El recurso 0x0404 guarda los
//! campos IPTC antiguos, que Lightroom y Photoshop escriben además del XMP.
//! Aquí se quitan solo los campos privados; el resto queda igual.

use super::Privados;
use std::ops::Range;

/// Firma de cada segmento APP13 de Photoshop.
pub const FIRMA: &[u8] = b"Photoshop 3.0\0";

const RECURSO_IPTC: u16 = 0x0404;
/// Resumen (MD5) del recurso IPTC: deja de valer cuando este cambia.
const RECURSO_RESUMEN: u16 = 0x0425;

/// Campos del registro 2: autor, cargo y contacto.
const AUTOR: &[u8] = &[80, 85, 118];
/// Campos del registro 2: lugar del contenido, ciudad, barrio, región y país.
const LUGAR: &[u8] = &[26, 27, 90, 92, 95, 100, 101];
const CIUDAD: u8 = 90;

#[derive(Default)]
pub struct Lectura {
    pub privados: Privados,
    pub lugar: Option<String>,
    pub autor: Option<String>,
}

/// Un recurso `8BIM`: rango completo (con relleno) y rango de sus datos.
struct Recurso {
    id: u16,
    todo: Range<usize>,
    datos: Range<usize>,
}

/// Recursos del bloque. Se detiene en el primero inválido.
fn recursos(d: &[u8]) -> Vec<Recurso> {
    let mut v = Vec::new();
    let mut i = 0;
    while let Some(c) = d.get(i..i + 7) {
        if &c[..4] != b"8BIM" {
            break;
        }
        let id = u16::from_be_bytes([c[4], c[5]]);
        // Nombre: largo (1 byte) + texto, relleno a par.
        let nombre = (1 + c[6] as usize).next_multiple_of(2);
        let p = i + 6 + nombre;
        let Some(b) = d.get(p..p + 4) else { break };
        let largo = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let ini = p + 4;
        if largo > d.len() - ini {
            break;
        }
        let fin = ini + largo;
        let siguiente = (fin + (largo & 1)).min(d.len());
        v.push(Recurso { id, todo: i..siguiente, datos: ini..fin });
        i = siguiente;
    }
    v
}

/// Un campo IPTC: registro, número, rango completo y rango del valor.
struct Campo {
    registro: u8,
    numero: u8,
    todo: Range<usize>,
    valor: Range<usize>,
}

impl Campo {
    fn es(&self, numeros: &[u8]) -> bool {
        self.registro == 2 && numeros.contains(&self.numero)
    }
}

fn campos(d: &[u8]) -> Vec<Campo> {
    let mut v = Vec::new();
    let mut i = 0;
    while let Some(c) = d.get(i..i + 5) {
        if c[0] != 0x1C {
            break;
        }
        let corto = u16::from_be_bytes([c[3], c[4]]) as usize;
        let mut ini = i + 5;
        let largo = if corto & 0x8000 == 0 {
            corto
        } else {
            // Campo extendido: los 15 bits bajos dicen cuántos bytes ocupa el largo.
            let n = corto & 0x7FFF;
            let Some(b) = d.get(ini..ini + n).filter(|_| (1..=4).contains(&n)) else { break };
            ini += n;
            b.iter().fold(0u32, |a, &x| (a << 8) | x as u32) as usize
        };
        if largo > d.len() - ini {
            break;
        }
        v.push(Campo { registro: c[1], numero: c[2], todo: i..ini + largo, valor: ini..ini + largo });
        i = ini + largo;
    }
    v
}

/// UTF-8 si es válido; si no, Latin-1 (lo habitual en archivos antiguos).
fn texto(b: &[u8]) -> String {
    let s = match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    };
    s.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()
}

/// Datos privados del bloque (los segmentos APP13 unidos, sin su firma).
pub fn leer(bloque: &[u8]) -> Lectura {
    let mut l = Lectura::default();
    for r in recursos(bloque).iter().filter(|r| r.id == RECURSO_IPTC) {
        let iim = &bloque[r.datos.clone()];
        let mut ciudad = None;
        for c in campos(iim) {
            let valor = texto(&iim[c.valor.clone()]);
            if valor.is_empty() {
                continue;
            }
            if c.es(AUTOR) {
                l.privados.autor = true;
                l.autor.get_or_insert(valor);
            } else if c.es(LUGAR) {
                l.privados.gps = true;
                if c.numero == CIUDAD {
                    ciudad.get_or_insert(valor.clone());
                }
                l.lugar.get_or_insert(valor);
            }
        }
        // La ciudad es más clara que el país o la región.
        l.lugar = ciudad.or(l.lugar);
    }
    l
}

/// El bloque sin el autor ni la ubicación, o `None` si no hay nada que quitar.
pub fn limpiar(bloque: &[u8]) -> Option<Vec<u8>> {
    if !leer(bloque).privados.alguno() {
        return None;
    }
    let mut salida = Vec::with_capacity(bloque.len());
    let mut fin = 0;
    for r in recursos(bloque) {
        fin = r.todo.end;
        match r.id {
            RECURSO_RESUMEN => {}
            RECURSO_IPTC => {
                let iim = &bloque[r.datos.clone()];
                let mut nuevo = Vec::with_capacity(iim.len());
                let mut desde = 0;
                for c in campos(iim).iter().filter(|c| c.es(AUTOR) || c.es(LUGAR)) {
                    nuevo.extend_from_slice(&iim[desde..c.todo.start]);
                    desde = c.todo.end;
                }
                nuevo.extend_from_slice(&iim[desde..]);
                // Cabecera igual (firma, id y nombre), con el largo nuevo.
                salida.extend_from_slice(&bloque[r.todo.start..r.datos.start - 4]);
                salida.extend_from_slice(&(nuevo.len() as u32).to_be_bytes());
                salida.extend_from_slice(&nuevo);
                if nuevo.len() % 2 == 1 {
                    salida.push(0);
                }
            }
            _ => salida.extend_from_slice(&bloque[r.todo]),
        }
    }
    salida.extend_from_slice(&bloque[fin..]);
    Some(salida)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn campo(numero: u8, valor: &[u8]) -> Vec<u8> {
        let mut v = vec![0x1C, 2, numero];
        v.extend((valor.len() as u16).to_be_bytes());
        v.extend(valor);
        v
    }

    pub fn recurso(id: u16, datos: &[u8]) -> Vec<u8> {
        let mut v = b"8BIM".to_vec();
        v.extend(id.to_be_bytes());
        v.extend([0, 0]);
        v.extend((datos.len() as u32).to_be_bytes());
        v.extend(datos);
        if datos.len() % 2 == 1 {
            v.push(0);
        }
        v
    }

    #[test]
    fn quita_solo_autor_y_lugar() {
        let titulo = campo(5, b"Boda");
        let iim = [campo(80, b"Nicol\xe1s"), titulo.clone(), campo(101, b"Chile"), campo(90, b"Olmu\xc3\xa9")].concat();
        let resolucion = recurso(0x03ED, &[1; 16]);
        let bloque = [resolucion.clone(), recurso(RECURSO_IPTC, &iim), recurso(RECURSO_RESUMEN, &[9; 16])].concat();
        let l = leer(&bloque);
        assert_eq!((l.autor.as_deref(), l.lugar.as_deref()), (Some("Nicolás"), Some("Olmué")));
        // Se va el resumen, que ya no corresponde; lo demás queda igual.
        let limpio = limpiar(&bloque).unwrap();
        assert_eq!(limpio, [resolucion, recurso(RECURSO_IPTC, &titulo)].concat());
        assert!(limpiar(&limpio).is_none());
    }

    #[test]
    fn tolera_bloques_danados() {
        let bueno = recurso(RECURSO_IPTC, &[campo(80, b"Ana"), campo(90, b"Lima")].concat());
        for n in 0..bueno.len() {
            let _ = limpiar(&bueno[..n]);
        }
        let mut malo = bueno.clone();
        malo[8..12].fill(0xFF);
        assert!(limpiar(&malo).is_none());
    }
}
