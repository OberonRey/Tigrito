//! Video MP4 / MOV / M4V (ISO BMFF y QuickTime).
//!
//! Igual que en HEIF, los datos se referencian por posición absoluta (tablas
//! `stco`/`co64`), así que todo se cambia **sin mover bytes**:
//! - Las cajas `uuid` de C2PA pasan a ser cajas `free` (relleno) a cero.
//! - El XMP se limpia en su sitio, con el mismo largo.
//! - La ubicación de QuickTime (`©xyz` y las claves
//!   `com.apple.quicktime.location.*`) se borra a cero.
//!
//! Los videos pueden pesar varios GB: no se cargan enteros. Solo se leen las
//! cajas de metadatos (`moov` y las `uuid` de primer nivel) y la limpieza se
//! expresa como una lista de [`Parche`]s que se escriben sobre una copia.

use super::{Error, Opciones, Partes, Privados, xmp};
use std::io::{Read, Seek, SeekFrom};

const UUID_C2PA: [u8; 16] = [
    0xd8, 0xfe, 0xc3, 0xd6, 0x1b, 0x0e, 0x48, 0x3c, 0x92, 0x97, 0x58, 0x28, 0x87, 0x7e, 0xc4, 0x81,
];
const UUID_XMP: [u8; 16] = [
    0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf, 0xac,
];

/// Límite para leer cajas de metadatos en memoria.
const MAX_METADATOS: u64 = 512 * 1024 * 1024;

/// Cajas con las que puede empezar un QuickTime antiguo sin `ftyp`.
const INICIOS_QT: &[&[u8; 4]] = &[b"moov", b"mdat", b"wide", b"free", b"skip", b"pnot"];

/// `Some(true)` si es MOV (QuickTime), `Some(false)` si es MP4/M4V, `None` si no es video.
/// HEIF/AVIF también son ISO BMFF: se descartan antes de llamar a esta función.
pub fn tipo(d: &[u8]) -> Option<bool> {
    if d.len() < 12 {
        return None;
    }
    if &d[4..8] == b"ftyp" {
        return Some(&d[8..12] == b"qt  ");
    }
    INICIOS_QT.iter().any(|t| &d[4..8] == *t).then_some(true)
}

/// Un cambio a escribir sobre el archivo: `bytes` en la posición `posicion`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parche {
    pub posicion: u64,
    pub bytes: Vec<u8>,
}

/// Pone `bytes` en `datos`, que debe ser el archivo completo.
pub fn aplicar(datos: &mut [u8], parches: &[Parche]) -> Result<(), Error> {
    for p in parches {
        let inicio = usize::try_from(p.posicion).map_err(|_| Error::Verificacion)?;
        let fin = inicio.checked_add(p.bytes.len()).ok_or(Error::Verificacion)?;
        datos.get_mut(inicio..fin).ok_or(Error::Verificacion)?.copy_from_slice(&p.bytes);
    }
    Ok(())
}

/// Convierte una caja en relleno (`free`) y pone su contenido a cero.
fn a_relleno(inicio: u64, cabecera: u64, largo: u64) -> Vec<Parche> {
    vec![
        Parche { posicion: inicio + 4, bytes: b"free".to_vec() },
        Parche { posicion: inicio + cabecera, bytes: vec![0; (largo - cabecera) as usize] },
    ]
}

/// Lo que se encontró en el video, con lo necesario para limpiarlo.
#[derive(Default)]
pub struct Escaneo {
    pub partes: Partes,
    /// C2PA → relleno.
    c2pa: Vec<Parche>,
    /// XMP: posición absoluta y contenido original.
    xmps: Vec<(u64, Vec<u8>)>,
    /// Ubicación y autor de QuickTime → a cero.
    privados: Vec<Parche>,
    /// Limpieza profunda: cajas de metadatos → relleno.
    profunda: Vec<Parche>,
}

