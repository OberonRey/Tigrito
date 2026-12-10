//! Detección y eliminación de las marcas de IA en archivos JPEG.
//!
//! Se quitan dos cosas, sin tocar los datos de la imagen (no se recomprime):
//!
//! 1. **Content Credentials (C2PA)**: el manifiesto va en segmentos APP11 con
//!    cajas JUMBF. Se borran todos los segmentos APP11 que pertenecen a una caja
//!    JUMBF de tipo `c2pa`.
//! 2. **`DigitalSourceType` de IPTC en el XMP**: Instagram/Meta lo leen para la
//!    etiqueta "Información de IA". Se borra solo cuando su valor indica medios
//!    generados por IA (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`,
//!    `algorithmicMedia`, `compositeSynthetic`).

use regex::bytes::Regex;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const FIRMA_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const FIRMA_XMP_EXT: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
/// Firma + GUID (32) + longitud total (4) + desplazamiento (4).
const CABECERA_XMP_EXT: usize = FIRMA_XMP_EXT.len() + 32 + 4 + 4;

const APP1: u8 = 0xE1;
const APP11: u8 = 0xEB;
const SOS: u8 = 0xDA;

static RE_VALOR_IA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)algorithmicmedia|compositesynthetic").unwrap());

/// `DigitalSourceType` escrito como atributo: ` Iptc4xmpExt:DigitalSourceType="..."`.
static RE_ATRIBUTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\s+[A-Za-z0-9_\-]+:DigitalSourceType\s*=\s*("[^"]*"|'[^']*')"#).unwrap()
});

/// `DigitalSourceType` escrito como elemento vacío: `<x:DigitalSourceType rdf:resource="..."/>`.
static RE_ELEMENTO_VACIO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<[A-Za-z0-9_\-]+:DigitalSourceType(?-u:\b)[^>]*?/>").unwrap()
});

/// `DigitalSourceType` escrito como elemento con contenido.
static RE_ELEMENTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?is)<[A-Za-z0-9_\-]+:DigitalSourceType(?-u:\b)[^>]*>.*?</[A-Za-z0-9_\-]+:DigitalSourceType\s*>",
    )
    .unwrap()
});

/// Referencia al XMP extendido dentro del XMP principal.
static RE_HAS_EXTENDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\s+[A-Za-z0-9_\-]+:HasExtendedXMP\s*=\s*("[^"]*"|'[^']*')"#).unwrap()
});

#[derive(Debug)]
pub enum Error {
    NoEsJpeg,
    Danado(&'static str),
    Io(io::Error),
    Verificacion,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoEsJpeg => write!(f, "no es un archivo JPEG"),
            Error::Danado(que) => write!(f, "JPEG dañado: {que}"),
            Error::Io(e) => write!(f, "error de archivo: {e}"),
            Error::Verificacion => write!(f, "la verificación falló; no se guardó nada"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// Qué marcas de IA tiene (o tenía) un archivo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Analisis {
    /// Segmentos APP11 que forman parte de un manifiesto C2PA.
    pub segmentos_c2pa: usize,
    /// El XMP principal declara `DigitalSourceType` de IA.
    pub xmp_ia: bool,
    /// El XMP extendido declara `DigitalSourceType` de IA.
    pub xmp_extendido_ia: bool,
}

impl Analisis {
    pub fn tiene_marca(&self) -> bool {
        self.segmentos_c2pa > 0 || self.xmp_ia || self.xmp_extendido_ia
    }

    /// Descripción corta para mostrar al usuario.
    pub fn descripcion(&self) -> String {
        let mut partes = Vec::new();
        if self.segmentos_c2pa > 0 {
            let n = self.segmentos_c2pa;
            partes.push(format!("C2PA ({n} {})", if n == 1 { "bloque" } else { "bloques" }));
        }
        if self.xmp_ia || self.xmp_extendido_ia {
            partes.push("marca IA en XMP".to_string());
        }
        partes.join(" + ")
    }
}

#[derive(Debug, Clone, Copy)]
struct Segmento {
    marcador: u8,
    /// Posición del byte 0xFF que inicia el segmento.
    inicio: usize,
    /// Posición justo después del segmento.
    fin: usize,
}

impl Segmento {
    fn contenido<'a>(&self, datos: &'a [u8]) -> &'a [u8] {
        // Marcadores sin longitud (RSTn, TEM) no tienen contenido.
        if self.fin - self.inicio <= 2 {
            &[]
        } else {
            &datos[self.inicio + 4..self.fin]
        }
    }
}

