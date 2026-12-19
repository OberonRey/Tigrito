//! HEIC / HEIF / AVIF (ISO BMFF).
//!
//! En estos formatos los datos se referencian por posición absoluta, así que
//! todo se cambia **sin mover bytes**:
//! - La caja `uuid` de C2PA se convierte en una caja `free` (relleno) a cero.
//! - El XMP y el EXIF se limpian en su sitio, con el mismo largo.

use super::{Error, Opciones, Partes, exif, xmp};
use std::ops::Range;

const UUID_C2PA: [u8; 16] = [
    0xd8, 0xfe, 0xc3, 0xd6, 0x1b, 0x0e, 0x48, 0x3c, 0x92, 0x97, 0x58, 0x28, 0x87, 0x7e, 0xc4, 0x81,
];

const MARCAS: &[&[u8; 4]] = &[
    b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1", b"avif", b"avis",
];

pub fn es_heif(d: &[u8]) -> bool {
    d.len() >= 12 && &d[4..8] == b"ftyp" && MARCAS.iter().any(|m| &d[8..12] == *m)
}

/// Cajas C2PA de primer nivel: (rango completo, largo de la cabecera).
fn cajas_c2pa(d: &[u8]) -> Result<Vec<(Range<usize>, usize)>, Error> {
    let mut v = Vec::new();
    let mut i = 0usize;
    while i + 8 <= d.len() {
        let mut largo = u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as u64;
        let mut cabecera = 8;
        if largo == 1 {
            let b: [u8; 8] = d
                .get(i + 8..i + 16)
                .ok_or(Error::Danado("caja HEIF incompleta"))?
                .try_into()
                .unwrap();
            largo = u64::from_be_bytes(b);
            cabecera = 16;
        } else if largo == 0 {
            largo = (d.len() - i) as u64;
        }
        let largo = usize::try_from(largo).map_err(|_| Error::Danado("caja HEIF demasiado grande"))?;
        if largo < cabecera || i + largo > d.len() {
            return Err(Error::Danado("caja HEIF inválida"));
        }
        if &d[i + 4..i + 8] == b"uuid" && d.get(i + cabecera..i + cabecera + 16) == Some(&UUID_C2PA) {
            v.push((i..i + largo, cabecera));
        }
        i += largo;
    }
    Ok(v)
}

fn buscar(d: &[u8], aguja: &[u8], desde: usize) -> Option<usize> {
    d.get(desde..)?.windows(aguja.len()).position(|w| w == aguja).map(|p| p + desde)
}

fn fuera_de(rangos: &[(Range<usize>, usize)], p: usize) -> bool {
    !rangos.iter().any(|(r, _)| r.contains(&p))
}

/// Paquetes XMP (`<x:xmpmeta …</x:xmpmeta>`) fuera de las cajas C2PA.
fn rangos_xmp(d: &[u8], c2pa: &[(Range<usize>, usize)]) -> Vec<Range<usize>> {
    let mut v = Vec::new();
    let mut desde = 0;
    while let Some(inicio) = buscar(d, b"<x:xmpmeta", desde) {
        let Some(fin) = buscar(d, b"</x:xmpmeta>", inicio) else { break };
        let fin = fin + b"</x:xmpmeta>".len();
        if fuera_de(c2pa, inicio) {
            v.push(inicio..fin);
        }
        desde = fin;
    }
    v
}

/// Inicio del TIFF del EXIF (después de "Exif\0\0"), fuera de las cajas C2PA.
fn inicio_exif(d: &[u8], c2pa: &[(Range<usize>, usize)]) -> Option<usize> {
    [&b"Exif\0\0II*\0"[..], &b"Exif\0\0MM\0*"[..]]
        .iter()
        .filter_map(|a| buscar(d, a, 0))
        .filter(|&p| fuera_de(c2pa, p))
        .min()
        .map(|p| p + 6)
}

pub fn partes(d: &[u8]) -> Result<Partes, Error> {
    let c2pa = cajas_c2pa(d)?;
    let mut p = Partes::default();
    for (r, _) in &c2pa {
        p.bloques_c2pa += 1;
        p.c2pa.extend_from_slice(&d[r.clone()]);
    }
    p.xmp = rangos_xmp(d, &c2pa).into_iter().map(|r| d[r].to_vec()).collect();
    p.exif = inicio_exif(d, &c2pa).map(|i| d[i..].to_vec());
    if !p.xmp.is_empty() {
        p.anotar("XMP");
    }
    if p.exif.as_deref().is_some_and(|t| !exif::solo_orientacion(t)) {
        p.anotar("EXIF");
    }
    Ok(p)
}

