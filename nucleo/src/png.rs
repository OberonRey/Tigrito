//! PNG: C2PA en el bloque `caBX`, XMP en un `iTXt` "XML:com.adobe.xmp" y EXIF en `eXIf`.

use super::{Error, Opciones, Partes, Pista, exif, xmp};

pub const FIRMA: &[u8] = b"\x89PNG\r\n\x1a\n";
const CLAVE_XMP: &[u8] = b"XML:com.adobe.xmp";

struct Bloque<'a> {
    tipo: [u8; 4],
    datos: &'a [u8],
}

fn leer_bloques(d: &[u8]) -> Result<Vec<Bloque<'_>>, Error> {
    let mut v = Vec::new();
    let mut i = FIRMA.len();
    while i < d.len() {
        let cab = d.get(i..i + 8).ok_or(Error::Danado("bloque PNG incompleto"))?;
        let largo = u32::from_be_bytes([cab[0], cab[1], cab[2], cab[3]]) as usize;
        let tipo = [cab[4], cab[5], cab[6], cab[7]];
        let datos = d
            .get(i + 8..i + 8 + largo)
            .ok_or(Error::Danado("bloque PNG incompleto"))?;
        if d.len() < i + 12 + largo {
            return Err(Error::Danado("falta el CRC de un bloque PNG"));
        }
        v.push(Bloque { tipo, datos });
        i += 12 + largo;
        if &tipo == b"IEND" {
            break;
        }
    }
    Ok(v)
}

/// Texto XMP de un bloque iTXt (descomprimido si hace falta).
fn xmp_de_itxt(datos: &[u8]) -> Option<Vec<u8>> {
    let resto = datos.strip_prefix(CLAVE_XMP)?.strip_prefix(b"\0")?;
    let (&comprimido, resto) = resto.split_first()?;
    let (_metodo, resto) = resto.split_first()?;
    let idioma = resto.iter().position(|&b| b == 0)?;
    let resto = &resto[idioma + 1..];
    let traducida = resto.iter().position(|&b| b == 0)?;
    let texto = &resto[traducida + 1..];
    if comprimido == 1 {
        miniz_oxide::inflate::decompress_to_vec_zlib(texto).ok()
    } else {
        Some(texto.to_vec())
    }
}

/// Límite al descomprimir textos, por si el archivo está hecho para agotar la memoria.
const MAX_TEXTO: usize = 16 * 1024 * 1024;

/// Clave y texto de un bloque `tEXt`, `zTXt` o `iTXt`.
fn texto(b: &Bloque) -> Option<(String, String)> {
    let latin1 = |d: &[u8]| d.iter().map(|&c| c as char).collect::<String>();
    let descomprimir = |d: &[u8]| miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(d, MAX_TEXTO).ok();
    let hasta_cero = |d: &[u8]| d.iter().position(|&c| c == 0);
    let fin = hasta_cero(b.datos)?;
    let (clave, resto) = (latin1(&b.datos[..fin]), &b.datos[fin + 1..]);
    let valor = match &b.tipo {
        // Muchas herramientas escriben UTF-8 aunque el formato diga Latin-1.
        b"tEXt" => String::from_utf8(resto.to_vec()).unwrap_or_else(|_| latin1(resto)),
        b"zTXt" => latin1(&descomprimir(resto.get(1..)?)?),
        b"iTXt" => {
            let comprimido = *resto.first()? == 1;
            let resto = resto.get(2..)?;
            let resto = &resto[hasta_cero(resto)? + 1..]; // idioma
            let resto = &resto[hasta_cero(resto)? + 1..]; // clave traducida
            let t = if comprimido { descomprimir(resto)? } else { resto.to_vec() };
            String::from_utf8_lossy(&t).into_owned()
        }
        _ => return None,
    };
    Some((clave, valor))
}