/// Recorre los segmentos de cabecera hasta el inicio de los datos de imagen (SOS).
/// Devuelve los segmentos y la posición del marcador SOS.
fn leer_segmentos(datos: &[u8]) -> Result<(Vec<Segmento>, usize), Error> {
    if datos.len() < 4 || datos[0] != 0xFF || datos[1] != 0xD8 {
        return Err(Error::NoEsJpeg);
    }
    let mut segmentos = Vec::new();
    let mut i = 2;
    loop {
        if i >= datos.len() || datos[i] != 0xFF {
            return Err(Error::Danado("se esperaba un marcador"));
        }
        let inicio = i;
        // Puede haber bytes 0xFF de relleno antes del marcador.
        while i < datos.len() && datos[i] == 0xFF {
            i += 1;
        }
        if i >= datos.len() {
            return Err(Error::Danado("fin de archivo inesperado"));
        }
        let marcador = datos[i];
        i += 1;
        if marcador == SOS {
            return Ok((segmentos, inicio));
        }
        if marcador == 0x01 || (0xD0..=0xD7).contains(&marcador) {
            segmentos.push(Segmento { marcador, inicio, fin: i });
            continue;
        }
        if marcador == 0xD9 {
            return Err(Error::Danado("no hay datos de imagen"));
        }
        if i + 2 > datos.len() {
            return Err(Error::Danado("fin de archivo inesperado"));
        }
        let largo = u16::from_be_bytes([datos[i], datos[i + 1]]) as usize;
        if largo < 2 || i + largo > datos.len() {
            return Err(Error::Danado("longitud de segmento inválida"));
        }
        i += largo;
        segmentos.push(Segmento { marcador, inicio, fin: i });
    }
}

/// Para un segmento APP11 con JUMBF devuelve su número de instancia de caja (En).
fn instancia_jumbf(contenido: &[u8]) -> Option<u16> {
    if contenido.len() >= 8 && contenido.starts_with(b"JP") {
        Some(u16::from_be_bytes([contenido[2], contenido[3]]))
    } else {
        None
    }
}

/// Instancias JUMBF que pertenecen a un manifiesto C2PA.
fn instancias_c2pa(datos: &[u8], segmentos: &[Segmento]) -> Vec<u16> {
    let mut instancias = Vec::new();
    for s in segmentos.iter().filter(|s| s.marcador == APP11) {
        let c = s.contenido(datos);
        if let Some(en) = instancia_jumbf(c)
            && contiene(c, b"c2pa") && !instancias.contains(&en) {
                instancias.push(en);
            }
    }
    instancias
}

fn es_segmento_c2pa(datos: &[u8], s: &Segmento, instancias: &[u16]) -> bool {
    s.marcador == APP11
        && instancia_jumbf(s.contenido(datos)).is_some_and(|en| instancias.contains(&en))
}

fn contiene(pajar: &[u8], aguja: &[u8]) -> bool {
    pajar.windows(aguja.len()).any(|w| w == aguja)
}

fn xmp_tiene_ia(xml: &[u8]) -> bool {
    RE_ATRIBUTO
        .find_iter(xml)
        .chain(RE_ELEMENTO_VACIO.find_iter(xml))
        .chain(RE_ELEMENTO.find_iter(xml))
        .any(|m| RE_VALOR_IA.is_match(m.as_bytes()))
}

/// Quita del XMP las declaraciones `DigitalSourceType` de IA.
fn limpiar_xmp(xml: &[u8]) -> Vec<u8> {
    let mut actual = xml.to_vec();
    for re in [&*RE_ELEMENTO, &*RE_ELEMENTO_VACIO, &*RE_ATRIBUTO] {
        actual = re
            .replace_all(&actual, |c: &regex::bytes::Captures| {
                if RE_VALOR_IA.is_match(&c[0]) {
                    Vec::new()
                } else {
                    c[0].to_vec()
                }
            })
            .into_owned();
    }
    actual
}

/// Contenido completo del XMP extendido (unido por desplazamiento).
fn xmp_extendido(datos: &[u8], segmentos: &[Segmento]) -> Vec<u8> {
    let mut trozos: Vec<(u32, &[u8])> = segmentos
        .iter()
        .filter(|s| s.marcador == APP1)
        .map(|s| s.contenido(datos))
        .filter(|c| c.starts_with(FIRMA_XMP_EXT) && c.len() >= CABECERA_XMP_EXT)
        .map(|c| {
            let p = FIRMA_XMP_EXT.len() + 32 + 4;
            let desplazamiento = u32::from_be_bytes([c[p], c[p + 1], c[p + 2], c[p + 3]]);
            (desplazamiento, &c[CABECERA_XMP_EXT..])
        })
        .collect();
    trozos.sort_by_key(|t| t.0);
    trozos.into_iter().flat_map(|t| t.1.iter().copied()).collect()
}

