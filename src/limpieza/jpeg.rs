//! JPEG: C2PA en segmentos APP11 (JUMBF), XMP y EXIF en segmentos APP1.

use super::{Error, Opciones, Partes, exif, xmp};

const FIRMA_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const FIRMA_XMP_EXT: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const FIRMA_EXIF: &[u8] = b"Exif\0\0";
/// Firma + GUID (32) + longitud total (4) + desplazamiento (4).
const CABECERA_XMP_EXT: usize = FIRMA_XMP_EXT.len() + 32 + 4 + 4;

const APP1: u8 = 0xE1;
const APP11: u8 = 0xEB;
const SOS: u8 = 0xDA;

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
        if self.fin - self.inicio <= 2 { &[] } else { &datos[self.inicio + 4..self.fin] }
    }
}

/// Recorre los segmentos de cabecera hasta los datos de imagen (SOS).
/// Devuelve los segmentos y la posición del marcador SOS.
fn leer_segmentos(datos: &[u8]) -> Result<(Vec<Segmento>, usize), Error> {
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
        let Some(&marcador) = datos.get(i) else {
            return Err(Error::Danado("fin de archivo inesperado"));
        };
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
    (contenido.len() >= 8 && contenido.starts_with(b"JP"))
        .then(|| u16::from_be_bytes([contenido[2], contenido[3]]))
}

/// Instancias JUMBF que pertenecen a un manifiesto C2PA.
fn instancias_c2pa(datos: &[u8], segmentos: &[Segmento]) -> Vec<u16> {
    let mut instancias = Vec::new();
    for s in segmentos.iter().filter(|s| s.marcador == APP11) {
        let c = s.contenido(datos);
        if let Some(en) = instancia_jumbf(c)
            && super::contiene(c, b"c2pa")
            && !instancias.contains(&en)
        {
            instancias.push(en);
        }
    }
    instancias
}

fn es_c2pa(datos: &[u8], s: &Segmento, instancias: &[u16]) -> bool {
    s.marcador == APP11
        && instancia_jumbf(s.contenido(datos)).is_some_and(|en| instancias.contains(&en))
}

/// XMP extendido completo (los trozos unidos por desplazamiento).
fn xmp_extendido(datos: &[u8], segmentos: &[Segmento]) -> Vec<u8> {
    let mut trozos: Vec<(u32, &[u8])> = segmentos
        .iter()
        .filter(|s| s.marcador == APP1)
        .map(|s| s.contenido(datos))
        .filter(|c| c.starts_with(FIRMA_XMP_EXT) && c.len() >= CABECERA_XMP_EXT)
        .map(|c| {
            let p = FIRMA_XMP_EXT.len() + 32 + 4;
            (u32::from_be_bytes([c[p], c[p + 1], c[p + 2], c[p + 3]]), &c[CABECERA_XMP_EXT..])
        })
        .collect();
    trozos.sort_by_key(|t| t.0);
    trozos.into_iter().flat_map(|t| t.1.iter().copied()).collect()
}

pub fn partes(datos: &[u8]) -> Result<Partes, Error> {
    let (segmentos, _) = leer_segmentos(datos)?;
    let instancias = instancias_c2pa(datos, &segmentos);
    let mut p = Partes::default();
    for s in &segmentos {
        let c = s.contenido(datos);
        if es_c2pa(datos, s, &instancias) {
            p.bloques_c2pa += 1;
            p.c2pa.extend_from_slice(c);
        } else if s.marcador == APP1 {
            if let Some(xml) = c.strip_prefix(FIRMA_XMP) {
                p.xmp.push(xml.to_vec());
            } else if let Some(tiff) = c.strip_prefix(FIRMA_EXIF)
                && p.exif.is_none()
            {
                p.exif = Some(tiff.to_vec());
            }
        }
    }
    let ext = xmp_extendido(datos, &segmentos);
    if !ext.is_empty() {
        p.xmp.push(ext);
    }
    Ok(p)
}

fn escribir_app1(salida: &mut Vec<u8>, firma: &[u8], cuerpo: &[u8]) -> Result<(), Error> {
    let largo = u16::try_from(2 + firma.len() + cuerpo.len()).map_err(|_| Error::Verificacion)?;
    salida.extend_from_slice(&[0xFF, APP1]);
    salida.extend_from_slice(&largo.to_be_bytes());
    salida.extend_from_slice(firma);
    salida.extend_from_slice(cuerpo);
    Ok(())
}