impl Escaneo {
    /// Los cambios a escribir con estas opciones (en orden).
    pub fn parches(&self, opciones: Opciones) -> Vec<Parche> {
        let mut v = self.c2pa.clone();
        for (posicion, original) in &self.xmps {
            let mut nuevo = original.clone();
            if opciones.profunda {
                nuevo.fill(b' ');
            } else {
                xmp::limpiar_en_sitio(&mut nuevo, opciones.quita_privados());
            }
            if nuevo != *original {
                v.push(Parche { posicion: *posicion, bytes: nuevo });
            }
        }
        if opciones.quita_privados() {
            v.extend(self.privados.iter().cloned());
        }
        if opciones.profunda {
            v.extend(self.profunda.iter().cloned());
        }
        v
    }
}

/// Cabecera de una caja: (largo total, largo de la cabecera, tipo).
fn cabecera(h: &[u8], resto: u64) -> Result<(u64, u64, [u8; 4]), Error> {
    let tipo: [u8; 4] = h[4..8].try_into().unwrap();
    let mut largo = u32::from_be_bytes(h[0..4].try_into().unwrap()) as u64;
    let mut cab = 8;
    if largo == 1 {
        let b = h.get(8..16).ok_or(Error::Danado("caja de video incompleta"))?;
        largo = u64::from_be_bytes(b.try_into().unwrap());
        cab = 16;
    } else if largo == 0 {
        largo = resto;
    }
    if largo < cab || largo > resto {
        return Err(Error::Danado("caja de video inválida"));
    }
    if tipo == *b"uuid" && largo < cab + 16 {
        return Err(Error::Danado("caja uuid inválida"));
    }
    Ok((largo, cab, tipo))
}

fn leer<R: Read + Seek>(r: &mut R, posicion: u64, largo: u64) -> Result<Vec<u8>, Error> {
    if largo > MAX_METADATOS {
        return Err(Error::Danado("metadatos de video demasiado grandes"));
    }
    r.seek(SeekFrom::Start(posicion))?;
    let mut v = vec![0; largo as usize];
    r.read_exact(&mut v)?;
    Ok(v)
}

/// Cajas hijas dentro de un búfer: (inicio, cabecera, fin, tipo). Tolerante:
/// se detiene en la primera caja inválida (QuickTime termina `udta` con ceros).
fn hijas(d: &[u8]) -> Vec<(usize, usize, usize, [u8; 4])> {
    let mut v = Vec::new();
    let mut i = 0;
    while i + 8 <= d.len() {
        let largo = u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as usize;
        let tipo: [u8; 4] = d[i + 4..i + 8].try_into().unwrap();
        let (largo, cab) = if largo == 1 {
            match d.get(i + 8..i + 16) {
                Some(b) => (usize::try_from(u64::from_be_bytes(b.try_into().unwrap())).unwrap_or(usize::MAX), 16),
                None => break,
            }
        } else {
            (largo, 8)
        };
        // Restando no se desborda aunque el archivo declare un largo absurdo.
        if largo < cab || largo > d.len() - i {
            break;
        }
        v.push((i, cab, i + largo, tipo));
        i += largo;
    }
    v
}

/// Dónde empiezan las hijas de una caja `meta`: en ISO es una "full box"
/// (4 bytes de versión antes), en QuickTime no.
fn inicio_meta(contenido: &[u8]) -> usize {
    if contenido.get(4..8) == Some(b"hdlr") { 0 } else { 4 }
}

fn buscar(d: &[u8], aguja: &[u8], desde: usize) -> Option<usize> {
    d.get(desde..)?.windows(aguja.len()).position(|w| w == aguja).map(|p| p + desde)
}

/// Paquetes XMP dentro de un búfer.
fn rangos_xmp(d: &[u8]) -> Vec<std::ops::Range<usize>> {
    let mut v = Vec::new();
    let mut desde = 0;
    while let Some(inicio) = buscar(d, b"<x:xmpmeta", desde) {
        let Some(fin) = buscar(d, b"</x:xmpmeta>", inicio) else { break };
        let fin = fin + b"</x:xmpmeta>".len();
        v.push(inicio..fin);
        desde = fin;
    }
    v
}

/// Texto legible de un valor de QuickTime (UTF-8 sin ceros finales).
fn texto(v: &[u8]) -> Option<String> {
    let s = String::from_utf8_lossy(v).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
    (!s.is_empty()).then_some(s)
}

