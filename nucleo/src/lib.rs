//! Detección y eliminación de las marcas de IA (y, opcionalmente, de datos
//! privados) en fotos JPEG, PNG, WebP y HEIC/HEIF/AVIF, y en videos MP4/MOV.
//!
//! Se quitan, sin tocar los datos de la imagen (no se recomprime):
//!
//! 1. **Content Credentials (C2PA)**: el manifiesto firmado que dice que la foto
//!    se editó con IA.
//! 2. **`DigitalSourceType` de IPTC en el XMP**, cuando su valor indica IA.
//!    Instagram/Meta lo leen para la etiqueta "Información de IA".
//! 3. Con la opción de privacidad: ubicación GPS, números de serie y autor
//!    (en EXIF, XMP e IPTC).

mod c2pa;
mod exif;
mod heif;
mod iptc;
mod jpeg;
mod png;
mod video;
mod webp;
mod xmp;

pub use c2pa::{Accion, InfoC2pa};
pub use video::Parche;

use std::fmt;
use std::fs;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Extensiones que se aceptan al agregar una carpeta.
pub const EXTENSIONES: &[&str] =
    &["jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "mp4", "mov", "m4v"];

/// Extensiones de video (no tienen miniatura de imagen).
pub const EXTENSIONES_VIDEO: &[&str] = &["mp4", "mov", "m4v"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Formato {
    #[default]
    Jpeg,
    Png,
    Webp,
    Heif,
    Mp4,
    Mov,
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
            video::tipo(d).map(|mov| if mov { Self::Mov } else { Self::Mp4 })
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Webp => "WebP",
            Self::Heif => "HEIF",
            Self::Mp4 => "MP4",
            Self::Mov => "MOV",
        }
    }

    pub fn es_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Mov)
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
    /// Datos que no vienen en EXIF ni XMP (por ejemplo, de QuickTime).
    privados: Privados,
    gps: Option<String>,
    autor: Option<String>,
    camara: Option<String>,
    fecha: Option<String>,
    /// Pistas de IA que no vienen en EXIF ni XMP (por ejemplo, textos de PNG).
    pistas: Vec<Pista>,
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
        Formato::Mp4 | Formato::Mov => video::escanear(&mut Cursor::new(datos))?.partes,
    };
    Ok(de_partes(formato, p))
}

fn de_partes(formato: Formato, p: Partes) -> Analisis {
    let mut privados = p.exif.as_deref().map(exif::privados).unwrap_or_default().unir(p.privados);
    for x in &p.xmp {
        privados = privados.unir(xmp::privados(x));
    }
    let descripcion = p.exif.as_deref().map(exif::descripcion).unwrap_or_default();
    let c2pa = c2pa::info(&p.c2pa);
    let tipo_ia = c2pa.tipo.clone().or_else(|| p.xmp.iter().find_map(|x| xmp::valor_ia(x)));
    let (mut gps, mut serie, mut autor) =
        (descripcion.gps.or(p.gps), descripcion.serie, descripcion.autor.or(p.autor));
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
    for pista in p.pistas {
        if !pistas_ia.contains(&pista) {
            pistas_ia.push(pista);
        }
    }
    Analisis {
        formato,
        pistas_ia,
        bloques_c2pa: p.bloques_c2pa,
        xmp_ia: p.xmp.iter().any(|x| xmp::tiene_ia(x)),
        privados,
        metadatos: p.metadatos,
        info: Info {
            camara: descripcion.camara.or(p.camara),
            objetivo: descripcion.objetivo,
            fecha: descripcion.fecha.or(p.fecha),
            c2pa,
            tipo_ia,
            gps,
            serie,
            autor,
        },
    }
}

/// Primeros bytes de un archivo, para saber qué es sin leerlo entero.
fn formato_archivo(archivo: &mut fs::File) -> Result<Formato, Error> {
    let mut cabecera = [0u8; 32];
    let n = archivo.read(&mut cabecera)?;
    archivo.seek(SeekFrom::Start(0))?;
    Formato::detectar(&cabecera[..n]).ok_or(Error::NoSoportado)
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
        (Formato::Mp4 | Formato::Mov, _) => {
            let parches = video::escanear(&mut Cursor::new(datos))?.parches(opciones);
            let mut salida = datos.to_vec();
            video::aplicar(&mut salida, &parches)?;
            salida
        }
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
    let mut archivo = fs::File::open(ruta)?;
    let formato = formato_archivo(&mut archivo)?;
    if formato.es_video() {
        // Los videos no se cargan enteros: solo sus cajas de metadatos.
        return Ok(de_partes(formato, video::escanear(&mut io::BufReader::new(archivo))?.partes));
    }
    drop(archivo);
    analizar(&fs::read(ruta)?)
}