/// Pista de IA en un texto del PNG. Stable Diffusion (AUTOMATIC1111, Forge,
/// ComfyUI, InvokeAI…) guarda ahí el prompt y los ajustes de la imagen.
fn pista(clave: &str, valor: &str) -> Option<Pista> {
    let json = valor.trim_start().starts_with('{');
    let generacion = match clave {
        "parameters" => (valor.contains("Steps:") && valor.contains("Sampler:")) || (json && valor.contains("prompt")),
        "prompt" | "workflow" => json && (valor.contains("class_type") || valor.contains("\"nodes\"")),
        "invokeai_metadata" | "invokeai_graph" | "sd-metadata" | "Dream" => true,
        _ => false,
    };
    (generacion || xmp::es_generador(clave, valor)).then(|| {
        let linea = valor.split_whitespace().take(40).collect::<Vec<_>>().join(" ");
        Pista { campo: clave.to_string(), valor: xmp::recortar(&linea) }
    })
}

fn itxt_xmp(xml: &[u8]) -> Vec<u8> {
    let mut v = CLAVE_XMP.to_vec();
    v.extend_from_slice(&[0, 0, 0, 0, 0]); // fin clave, sin comprimir, método, idioma vacío, traducción vacía
    v.extend_from_slice(xml);
    v
}

fn escribir(salida: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) -> Result<(), Error> {
    let largo = u32::try_from(datos.len()).map_err(|_| Error::Verificacion)?;
    salida.extend_from_slice(&largo.to_be_bytes());
    salida.extend_from_slice(tipo);
    salida.extend_from_slice(datos);
    let mut crc = Crc32::new();
    crc.actualizar(tipo);
    crc.actualizar(datos);
    salida.extend_from_slice(&crc.valor().to_be_bytes());
    Ok(())
}

/// Bloques que forman la imagen (o cómo se ve): se conservan en la limpieza profunda.
const DE_IMAGEN: &[&[u8; 4]] = &[
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"bKGD",
    b"cICP", b"mDCv", b"cLLi", b"pHYs", b"acTL", b"fcTL", b"fdAT", b"hIST", b"sPLT",
];

fn tipo_metadato(b: &Bloque) -> Option<&'static str> {
    if DE_IMAGEN.contains(&&b.tipo) || &b.tipo == b"caBX" {
        return None;
    }
    Some(match &b.tipo {
        b"eXIf" if exif::solo_orientacion(b.datos) => return None,
        b"eXIf" => "EXIF",
        b"iTXt" if b.datos.starts_with(CLAVE_XMP) => "XMP",
        b"tEXt" | b"zTXt" | b"iTXt" => "tEXt",
        b"tIME" => "tIME",
        _ => "otros",
    })
}

pub fn partes(d: &[u8]) -> Result<Partes, Error> {
    let mut p = Partes::default();
    for b in leer_bloques(d)? {
        if let Some(tipo) = tipo_metadato(&b) {
            p.anotar(tipo);
        }
        if !b.datos.starts_with(CLAVE_XMP)
            && let Some((clave, valor)) = texto(&b)
        {
            p.pistas.extend(pista(&clave, &valor));
        }
        match &b.tipo {
            b"caBX" => {
                p.bloques_c2pa += 1;
                p.c2pa.extend_from_slice(b.datos);
            }
            b"iTXt" => p.xmp.extend(xmp_de_itxt(b.datos)),
            b"eXIf" if p.exif.is_none() => p.exif = Some(b.datos.to_vec()),
            _ => {}
        }
    }
    Ok(p)
}