/// Qué es una clave de QuickTime para Tigrito.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clave {
    Gps,
    Autor,
    Marca,
    Modelo,
    Fecha,
    Otra,
}

fn clave(nombre: &[u8]) -> Clave {
    match nombre {
        n if n.starts_with(b"com.apple.quicktime.location") => Clave::Gps,
        b"com.apple.quicktime.author" | b"com.apple.quicktime.artist" => Clave::Autor,
        b"com.apple.quicktime.make" => Clave::Marca,
        b"com.apple.quicktime.model" => Clave::Modelo,
        b"com.apple.quicktime.creationdate" => Clave::Fecha,
        _ => Clave::Otra,
    }
}

/// Recorre una caja `meta` de QuickTime (`keys` + `ilst`).
fn revisar_meta(d: &[u8], base: u64, e: &mut Escaneo, info: &mut InfoQt) {
    let hijos = hijas(d);
    let mut nombres: Vec<(usize, usize)> = Vec::new(); // rango del nombre de cada clave
    if let Some(&(i, cab, fin, _)) = hijos.iter().find(|h| &h.3 == b"keys") {
        let k = &d[i + cab..fin];
        let mut p = 8; // versión + cantidad
        while p + 8 <= k.len() {
            let largo = u32::from_be_bytes(k[p..p + 4].try_into().unwrap()) as usize;
            if largo < 8 || p + largo > k.len() {
                break;
            }
            nombres.push((i + cab + p + 8, i + cab + p + largo));
            p += largo;
        }
    }
    let Some(&(i, cab, fin, _)) = hijos.iter().find(|h| &h.3 == b"ilst") else { return };
    for (j, jcab, jfin, jtipo) in hijas(&d[i + cab..fin]) {
        let indice = u32::from_be_bytes(jtipo) as usize;
        let Some(&(n0, n1)) = indice.checked_sub(1).and_then(|x| nombres.get(x)) else { continue };
        let tipo = clave(&d[n0..n1]);
        if tipo == Clave::Otra {
            continue;
        }
        let item = i + cab + j + jcab; // contenido del elemento
        for (k, kcab, kfin, ktipo) in hijas(&d[item..i + cab + jfin]) {
            if &ktipo != b"data" || kfin < k + kcab + 8 {
                continue;
            }
            let v0 = item + k + kcab + 8;
            let v1 = item + kfin;
            let valor = texto(&d[v0..v1]);
            match tipo {
                Clave::Gps | Clave::Autor => {
                    if tipo == Clave::Gps {
                        info.privados.gps = true;
                        info.gps = info.gps.take().or(valor);
                    } else {
                        info.privados.autor = true;
                        info.autor = info.autor.take().or(valor);
                    }
                    e.privados.push(Parche { posicion: base + v0 as u64, bytes: vec![0; v1 - v0] });
                    // El nombre de la clave se cambia por uno sin significado, del mismo largo.
                    let mut nuevo = b"tigrito.removed".to_vec();
                    nuevo.resize(n1 - n0, b'.');
                    nuevo.truncate(n1 - n0);
                    e.privados.push(Parche { posicion: base + n0 as u64, bytes: nuevo });
                }
                Clave::Marca => info.marca = valor,
                Clave::Modelo => info.modelo = valor,
                Clave::Fecha => info.fecha = valor,
                Clave::Otra => {}
            }
        }
    }
}

#[derive(Default)]
struct InfoQt {
    privados: Privados,
    gps: Option<String>,
    autor: Option<String>,
    marca: Option<String>,
    modelo: Option<String>,
    fecha: Option<String>,
}