/// Pone en `copia` la fecha de modificación del original, para que las fotos
/// limpias se ordenen igual. Si el sistema no lo permite, no pasa nada.
fn copiar_fecha(original: &Path, copia: &Path) {
    let _ = fs::metadata(original)
        .and_then(|m| m.modified())
        .and_then(|fecha| fs::OpenOptions::new().write(true).open(copia)?.set_modified(fecha));
}

/// Limpia un archivo. Escribe primero un temporal y lo renombra al final,
/// para que el original nunca quede a medias.
pub fn limpiar_archivo(
    ruta: &Path,
    destino: Destino,
    subcarpeta: &str,
    opciones: Opciones,
) -> Result<(Analisis, PathBuf), Error> {
    let mut archivo = fs::File::open(ruta)?;
    if formato_archivo(&mut archivo)?.es_video() {
        return limpiar_video(ruta, archivo, destino, subcarpeta, opciones);
    }
    drop(archivo);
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
    let guardado = fs::write(&temporal, &limpio).and_then(|_| {
        copiar_fecha(ruta, &temporal);
        fs::rename(&temporal, &salida)
    });
    if let Err(e) = guardado {
        let _ = fs::remove_file(&temporal);
        return Err(e.into());
    }
    Ok((antes, salida))
}

/// Videos: se copia el archivo a un temporal, se escriben los parches sobre la
/// copia, se verifica y se renombra. El video nunca se carga entero.
fn limpiar_video(
    ruta: &Path,
    archivo: fs::File,
    destino: Destino,
    subcarpeta: &str,
    opciones: Opciones,
) -> Result<(Analisis, PathBuf), Error> {
    let formato = {
        let mut a = archivo.try_clone()?;
        formato_archivo(&mut a)?
    };
    let escaneo = video::escanear(&mut io::BufReader::new(archivo))?;
    let parches = escaneo.parches(opciones);
    let antes = de_partes(formato, escaneo.partes);
    // Igual que con las fotos: si no hay nada que quitar, la copia queda idéntica.
    let parches = if antes.necesita_limpieza(opciones) { parches } else { Vec::new() };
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
    let resultado = (|| -> Result<(), Error> {
        fs::copy(ruta, &temporal)?;
        let mut copia = fs::OpenOptions::new().read(true).write(true).open(&temporal)?;
        for p in &parches {
            copia.seek(SeekFrom::Start(p.posicion))?;
            copia.write_all(&p.bytes)?;
        }
        copia.sync_all()?;
        copia.seek(SeekFrom::Start(0))?;
        let despues = de_partes(formato, video::escanear(&mut io::BufReader::new(&mut copia))?.partes);
        drop(copia);
        if despues.necesita_limpieza(opciones) {
            return Err(Error::Verificacion);
        }
        copiar_fecha(ruta, &temporal);
        fs::rename(&temporal, &salida)?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = fs::remove_file(&temporal);
        return Err(e);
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

    #[test]
    fn conserva_la_fecha() {
        let carpeta = std::env::temp_dir().join(format!("tigrito-fecha-{}", std::process::id()));
        fs::create_dir_all(&carpeta).unwrap();
        let fecha = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let foto = jpeg::tests::jpeg(&[jpeg::tests::segmento(0xEB, &jpeg::tests::jumbf(1, b"jumd c2pa"))]);
        for (nombre, datos) in [("a.jpg", foto), ("b.mov", video::tests::mov())] {
            for destino in [Destino::Subcarpeta, Destino::Sobrescribir] {
                let ruta = carpeta.join(nombre);
                fs::write(&ruta, &datos).unwrap();
                fs::OpenOptions::new().write(true).open(&ruta).unwrap().set_modified(fecha).unwrap();
                let (_, salida) = limpiar_archivo(&ruta, destino, "limpias", Opciones::default()).unwrap();
                assert!(!analizar_archivo(&salida).unwrap().tiene_marca());
                assert_eq!(fs::metadata(&salida).unwrap().modified().unwrap(), fecha, "{nombre} {destino:?}");
            }
        }
        fs::remove_dir_all(&carpeta).unwrap();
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
