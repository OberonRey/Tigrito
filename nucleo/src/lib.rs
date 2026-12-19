//! Detección y eliminación de las marcas de IA (y, opcionalmente, de datos
//! privados) en fotos JPEG, PNG, WebP y HEIC/HEIF/AVIF.
//!
//! Se quitan, sin tocar los datos de la imagen (no se recomprime):
//!
//! 1. **Content Credentials (C2PA)**: el manifiesto firmado que dice que la foto
//!    se editó con IA.
//! 2. **`DigitalSourceType` de IPTC en el XMP**, cuando su valor indica IA.
//!    Instagram/Meta lo leen para la etiqueta "Información de IA".
//! 3. Con la opción de privacidad: ubicación GPS, números de serie y autor
//!    (en EXIF y XMP).

mod c2pa;
mod exif;
mod heif;
mod jpeg;
mod png;
mod webp;
mod xmp;

pub use c2pa::{Accion, InfoC2pa};

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Extensiones que se aceptan al agregar una carpeta.
pub const EXTENSIONES: &[&str] = &["jpg", "jpeg", "png", "webp", "heic", "heif", "avif"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Formato {
    #[default]
    Jpeg,
    Png,
    Webp,
    Heif,
}

impl Formato {
    pub fn detectar(d: &[u8]) -> Option<Self> {
        if d.starts_with(&[0xFF, 0xD8]) {
            Some(Self::Jpeg)
        } else if d.starts_with(png::FIRMA) {
            Some(Self::Png)
        } else if webp::es_webp(d) {
            Some(Self::Webp)
        } else if heif::es_heif(d) {
            Some(Self::Heif)
        } else {
            None
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Webp => "WebP",
            Self::Heif => "HEIF",
        }
    }
}

#[derive(Debug)]
pub enum Error {
    NoSoportado,
    Danado(&'static str),
    Io(io::Error),
    Verificacion,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoSoportado => write!(f, "formato no soportado"),
            Error::Danado(que) => write!(f, "archivo dañado: {que}"),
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

/// Datos privados presentes en la foto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Privados {
    pub gps: bool,
    pub serie: bool,
    pub autor: bool,
}

impl Privados {
    pub fn alguno(&self) -> bool {
        self.gps || self.serie || self.autor
    }

    fn unir(self, otro: Privados) -> Privados {
        Privados {
            gps: self.gps || otro.gps,
            serie: self.serie || otro.serie,
            autor: self.autor || otro.autor,
        }
    }
}

/// Una pista de IA que no es la marca oficial, por ejemplo
/// `Software: Adobe Firefly` o una referencia a un C2PA que ya no está.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pista {
    pub campo: String,
    pub valor: String,
}

/// Datos descriptivos de la foto, para el panel de detalles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Info {
    pub camara: Option<String>,
    pub objetivo: Option<String>,
    pub fecha: Option<String>,
    pub c2pa: InfoC2pa,
    /// Valor de `DigitalSourceType` de IA, del C2PA o del XMP.
    pub tipo_ia: Option<String>,
    /// Valores legibles de los datos privados (si los hay).
    pub gps: Option<String>,
    pub serie: Option<String>,
    pub autor: Option<String>,
}

/// Lo que tiene (o tenía) un archivo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Analisis {
    pub formato: Formato,
    /// Bloques (segmentos, chunks o cajas) que forman el manifiesto C2PA.
    pub bloques_c2pa: usize,
    /// El XMP declara `DigitalSourceType` de IA.
    pub xmp_ia: bool,
    pub privados: Privados,
    pub info: Info,
    /// Otros metadatos que se pueden quitar con la limpieza profunda
    /// (por ejemplo "EXIF", "XMP", "IPTC").
    pub metadatos: Vec<&'static str>,
    /// Otras pistas de IA en los metadatos (nombres de generadores, etc.).
    /// No hacen que Instagram ponga la etiqueta, pero delatan la herramienta;
    /// la limpieza profunda las quita.
    pub pistas_ia: Vec<Pista>,
}

impl Analisis {
    pub fn tiene_marca(&self) -> bool {
        self.bloques_c2pa > 0 || self.xmp_ia
    }