/// Revisa un JPEG en memoria.
pub fn analizar(datos: &[u8]) -> Result<Analisis, Error> {
    let (segmentos, _) = leer_segmentos(datos)?;
    let instancias = instancias_c2pa(datos, &segmentos);
    let mut analisis = Analisis {
        segmentos_c2pa: segmentos
            .iter()
            .filter(|s| es_segmento_c2pa(datos, s, &instancias))
            .count(),
        ..Default::default()
    };
    for s in segmentos.iter().filter(|s| s.marcador == APP1) {
        let c = s.contenido(datos);
        if let Some(xml) = c.strip_prefix(FIRMA_XMP) {
            analisis.xmp_ia |= xmp_tiene_ia(xml);
        }
    }
    analisis.xmp_extendido_ia = xmp_tiene_ia(&xmp_extendido(datos, &segmentos));
    Ok(analisis)
}

/// Devuelve una copia del JPEG sin marcas de IA y lo que se quitó.
/// Los datos de imagen (desde SOS) se copian tal cual y se verifica el resultado.
pub fn limpiar(datos: &[u8]) -> Result<(Vec<u8>, Analisis), Error> {
    let antes = analizar(datos)?;
    if !antes.tiene_marca() {
        return Ok((datos.to_vec(), antes));
    }
    let (segmentos, pos_sos) = leer_segmentos(datos)?;
    let instancias = instancias_c2pa(datos, &segmentos);

    let mut salida = Vec::with_capacity(datos.len());
    salida.extend_from_slice(&datos[..2]);
    for s in &segmentos {
        let c = s.contenido(datos);
        if es_segmento_c2pa(datos, s, &instancias) {
            continue;
        }
        if s.marcador == APP1 && antes.xmp_extendido_ia && c.starts_with(FIRMA_XMP_EXT) {
            // El XMP extendido lleva un hash del conjunto: se quita entero.
            continue;
        }
        if s.marcador == APP1 && (antes.xmp_ia || antes.xmp_extendido_ia)
            && let Some(xml) = c.strip_prefix(FIRMA_XMP) {
                let mut nuevo = limpiar_xmp(xml);
                if antes.xmp_extendido_ia {
                    nuevo = RE_HAS_EXTENDED.replace_all(&nuevo, &b""[..]).into_owned();
                }
                let largo = 2 + FIRMA_XMP.len() + nuevo.len();
                let largo = u16::try_from(largo).map_err(|_| Error::Verificacion)?;
                salida.extend_from_slice(&[0xFF, APP1]);
                salida.extend_from_slice(&largo.to_be_bytes());
                salida.extend_from_slice(FIRMA_XMP);
                salida.extend_from_slice(&nuevo);
                continue;
            }
        salida.extend_from_slice(&datos[s.inicio..s.fin]);
    }
    let nuevo_sos = salida.len();
    salida.extend_from_slice(&datos[pos_sos..]);

    // Verificación: sin marcas y con los datos de imagen idénticos.
    let despues = analizar(&salida)?;
    let (_, sos_salida) = leer_segmentos(&salida)?;
    if despues.tiene_marca() || sos_salida != nuevo_sos || salida[nuevo_sos..] != datos[pos_sos..] {
        return Err(Error::Verificacion);
    }
    Ok((salida, antes))
}

/// Dónde guardar las fotos limpias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    /// Guarda una copia en la subcarpeta `sin-ia` junto a la foto.
    Subcarpeta,
    /// Reemplaza el archivo original.
    Sobrescribir,
}

pub const NOMBRE_SUBCARPETA: &str = "sin-ia";

pub fn ruta_destino(origen: &Path, destino: Destino) -> PathBuf {
    match destino {
        Destino::Sobrescribir => origen.to_path_buf(),
        Destino::Subcarpeta => {
            let carpeta = origen.parent().unwrap_or(Path::new(".")).join(NOMBRE_SUBCARPETA);
            carpeta.join(origen.file_name().unwrap_or_default())
        }
    }
}

pub fn analizar_archivo(ruta: &Path) -> Result<Analisis, Error> {
    analizar(&fs::read(ruta)?)
}

