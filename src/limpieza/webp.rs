//! WebP (RIFF): C2PA en el bloque `C2PA`, XMP en `XMP ` y EXIF en `EXIF`.

use super::{Error, Opciones, Partes, exif, xmp};

struct Bloque<'a> {
    tipo: [u8; 4],
    datos: &'a [u8],
}

pub fn es_webp(d: &[u8]) -> bool {
    d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP"
}

fn leer_bloques(d: &[u8]) -> Result<Vec<Bloque<'_>>, Error> {
    let mut v = Vec::new();
    let mut i = 12;
    while i + 8 <= d.len() {
        let tipo = [d[i], d[i + 1], d[i + 2], d[i + 3]];
        let largo = u32::from_le_bytes([d[i + 4], d[i + 5], d[i + 6], d[i + 7]]) as usize;
        let datos = d.get(i + 8..i + 8 + largo).ok_or(Error::Danado("bloque WebP incompleto"))?;
        v.push(Bloque { tipo, datos });
        i += 8 + largo + (largo & 1); // relleno a par
    }
    Ok(v)
}

/// El EXIF de WebP a veces lleva delante "Exif\0\0".
fn inicio_tiff(datos: &[u8]) -> usize {
    if datos.starts_with(b"Exif\0\0") { 6 } else { 0 }
}

fn escribir(salida: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) -> Result<(), Error> {
    let largo = u32::try_from(datos.len()).map_err(|_| Error::Verificacion)?;
    salida.extend_from_slice(tipo);
    salida.extend_from_slice(&largo.to_le_bytes());
    salida.extend_from_slice(datos);
    if datos.len() % 2 == 1 {
        salida.push(0);
    }
    Ok(())
}

pub fn partes(d: &[u8]) -> Result<Partes, Error> {
    let mut p = Partes::default();
    for b in leer_bloques(d)? {
        match &b.tipo {
            b"C2PA" => {
                p.bloques_c2pa += 1;
                p.c2pa.extend_from_slice(b.datos);
            }
            b"XMP " => p.xmp.push(b.datos.to_vec()),
            b"EXIF" if p.exif.is_none() => p.exif = Some(b.datos[inicio_tiff(b.datos)..].to_vec()),
            _ => {}
        }
    }
    Ok(p)
}

pub fn limpiar(d: &[u8], opciones: Opciones) -> Result<Vec<u8>, Error> {
    let bloques = leer_bloques(d)?;
    let mut salida = Vec::with_capacity(d.len());
    salida.extend_from_slice(b"RIFF\0\0\0\0WEBP");
    let mut intactos_antes = Vec::new();
    for b in &bloques {
        match &b.tipo {
            b"C2PA" => continue,
            b"XMP " => {
                escribir(&mut salida, b"XMP ", &xmp::limpiar(b.datos, opciones.privacidad))?;
                continue;
            }
            b"EXIF" if opciones.privacidad => {
                let mut datos = b.datos.to_vec();
                let i = inicio_tiff(&datos);
                exif::limpiar_privados(&mut datos[i..]);
                escribir(&mut salida, b"EXIF", &datos)?;
                continue;
            }
            _ => {}
        }
        intactos_antes.push((b.tipo, b.datos));
        escribir(&mut salida, &b.tipo, b.datos)?;
    }
    let total = u32::try_from(salida.len() - 8).map_err(|_| Error::Verificacion)?;
    salida[4..8].copy_from_slice(&total.to_le_bytes());

    let despues = leer_bloques(&salida)?;
    let intactos_despues: Vec<_> = despues
        .iter()
        .filter(|b| &b.tipo != b"XMP " && !(&b.tipo == b"EXIF" && opciones.privacidad))
        .map(|b| (b.tipo, b.datos))
        .collect();
    if intactos_antes != intactos_despues {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpieza::{analizar, c2pa, limpiar as limpiar_todo};

    fn webp(bloques: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut v = b"RIFF\0\0\0\0WEBP".to_vec();
        for (tipo, datos) in bloques {
            escribir(&mut v, tipo, datos).unwrap();
        }
        let total = (v.len() - 8) as u32;
        v[4..8].copy_from_slice(&total.to_le_bytes());
        v
    }

    #[test]
    fn quita_c2pa_y_xmp() {
        let xml = br#"<rdf:Description Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia" dc:format="image/webp"/>"#;
        let vp8 = (b"VP8 ", vec![9, 8, 7]); // largo impar: prueba el relleno
        let datos = webp(&[
            (b"VP8X", vec![0; 10]),
            vp8.clone(),
            (b"C2PA", c2pa::tests::manifiesto_de_prueba()),
            (b"XMP ", xml.to_vec()),
        ]);
        let a = analizar(&datos).unwrap();
        assert!(a.bloques_c2pa == 1 && a.xmp_ia);
        let (salida, _) = limpiar_todo(&datos, Opciones::default()).unwrap();
        assert!(!analizar(&salida).unwrap().tiene_marca());
        let esperado = webp(&[
            (b"VP8X", vec![0; 10]),
            vp8,
            (b"XMP ", br#"<rdf:Description dc:format="image/webp"/>"#.to_vec()),
        ]);
        assert_eq!(salida, esperado);
    }
}