/// Recorre `udta` y `meta` dentro de `moov` (y de cada `trak`).
fn revisar_moov(d: &[u8], base: u64, e: &mut Escaneo, info: &mut InfoQt, otros: &mut bool) {
    for (i, cab, fin, tipo) in hijas(d) {
        let dentro = &d[i + cab..fin];
        let pos = base + (i + cab) as u64;
        match &tipo {
            b"trak" => revisar_moov(dentro, pos, e, info, otros),
            b"udta" => {
                let mut contenido = false;
                for (j, jcab, jfin, jtipo) in hijas(dentro) {
                    contenido = true;
                    match &jtipo {
                        b"\xa9xyz" => {
                            info.privados.gps = true;
                            info.gps = info.gps.take().or_else(|| texto(dentro.get(j + jcab + 4..jfin).unwrap_or(&[])));
                            e.privados.extend(a_relleno(pos + j as u64, jcab as u64, (jfin - j) as u64));
                        }
                        b"meta" => {
                            let m = &dentro[j + jcab..jfin];
                            let s = inicio_meta(m);
                            revisar_meta(&m[s..], pos + (j + jcab + s) as u64, e, info);
                        }
                        _ => {}
                    }
                }
                if contenido {
                    *otros = true;
                    e.profunda.extend(a_relleno(base + i as u64, cab as u64, (fin - i) as u64));
                }
            }
            b"meta" => {
                let s = inicio_meta(dentro);
                revisar_meta(&dentro[s..], pos + s as u64, e, info);
                // La `meta` de `moov` son metadatos descriptivos; la de cada pista
                // (por ejemplo la densidad de píxeles) se deja.
                if base_es_moov(d) {
                    *otros = true;
                    e.profunda.extend(a_relleno(base + i as u64, cab as u64, (fin - i) as u64));
                }
            }
            _ => {}
        }
    }
}

/// ¿El búfer es el contenido de `moov` (empieza con `mvhd`)?
fn base_es_moov(d: &[u8]) -> bool {
    d.get(4..8) == Some(b"mvhd")
}