/// Limpia un archivo. Escribe primero un temporal y lo renombra al final,
/// para que el original nunca quede a medias.
pub fn limpiar_archivo(ruta: &Path, destino: Destino) -> Result<(Analisis, PathBuf), Error> {
    let datos = fs::read(ruta)?;
    let (limpio, quitado) = limpiar(&datos)?;
    let salida = ruta_destino(ruta, destino);
    if !quitado.tiene_marca() && destino == Destino::Sobrescribir {
        return Ok((quitado, salida));
    }
    if let Some(carpeta) = salida.parent() {
        fs::create_dir_all(carpeta)?;
    }
    let mut temporal = salida.clone().into_os_string();
    temporal.push(".tigrito.tmp");
    let temporal = PathBuf::from(temporal);
    if let Err(e) = fs::write(&temporal, &limpio).and_then(|_| fs::rename(&temporal, &salida)) {
        let _ = fs::remove_file(&temporal);
        return Err(e.into());
    }
    Ok((quitado, salida))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segmento(marcador: u8, contenido: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, marcador];
        v.extend_from_slice(&((contenido.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(contenido);
        v
    }

    fn jumbf(instancia: u16, cuerpo: &[u8]) -> Vec<u8> {
        let mut v = b"JP".to_vec();
        v.extend_from_slice(&instancia.to_be_bytes());
        v.extend_from_slice(&1u32.to_be_bytes());
        v.extend_from_slice(cuerpo);
        v
    }

    fn xmp(xml: &str) -> Vec<u8> {
        let mut v = FIRMA_XMP.to_vec();
        v.extend_from_slice(xml.as_bytes());
        v
    }

    const IMAGEN: &[u8] = &[0xFF, 0xDA, 0x00, 0x02, 1, 2, 3, 0xFF, 0x00, 4, 0xFF, 0xD9];

    fn jpeg(segmentos: &[Vec<u8>]) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        for s in segmentos {
            v.extend_from_slice(s);
        }
        v.extend_from_slice(IMAGEN);
        v
    }

    #[test]
    fn foto_limpia_no_cambia() {
        let datos = jpeg(&[
            segmento(0xE1, b"Exif\0\0datos"),
            segmento(0xE1, &xmp(r#"<rdf:Description Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"/>"#)),
        ]);
        let a = analizar(&datos).unwrap();
        assert!(!a.tiene_marca());
        let (salida, _) = limpiar(&datos).unwrap();
        assert_eq!(salida, datos);
    }

    #[test]
    fn quita_c2pa_con_segmentos_de_continuacion() {
        let exif = segmento(0xE1, b"Exif\0\0datos");
        let datos = jpeg(&[
            segmento(APP11, &jumbf(1, b"jumd....c2pa manifiesto")),
            segmento(APP11, &jumbf(1, b"continuacion sin la palabra")),
            segmento(APP11, &jumbf(2, b"otra caja JUMBF ajena")),
            exif.clone(),
        ]);
        assert_eq!(analizar(&datos).unwrap().segmentos_c2pa, 2);
        let (salida, quitado) = limpiar(&datos).unwrap();
        assert_eq!(quitado.segmentos_c2pa, 2);
        let esperado = jpeg(&[segmento(APP11, &jumbf(2, b"otra caja JUMBF ajena")), exif]);
        assert_eq!(salida, esperado);
    }

    #[test]
    fn quita_digital_source_type_ia_en_atributo_y_elemento() {
        let xml = r#"<rdf:Description a:b="1" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia"><Iptc4xmpExt:DigitalSourceType rdf:resource="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/><Iptc4xmpExt:DigitalSourceType>http://cv.iptc.org/newscodes/digitalsourcetype/algorithmicMedia</Iptc4xmpExt:DigitalSourceType></rdf:Description>"#;
        let datos = jpeg(&[segmento(0xE1, &xmp(xml))]);
        assert!(analizar(&datos).unwrap().xmp_ia);
        let (salida, _) = limpiar(&datos).unwrap();
        let esperado = jpeg(&[segmento(0xE1, &xmp(r#"<rdf:Description a:b="1"></rdf:Description>"#))]);
        assert_eq!(salida, esperado);
    }

    /// Prueba con fotos reales: `TIGRITO_FOTOS=<carpeta> cargo test -- --ignored`.
    /// Guarda las fotos limpias en la subcarpeta `sin-ia` de esa carpeta.
    #[test]
    #[ignore]
    fn fotos_reales() {
        let carpeta = std::env::var("TIGRITO_FOTOS").expect("falta TIGRITO_FOTOS");
        for entrada in fs::read_dir(carpeta).unwrap() {
            let ruta = entrada.unwrap().path();
            if !ruta.is_file() {
                continue;
            }
            let antes = analizar_archivo(&ruta).unwrap();
            let (quitado, salida) = limpiar_archivo(&ruta, Destino::Subcarpeta).unwrap();
            assert_eq!(antes, quitado);
            let despues = analizar_archivo(&salida).unwrap();
            assert!(!despues.tiene_marca());
            println!("{}: {:?}", ruta.display(), antes);
        }
    }

    #[test]
    fn no_es_jpeg() {
        assert!(matches!(analizar(b"\x89PNG...."), Err(Error::NoEsJpeg)));
    }

    #[test]
    fn jpeg_truncado() {
        let mut datos = jpeg(&[segmento(0xE1, b"Exif\0\0datos")]);
        datos.truncate(8);
        assert!(matches!(analizar(&datos), Err(Error::Danado(_))));
    }
}