    /// ¿Hay algo que quitar con estas opciones?
    pub fn necesita_limpieza(&self, opciones: Opciones) -> bool {
        self.tiene_marca()
            || (opciones.quita_privados() && self.privados.alguno())
            || (opciones.profunda && !self.metadatos.is_empty())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Opciones {
    /// Quitar también GPS, números de serie y autor.
    pub privacidad: bool,
    /// Quitar todos los metadatos. Se conservan el perfil de color (ICC) y la
    /// orientación, que forman parte de cómo se ve la foto.
    pub profunda: bool,
}

impl Opciones {
    pub fn quita_privados(&self) -> bool {
        self.privacidad || self.profunda
    }
}

/// Lo que cada formato extrae para analizar.
#[derive(Default)]
struct Partes {
    bloques_c2pa: usize,
    c2pa: Vec<u8>,
    xmp: Vec<Vec<u8>>,
    exif: Option<Vec<u8>>,
    /// Tipos de metadatos presentes, además del C2PA.
    metadatos: Vec<&'static str>,
}

impl Partes {
    fn anotar(&mut self, tipo: &'static str) {
        if !self.metadatos.contains(&tipo) {
            self.metadatos.push(tipo);
        }
    }
}

fn contiene(pajar: &[u8], aguja: &[u8]) -> bool {
    pajar.windows(aguja.len()).any(|w| w == aguja)
}

/// Revisa una foto en memoria.
pub fn analizar(datos: &[u8]) -> Result<Analisis, Error> {
    let formato = Formato::detectar(datos).ok_or(Error::NoSoportado)?;
    let p = match formato {
        Formato::Jpeg => jpeg::partes(datos)?,
        Formato::Png => png::partes(datos)?,
        Formato::Webp => webp::partes(datos)?,
        Formato::Heif => heif::partes(datos)?,
    };
    let mut privados = p.exif.as_deref().map(exif::privados).unwrap_or_default();
    for x in &p.xmp {
        privados = privados.unir(xmp::privados(x));
    }
    let descripcion = p.exif.as_deref().map(exif::descripcion).unwrap_or_default();
    let c2pa = c2pa::info(&p.c2pa);
    let tipo_ia = c2pa.tipo.clone().or_else(|| p.xmp.iter().find_map(|x| xmp::valor_ia(x)));
    let (mut gps, mut serie, mut autor) = (descripcion.gps, descripcion.serie, descripcion.autor);
    for x in &p.xmp {
        let (g, s, a) = xmp::valores_privados(x);
        gps = gps.or(g);
        serie = serie.or(s);
        autor = autor.or(a);
    }
    let mut pistas_ia = p.exif.as_deref().map(exif::pistas).unwrap_or_default();
    for x in &p.xmp {
        for pista in xmp::pistas(x) {
            if !pistas_ia.contains(&pista) {
                pistas_ia.push(pista);
            }
        }
    }
    Ok(Analisis {
        formato,
        pistas_ia,
        bloques_c2pa: p.bloques_c2pa,
        xmp_ia: p.xmp.iter().any(|x| xmp::tiene_ia(x)),
        privados,
        metadatos: p.metadatos,
        info: Info {
            camara: descripcion.camara,
            objetivo: descripcion.objetivo,
            fecha: descripcion.fecha,
            c2pa,
            tipo_ia,
            gps,
            serie,
            autor,
        },
    })
}

/// Orientación EXIF de la foto (1 si no hay).
pub fn orientacion(datos: &[u8]) -> u16 {
    let p = match Formato::detectar(datos) {
        Some(Formato::Jpeg) => jpeg::partes(datos),
        Some(Formato::Png) => png::partes(datos),
        Some(Formato::Webp) => webp::partes(datos),
        _ => return 1,
    };
    p.ok().and_then(|p| p.exif).map(|t| exif::orientacion(&t)).unwrap_or(1)
}

/// Devuelve una copia limpia de la foto y el análisis de cómo estaba.
/// Cada formato verifica que los datos de imagen queden idénticos; aquí se
/// verifica además que no quede nada de lo que había que quitar.
pub fn limpiar(datos: &[u8], opciones: Opciones) -> Result<(Vec<u8>, Analisis), Error> {
    let antes = analizar(datos)?;
    if !antes.necesita_limpieza(opciones) {
        return Ok((datos.to_vec(), antes));
    }
    let salida = match (antes.formato, opciones.profunda) {
        (Formato::Jpeg, false) => jpeg::limpiar(datos, opciones)?,
        (Formato::Png, false) => png::limpiar(datos, opciones)?,
        (Formato::Webp, false) => webp::limpiar(datos, opciones)?,
        (Formato::Heif, false) => heif::limpiar(datos, opciones)?,
        (Formato::Jpeg, true) => jpeg::limpiar_todo(datos)?,
        (Formato::Png, true) => png::limpiar_todo(datos)?,
        (Formato::Webp, true) => webp::limpiar_todo(datos)?,
        (Formato::Heif, true) => heif::limpiar_todo(datos)?,
    };
    let despues = analizar(&salida)?;
    if despues.necesita_limpieza(opciones) {
        return Err(Error::Verificacion);
    }
    Ok((salida, antes))
}

/// Dónde guardar las fotos limpias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    /// Guarda una copia en una subcarpeta junto a la foto.
    Subcarpeta,
    /// Reemplaza el archivo original.
    Sobrescribir,
}

pub fn ruta_destino(origen: &Path, destino: Destino, subcarpeta: &str) -> PathBuf {
    match destino {
        Destino::Sobrescribir => origen.to_path_buf(),
        Destino::Subcarpeta => origen
            .parent()
            .unwrap_or(Path::new("."))
            .join(subcarpeta)
            .join(origen.file_name().unwrap_or_default()),
    }
}

pub fn analizar_archivo(ruta: &Path) -> Result<Analisis, Error> {
    analizar(&fs::read(ruta)?)
}

/// Limpia un archivo. Escribe primero un temporal y lo renombra al final,
/// para que el original nunca quede a medias.
pub fn limpiar_archivo(
    ruta: &Path,
    destino: Destino,
    subcarpeta: &str,
    opciones: Opciones,
) -> Result<(Analisis, PathBuf), Error> {
    let datos = fs::read(ruta)?;
    let (limpio, antes) = limpiar(&datos, opciones)?;
    let salida = ruta_destino(ruta, destino, subcarpeta);
    if !antes.necesita_limpieza(opciones) && destino == Destino::Sobrescribir {
        return Ok((antes, salida));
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
    Ok((antes, salida))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formato_desconocido() {
        assert!(matches!(analizar(b"GIF89a......"), Err(Error::NoSoportado)));
    }

    #[test]
    fn jpeg_truncado() {
        let mut datos = jpeg::tests::jpeg(&[jpeg::tests::segmento(0xE1, b"Exif\0\0datos")]);
        datos.truncate(8);
        assert!(matches!(analizar(&datos), Err(Error::Danado(_))));
    }

    /// Prueba con fotos reales: `TIGRITO_FOTOS=<carpeta> cargo test -- --ignored`.
    /// Guarda las fotos limpias (con privacidad) en la subcarpeta `sin-ia`.
    #[test]
    #[ignore]
    fn fotos_reales() {
        let carpeta = std::env::var("TIGRITO_FOTOS").expect("falta TIGRITO_FOTOS");
        let opciones = Opciones { privacidad: true, profunda: std::env::var("TIGRITO_PROFUNDA").is_ok() };
        for entrada in fs::read_dir(carpeta).unwrap() {
            let ruta = entrada.unwrap().path();
            if !ruta.is_file() {
                continue;
            }
            let antes = analizar_archivo(&ruta).unwrap();
            let (quitado, salida) = limpiar_archivo(&ruta, Destino::Subcarpeta, "sin-ia", opciones).unwrap();
            assert_eq!(antes, quitado);
            let despues = analizar_archivo(&salida).unwrap();
            assert!(!despues.necesita_limpieza(opciones));
            println!("{}: {:?}", ruta.display(), antes);
        }
    }
}