/// Copia el JPEG sin las marcas. Los datos de imagen (desde SOS) se copian tal cual.
pub fn limpiar(datos: &[u8], opciones: Opciones) -> Result<Vec<u8>, Error> {
    let (segmentos, pos_sos) = leer_segmentos(datos)?;
    let instancias = instancias_c2pa(datos, &segmentos);
    let privacidad = opciones.privacidad;

    // El XMP extendido lleva un hash del conjunto: si hay que tocarlo, se quita entero.
    let ext = xmp_extendido(datos, &segmentos);
    let quitar_ext = !ext.is_empty()
        && (xmp::tiene_ia(&ext) || (privacidad && xmp::privados(&ext).alguno()));

    let mut salida = Vec::with_capacity(datos.len());
    salida.extend_from_slice(&datos[..2]);
    let mut exif_hecho = false;
    for s in &segmentos {
        let c = s.contenido(datos);
        if es_c2pa(datos, s, &instancias) {
            continue;
        }
        if s.marcador == APP1 {
            if quitar_ext && c.starts_with(FIRMA_XMP_EXT) {
                continue;
            }
            if let Some(xml) = c.strip_prefix(FIRMA_XMP) {
                let mut nuevo = xmp::limpiar(xml, privacidad);
                if quitar_ext {
                    nuevo = xmp::quitar_referencia_extendido(&nuevo);
                }
                escribir_app1(&mut salida, FIRMA_XMP, &nuevo)?;
                continue;
            }
            if privacidad && !exif_hecho && let Some(tiff) = c.strip_prefix(FIRMA_EXIF) {
                exif_hecho = true;
                let mut tiff = tiff.to_vec();
                exif::limpiar_privados(&mut tiff);
                escribir_app1(&mut salida, FIRMA_EXIF, &tiff)?;
                continue;
            }
        }
        salida.extend_from_slice(&datos[s.inicio..s.fin]);
    }
    let nuevo_sos = salida.len();
    salida.extend_from_slice(&datos[pos_sos..]);

    // Los datos de imagen tienen que quedar idénticos.
    let (_, sos_salida) = leer_segmentos(&salida)?;
    if sos_salida != nuevo_sos || salida[nuevo_sos..] != datos[pos_sos..] {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::limpieza::{analizar, limpiar as limpiar_todo};

    pub fn segmento(marcador: u8, contenido: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, marcador];
        v.extend_from_slice(&((contenido.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(contenido);
        v
    }

    pub fn jumbf(instancia: u16, cuerpo: &[u8]) -> Vec<u8> {
        let mut v = b"JP".to_vec();
        v.extend_from_slice(&instancia.to_be_bytes());
        v.extend_from_slice(&1u32.to_be_bytes());
        v.extend_from_slice(cuerpo);
        v
    }

    pub fn con_firma(firma: &[u8], cuerpo: &[u8]) -> Vec<u8> {
        let mut v = firma.to_vec();
        v.extend_from_slice(cuerpo);
        v
    }

    const IMAGEN: &[u8] = &[0xFF, 0xDA, 0x00, 0x02, 1, 2, 3, 0xFF, 0x00, 4, 0xFF, 0xD9];

    pub fn jpeg(segmentos: &[Vec<u8>]) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        for s in segmentos {
            v.extend_from_slice(s);
        }
        v.extend_from_slice(IMAGEN);
        v
    }

    const SIN_PRIVACIDAD: Opciones = Opciones { privacidad: false };

    #[test]
    fn foto_limpia_no_cambia() {
        let datos = jpeg(&[
            segmento(APP1, b"Exif\0\0datos"),
            segmento(APP1, &con_firma(FIRMA_XMP, br#"<rdf:Description Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"/>"#)),
        ]);
        assert!(!analizar(&datos).unwrap().tiene_marca());
        let (salida, _) = limpiar_todo(&datos, SIN_PRIVACIDAD).unwrap();
        assert_eq!(salida, datos);
    }

    #[test]
    fn quita_c2pa_con_segmentos_de_continuacion() {
        let exif = segmento(APP1, b"Exif\0\0datos");
        let ajena = segmento(APP11, &jumbf(2, b"otra caja JUMBF ajena"));
        let datos = jpeg(&[
            segmento(APP11, &jumbf(1, b"jumd....c2pa manifiesto")),
            segmento(APP11, &jumbf(1, b"continuacion sin la palabra")),
            ajena.clone(),
            exif.clone(),
        ]);
        assert_eq!(analizar(&datos).unwrap().bloques_c2pa, 2);
        let (salida, antes) = limpiar_todo(&datos, SIN_PRIVACIDAD).unwrap();
        assert_eq!(antes.bloques_c2pa, 2);
        assert_eq!(salida, jpeg(&[ajena, exif]));
    }

    #[test]
    fn quita_digital_source_type_ia() {
        let xml = br#"<rdf:Description a:b="1" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia"><Iptc4xmpExt:DigitalSourceType rdf:resource="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/></rdf:Description>"#;
        let datos = jpeg(&[segmento(APP1, &con_firma(FIRMA_XMP, xml))]);
        assert!(analizar(&datos).unwrap().xmp_ia);
        let (salida, _) = limpiar_todo(&datos, SIN_PRIVACIDAD).unwrap();
        let esperado = jpeg(&[segmento(
            APP1,
            &con_firma(FIRMA_XMP, br#"<rdf:Description a:b="1"></rdf:Description>"#),
        )]);
        assert_eq!(salida, esperado);
    }

    #[test]
    fn privacidad_en_exif() {
        let tiff = exif::tests::tiff_de_prueba();
        let datos = jpeg(&[segmento(APP1, &con_firma(FIRMA_EXIF, &tiff))]);
        let antes = analizar(&datos).unwrap();
        assert!(antes.privados.gps && antes.privados.serie && antes.privados.autor);
        // Sin la opción, no hay nada que hacer.
        let (igual, _) = limpiar_todo(&datos, SIN_PRIVACIDAD).unwrap();
        assert_eq!(igual, datos);
        let (salida, _) = limpiar_todo(&datos, Opciones { privacidad: true }).unwrap();
        assert_eq!(salida.len(), datos.len());
        assert!(!analizar(&salida).unwrap().privados.alguno());
    }
}