/// Limpieza profunda sin mover bytes: C2PA a relleno, XMP en blanco y EXIF vaciado.
/// (En HEIF la orientación va en la caja `irot`, que no se toca.)
pub fn limpiar_todo(d: &[u8]) -> Result<Vec<u8>, Error> {
    let c2pa = cajas_c2pa(d)?;
    let xmps = rangos_xmp(d, &c2pa);
    let exif_inicio = inicio_exif(d, &c2pa);
    let mut salida = d.to_vec();
    for (r, cabecera) in &c2pa {
        salida[r.start + 4..r.start + 8].copy_from_slice(b"free");
        salida[r.start + cabecera..r.end].fill(0);
    }
    for r in &xmps {
        salida[r.clone()].fill(b' ');
    }
    if let Some(i) = exif_inicio {
        exif::vaciar_en_sitio(&mut salida[i..]);
    }
    let permitido = |p: usize| {
        c2pa.iter().any(|(r, _)| r.contains(&p))
            || xmps.iter().any(|r| r.contains(&p))
            || exif_inicio.is_some_and(|i| p >= i)
    };
    if salida.len() != d.len() || d.iter().zip(&salida).enumerate().any(|(p, (a, b))| a != b && !permitido(p)) {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

pub fn limpiar(d: &[u8], opciones: Opciones) -> Result<Vec<u8>, Error> {
    let c2pa = cajas_c2pa(d)?;
    let xmps = rangos_xmp(d, &c2pa);
    let exif_inicio = inicio_exif(d, &c2pa);
    let mut salida = d.to_vec();

    for (r, cabecera) in &c2pa {
        salida[r.start + 4..r.start + 8].copy_from_slice(b"free");
        salida[r.start + cabecera..r.end].fill(0);
    }
    for r in &xmps {
        xmp::limpiar_en_sitio(&mut salida[r.clone()], opciones.quita_privados());
    }
    if opciones.quita_privados()
        && let Some(i) = exif_inicio
    {
        exif::limpiar_privados(&mut salida[i..]);
    }

    // Verificación: mismo largo y ningún cambio fuera de las zonas permitidas.
    let permitido = |p: usize| {
        c2pa.iter().any(|(r, _)| r.contains(&p))
            || xmps.iter().any(|r| r.contains(&p))
            || (opciones.quita_privados() && exif_inicio.is_some_and(|i| p >= i))
    };
    if salida.len() != d.len() || d.iter().zip(&salida).enumerate().any(|(p, (a, b))| a != b && !permitido(p)) {
        return Err(Error::Verificacion);
    }
    Ok(salida)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpieza::{analizar, c2pa, limpiar as limpiar_todo};

    fn caja(tipo: &[u8; 4], contenido: &[u8]) -> Vec<u8> {
        let mut v = ((contenido.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(tipo);
        v.extend_from_slice(contenido);
        v
    }

    fn heic() -> Vec<u8> {
        let mut uuid = UUID_C2PA.to_vec();
        uuid.extend(c2pa::tests::manifiesto_de_prueba());
        let xmp = br#"<x:xmpmeta><rdf:Description Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia" photoshop:City="Valparaiso"/></x:xmpmeta>"#;
        let mut mdat = b"imagen-hevc".to_vec();
        mdat.extend_from_slice(xmp);
        [
            caja(b"ftyp", b"heic\0\0\0\0mif1heic"),
            caja(b"meta", b"iloc-que-apunta-por-posicion"),
            caja(b"uuid", &uuid),
            caja(b"mdat", &mdat),
        ]
        .concat()
    }

    #[test]
    fn convierte_c2pa_en_relleno_y_limpia_xmp_en_sitio() {
        let datos = heic();
        assert!(es_heif(&datos));
        let a = analizar(&datos).unwrap();
        assert!(a.bloques_c2pa == 1 && a.xmp_ia && a.privados.gps);

        let (salida, _) = limpiar_todo(&datos, Opciones { privacidad: true, profunda: false }).unwrap();
        assert_eq!(salida.len(), datos.len());
        let b = analizar(&salida).unwrap();
        assert!(!b.tiene_marca() && !b.privados.alguno());
        assert!(super::buscar(&salida, b"free", 0).is_some());
        assert!(super::buscar(&salida, b"imagen-hevc", 0).is_some());
    }

    #[test]
    fn limpieza_profunda_en_sitio() {
        let datos = heic();
        let profunda = Opciones { privacidad: false, profunda: true };
        let (salida, _) = limpiar_todo(&datos, profunda).unwrap();
        assert_eq!(salida.len(), datos.len());
        let b = analizar(&salida).unwrap();
        assert!(b.metadatos.is_empty() && !b.necesita_limpieza(profunda));
    }
}