pub fn limpiar(d: &[u8], opciones: Opciones) -> Result<Vec<u8>, Error> {
    let bloques = leer_bloques(d)?;
    let mut salida = Vec::with_capacity(d.len());
    salida.extend_from_slice(FIRMA);
    // Bloques que no se tocan: tienen que quedar idénticos y en el mismo orden.
    let mut intactos_antes = Vec::new();
    for b in &bloques {
        match &b.tipo {
            b"caBX" => continue,
            b"iTXt" => {
                if let Some(xml) = xmp_de_itxt(b.datos) {
                    escribir(&mut salida, b"iTXt", &itxt_xmp(&xmp::limpiar(&xml, opciones.quita_privados())))?;
                    continue;
                }
            }
            b"eXIf" if opciones.quita_privados() => {
                let mut tiff = b.datos.to_vec();
                exif::limpiar_privados(&mut tiff);
                escribir(&mut salida, b"eXIf", &tiff)?;
                continue;
            }
            _ => {}
        }
        intactos_antes.push((b.tipo, b.datos));
        escribir(&mut salida, &b.tipo, b.datos)?;
    }

    let despues = leer_bloques(&salida)?;
    let intactos_despues: Vec<_> = despues
        .iter()
        .filter(|b| !(&b.tipo == b"iTXt" && b.datos.starts_with(CLAVE_XMP)))
        .filter(|b| !(&b.tipo == b"eXIf" && opciones.quita_privados()))
        .map(|b| (b.tipo, b.datos))
        .collect();
    if intactos_antes != intactos_despues {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

/// Limpieza profunda: solo quedan los bloques de la imagen.
pub fn limpiar_todo(d: &[u8]) -> Result<Vec<u8>, Error> {
    let bloques = leer_bloques(d)?;
    let mut salida = Vec::with_capacity(d.len());
    salida.extend_from_slice(FIRMA);
    let mut antes = Vec::new();
    for b in bloques.iter().filter(|b| DE_IMAGEN.contains(&&b.tipo)) {
        antes.push((b.tipo, b.datos));
        escribir(&mut salida, &b.tipo, b.datos)?;
    }
    let despues: Vec<_> = leer_bloques(&salida)?.iter().map(|b| (b.tipo, b.datos)).collect();
    if antes != despues {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

/// CRC-32 de los bloques PNG.
struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Self(0xFFFF_FFFF)
    }

    fn actualizar(&mut self, datos: &[u8]) {
        for &b in datos {
            self.0 ^= b as u32;
            for _ in 0..8 {
                self.0 = if self.0 & 1 != 0 { (self.0 >> 1) ^ 0xEDB8_8320 } else { self.0 >> 1 };
            }
        }
    }

    fn valor(&self) -> u32 {
        !self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analizar, c2pa, limpiar as limpiar_todo};

    fn png(bloques: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut v = FIRMA.to_vec();
        for (tipo, datos) in bloques {
            escribir(&mut v, tipo, datos).unwrap();
        }
        v
    }

    #[test]
    fn crc_conocido() {
        let mut c = Crc32::new();
        c.actualizar(b"IEND");
        assert_eq!(c.valor(), 0xAE42_6082);
    }

    #[test]
    fn quita_c2pa_xmp_y_privados() {
        let ihdr = (b"IHDR", vec![0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        let idat = (b"IDAT", vec![1, 2, 3, 4, 5]);
        let xml = br#"<rdf:Description exif:GPSLatitude="1" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/>"#;
        let datos = png(&[
            ihdr.clone(),
            (b"caBX", c2pa::tests::manifiesto_de_prueba()),
            (b"iTXt", itxt_xmp(xml)),
            (b"eXIf", exif::tests::tiff_de_prueba()),
            idat.clone(),
            (b"IEND", vec![]),
        ]);
        let a = analizar(&datos).unwrap();
        assert!(a.tiene_marca() && a.xmp_ia && a.bloques_c2pa == 1);
        assert!(a.privados.gps && a.privados.serie);
        assert_eq!(a.info.c2pa.herramientas, vec!["Generate Fill".to_string()]);

        let (salida, _) = limpiar_todo(&datos, Opciones { privacidad: true, profunda: false }).unwrap();
        let b = analizar(&salida).unwrap();
        assert!(!b.tiene_marca() && !b.privados.alguno());
        // Las partes de la imagen siguen ahí, iguales.
        let bloques = leer_bloques(&salida).unwrap();
        assert!(bloques.iter().any(|x| &x.tipo == b"IDAT" && x.datos == [1, 2, 3, 4, 5]));
        assert!(bloques.iter().all(|x| &x.tipo != b"caBX"));
    }

    #[test]
    fn limpieza_profunda() {
        let datos = png(&[
            (b"IHDR", vec![0; 13]),
            (b"iCCP", b"perfil".to_vec()),
            (b"tEXt", b"Author\0Nicolas".to_vec()),
            (b"tIME", vec![7; 7]),
            (b"IDAT", vec![1, 2, 3]),
            (b"IEND", vec![]),
        ]);
        let a = analizar(&datos).unwrap();
        assert_eq!(a.metadatos, vec!["tEXt", "tIME"]);
        let profunda = Opciones { privacidad: false, profunda: true };
        let (salida, _) = limpiar_todo(&datos, profunda).unwrap();
        let esperado =
            png(&[(b"IHDR", vec![0; 13]), (b"iCCP", b"perfil".to_vec()), (b"IDAT", vec![1, 2, 3]), (b"IEND", vec![])]);
        assert_eq!(salida, esperado);
    }

    #[test]
    fn detecta_stable_diffusion() {
        let a1111 = "un gato\nNegative prompt: feo\nSteps: 20, Sampler: Euler a, CFG scale: 7, Model: sd_xl";
        let comfy = r#"{"3": {"class_type": "KSampler", "inputs": {"steps": 20}}}"#;
        let bloque = |clave: &str, v: &[u8]| [clave.as_bytes(), v].concat();
        let comprimido = miniz_oxide::deflate::compress_to_vec_zlib(a1111.as_bytes(), 6);
        for (tipo, datos, campo) in [
            (b"tEXt", bloque("parameters\0", a1111.as_bytes()), "parameters"),
            (b"iTXt", bloque("parameters\0\0\0\0\0", a1111.as_bytes()), "parameters"),
            (b"zTXt", bloque("parameters\0\0", &comprimido), "parameters"),
            (b"iTXt", bloque("parameters\0\x01\0\0\0", &comprimido), "parameters"),
            (b"tEXt", bloque("prompt\0", comfy.as_bytes()), "prompt"),
            (b"tEXt", bloque("Software\0", b"NovelAI"), "Software"),
        ] {
            let datos = png(&[(b"IHDR", vec![0; 13]), (tipo, datos), (b"IEND", vec![])]);
            let a = analizar(&datos).unwrap();
            assert_eq!(a.pistas_ia.len(), 1, "{campo}");
            assert_eq!(a.pistas_ia[0].campo, campo);
            let (salida, _) = limpiar_todo(&datos, Opciones { privacidad: false, profunda: true }).unwrap();
            assert!(analizar(&salida).unwrap().pistas_ia.is_empty());
        }
        for t in ["Software\0Adobe Photoshop", "parameters\0ISO 100", "prompt\0hola", "Comment\0La profesora", "roto"] {
            let datos = png(&[(b"IHDR", vec![0; 13]), (b"tEXt", t.as_bytes().to_vec()), (b"IEND", vec![])]);
            assert!(analizar(&datos).unwrap().pistas_ia.is_empty(), "{t}");
        }
    }

    #[test]
    fn xmp_comprimido() {
        let xml = br#"<x Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/>"#;
        let mut itxt = CLAVE_XMP.to_vec();
        itxt.extend_from_slice(&[0, 1, 0, 0, 0]);
        itxt.extend(miniz_oxide::deflate::compress_to_vec_zlib(xml, 6));
        let datos = png(&[(b"IHDR", vec![0; 13]), (b"iTXt", itxt), (b"IEND", vec![])]);
        assert!(analizar(&datos).unwrap().xmp_ia);
        let (salida, _) = limpiar_todo(&datos, Opciones::default()).unwrap();
        assert!(!analizar(&salida).unwrap().tiene_marca());
    }
}
