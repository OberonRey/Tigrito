//! Miniaturas para el panel de detalles.
//!
//! Los JPEG se decodifican reducidos (1/2, 1/4 u 1/8) directamente, así una
//! foto de 60 MP se abre rápido y sin usar cientos de MB de memoria.

use crate::limpieza::{self, Formato};
use eframe::egui::ColorImage;
use image::{RgbaImage, imageops};
use std::path::Path;

pub struct Miniatura {
    pub imagen: ColorImage,
    /// Tamaño original de la foto.
    pub ancho: u32,
    pub alto: u32,
}

fn jpeg(datos: &[u8], max: u32) -> Option<(RgbaImage, u32, u32)> {
    let mut d = jpeg_decoder::Decoder::new(datos);
    d.read_info().ok()?;
    let info = d.info()?;
    let (ancho, alto) = (info.width as u32, info.height as u32);
    d.scale(max.min(u16::MAX as u32) as u16, max.min(u16::MAX as u32) as u16).ok()?;
    let pixeles = d.decode().ok()?;
    let info = d.info()?;
    let (w, h) = (info.width as u32, info.height as u32);
    let rgba: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => pixeles.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => pixeles.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        jpeg_decoder::PixelFormat::L16 => pixeles.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], 255]).collect(),
        jpeg_decoder::PixelFormat::CMYK32 => pixeles
            .as_chunks::<4>().0.iter()
            .flat_map(|p| {
                let k = p[3] as u32;
                let c = |v: u8| (v as u32 * k / 255) as u8;
                [c(p[0]), c(p[1]), c(p[2]), 255]
            })
            .collect(),
    };
    Some((RgbaImage::from_raw(w, h, rgba)?, ancho, alto))
}

pub fn miniatura(ruta: &Path, max: u32) -> Option<Miniatura> {
    // Los videos (y HEIC) no tienen miniatura: no vale la pena leerlos enteros.
    let mut cabecera = [0u8; 32];
    let n = std::io::Read::read(&mut std::fs::File::open(ruta).ok()?, &mut cabecera).ok()?;
    if Formato::detectar(&cabecera[..n]).is_none_or(|f| f.es_video() || f == Formato::Heif) {
        return None;
    }
    let datos = std::fs::read(ruta).ok()?;
    let (img, ancho, alto) = match Formato::detectar(&datos)? {
        Formato::Jpeg => jpeg(&datos, max)?,
        Formato::Png | Formato::Webp => {
            let img = image::load_from_memory(&datos).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            (img, w, h)
        }
        Formato::Heif | Formato::Mp4 | Formato::Mov => return None,
    };
    // Reduce al tamaño pedido manteniendo la proporción.
    let escala = (max as f32 / img.width().max(img.height()) as f32).min(1.0);
    let img = if escala < 1.0 {
        let w = ((img.width() as f32 * escala) as u32).max(1);
        let h = ((img.height() as f32 * escala) as u32).max(1);
        imageops::thumbnail(&img, w, h)
    } else {
        img
    };
    // Gira según la orientación EXIF.
    let (img, ancho, alto) = match limpieza::orientacion(&datos) {
        3 => (imageops::rotate180(&img), ancho, alto),
        6 => (imageops::rotate90(&img), alto, ancho),
        8 => (imageops::rotate270(&img), alto, ancho),
        _ => (img, ancho, alto),
    };
    let tam = [img.width() as usize, img.height() as usize];
    Some(Miniatura { imagen: ColorImage::from_rgba_unmultiplied(tam, img.as_raw()), ancho, alto })
}