/// Lee los metadatos del video.
pub fn escanear<R: Read + Seek>(r: &mut R) -> Result<Escaneo, Error> {
    let total = r.seek(SeekFrom::End(0))?;
    let mut e = Escaneo::default();
    let mut info = InfoQt::default();
    let mut otros = false;
    let mut pos = 0u64;
    let mut h = [0u8; 32];
    while pos + 8 <= total {
        r.seek(SeekFrom::Start(pos))?;
        let n = (total - pos).min(32) as usize;
        r.read_exact(&mut h[..n])?;
        let (largo, cab, tipo) = cabecera(&h[..n], total - pos)?;
        match &tipo {
            b"uuid" => {
                let id = leer(r, pos + cab, 16)?;
                if id == UUID_C2PA {
                    e.partes.bloques_c2pa += 1;
                    e.partes.c2pa.extend(leer(r, pos, largo)?);
                    e.c2pa.extend(a_relleno(pos, cab, largo));
                } else if id == UUID_XMP {
                    let contenido = leer(r, pos + cab + 16, largo - cab - 16)?;
                    for rango in rangos_xmp(&contenido) {
                        e.xmps.push((pos + cab + 16 + rango.start as u64, contenido[rango].to_vec()));
                    }
                    e.profunda.extend(a_relleno(pos, cab, largo));
                }
            }
            b"moov" => {
                let contenido = leer(r, pos + cab, largo - cab)?;
                for rango in rangos_xmp(&contenido) {
                    e.xmps.push((pos + cab + rango.start as u64, contenido[rango].to_vec()));
                }
                revisar_moov(&contenido, pos + cab, &mut e, &mut info, &mut otros);
            }
            _ => {}
        }
        pos += largo;
    }

    let p = &mut e.partes;
    p.xmp = e.xmps.iter().map(|(_, x)| x.clone()).collect();
    if !p.xmp.is_empty() {
        p.anotar("XMP");
    }
    if otros {
        p.anotar("QuickTime");
    }
    p.privados = info.privados;
    p.gps = info.gps;
    p.autor = info.autor;
    p.fecha = info.fecha;
    p.camara = match (info.marca, info.modelo) {
        (Some(m), Some(n)) if n.starts_with(&m) => Some(n),
        (Some(m), Some(n)) => Some(format!("{m} {n}")),
        (m, n) => m.or(n),
    };
    Ok(e)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Formato, analizar, c2pa, limpiar};

    fn caja(tipo: &[u8; 4], contenido: &[u8]) -> Vec<u8> {
        let mut v = ((contenido.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(tipo);
        v.extend_from_slice(contenido);
        v
    }

    /// Un MOV de iPhone mínimo: C2PA, XMP con IA y ubicación en las claves.
    pub fn mov() -> Vec<u8> {
        let mut uuid = UUID_C2PA.to_vec();
        uuid.extend(c2pa::tests::manifiesto_de_prueba());
        let clave_gps = b"com.apple.quicktime.location.ISO6709";
        let clave_modelo = b"com.apple.quicktime.model";
        let mut keys = vec![0, 0, 0, 0, 0, 0, 0, 2];
        for k in [&clave_gps[..], &clave_modelo[..]] {
            keys.extend(((k.len() + 8) as u32).to_be_bytes());
            keys.extend(b"mdta");
            keys.extend(k);
        }
        let dato = |v: &[u8]| caja(b"data", &[&[0, 0, 0, 1, 0, 0, 0, 0][..], v].concat());
        let ilst = [
            caja(&1u32.to_be_bytes(), &dato(b"+33.4405-070.6460+010.000/")),
            caja(&2u32.to_be_bytes(), &dato(b"iPhone 17 Pro")),
        ]
        .concat();
        let meta = [caja(b"hdlr", &[0; 25]), caja(b"keys", &keys), caja(b"ilst", &ilst)].concat();
        let xmp = br#"<x:xmpmeta><rdf:Description Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/></x:xmpmeta>"#;
        let udta = [caja(b"\xa9xyz", b"\0\x11\x15\xc7+33.4405-070.6460/"), caja(b"XMP_", xmp)].concat();
        let moov = [caja(b"mvhd", &[0; 100]), caja(b"udta", &udta), caja(b"meta", &meta)].concat();
        [caja(b"ftyp", b"qt  \0\0\0\0qt  "), caja(b"uuid", &uuid), caja(b"moov", &moov), caja(b"mdat", b"fotogramas")]
            .concat()
    }

    #[test]
    fn analiza_un_mov() {
        let a = analizar(&mov()).unwrap();
        assert_eq!(a.formato, Formato::Mov);
        assert!(a.bloques_c2pa == 1 && a.xmp_ia);
        assert!(a.privados.gps && !a.privados.autor);
        assert!(a.info.gps.as_deref().is_some_and(|g| g.starts_with("+33.4405-070.6460")));
        assert_eq!(a.info.camara.as_deref(), Some("iPhone 17 Pro"));
        assert_eq!(a.metadatos, vec!["XMP", "QuickTime"]);
    }

    #[test]
    fn limpia_sin_mover_bytes() {
        let datos = mov();
        for (privacidad, profunda) in [(false, false), (true, false), (false, true)] {
            let opciones = Opciones { privacidad, profunda };
            let (salida, _) = limpiar(&datos, opciones).unwrap();
            assert_eq!(salida.len(), datos.len());
            assert!(buscar(&salida, b"fotogramas", 0).is_some());
            let b = analizar(&salida).unwrap();
            assert!(!b.necesita_limpieza(opciones), "{opciones:?}: {b:?}");
            // Solo la marca: la ubicación se queda.
            assert_eq!(b.privados.gps, !opciones.quita_privados());
            if opciones.quita_privados() {
                assert!(buscar(&salida, b"+33.4405", 0).is_none());
            }
        }
    }

    #[test]
    fn caja_con_largo_absurdo() {
        for largo in [u64::MAX, u64::MAX - 100, u32::MAX as u64 + 20] {
            let mut udta = 1u32.to_be_bytes().to_vec();
            udta.extend(b"udta");
            udta.extend(largo.to_be_bytes());
            udta.extend([0; 32]);
            let moov = [caja(b"mvhd", &[0; 100]), udta].concat();
            let datos = [caja(b"ftyp", b"isom\0\0\0\0isomavc1"), caja(b"moov", &moov)].concat();
            assert!(!analizar(&datos).unwrap().tiene_marca());
        }
    }

    #[test]
    fn mp4_sin_marca_no_cambia() {
        let datos = [caja(b"ftyp", b"isom\0\0\0\0isomavc1"), caja(b"moov", &caja(b"mvhd", &[0; 100])), caja(b"mdat", b"x")].concat();
        let a = analizar(&datos).unwrap();
        assert_eq!(a.formato, Formato::Mp4);
        assert!(!a.necesita_limpieza(Opciones { privacidad: true, profunda: true }));
    }
}
