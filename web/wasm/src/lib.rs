//! Tigrito en el navegador. Expone el núcleo a JavaScript con WebAssembly:
//! las fotos se analizan y limpian dentro del navegador, sin subirse a
//! ningún servidor.

use tigrito_nucleo::{self as nucleo, Error, Opciones};
use wasm_bindgen::prelude::*;

/// Opciones según el nivel elegido en la página:
/// 0 = solo la marca de IA, 1 = también datos privados, 2 = limpieza profunda.
fn opciones(nivel: u8) -> Opciones {
    Opciones { privacidad: nivel >= 1, profunda: nivel >= 2 }
}

fn codigo_error(e: &Error) -> &'static str {
    match e {
        Error::NoSoportado => "no_soportado",
        Error::Danado(_) => "danado",
        Error::Io(_) => "io",
        Error::Verificacion => "verificacion",
    }
}

/// Texto JSON con comillas y caracteres especiales escapados.
fn texto(s: &str) -> String {
    let mut v = String::with_capacity(s.len() + 2);
    v.push('"');
    for c in s.chars() {
        match c {
            '"' => v.push_str("\\\""),
            '\\' => v.push_str("\\\\"),
            '\n' => v.push_str("\\n"),
            '\r' => v.push_str("\\r"),
            '\t' => v.push_str("\\t"),
            c if (c as u32) < 0x20 => v.push_str(&format!("\\u{:04x}", c as u32)),
            c => v.push(c),
        }
    }
    v.push('"');
    v
}

fn opcional(s: &Option<String>) -> String {
    s.as_deref().map(texto).unwrap_or_else(|| "null".into())
}

fn lista<'a>(v: impl IntoIterator<Item = &'a str>) -> String {
    let partes: Vec<String> = v.into_iter().map(texto).collect();
    format!("[{}]", partes.join(","))
}

/// Analiza una foto y devuelve un JSON con lo que tiene.
#[wasm_bindgen]
pub fn analizar(datos: &[u8]) -> String {
    let a = match nucleo::analizar(datos) {
        Ok(a) => a,
        Err(e) => return format!(r#"{{"ok":false,"error":"{}"}}"#, codigo_error(&e)),
    };
    let c = &a.info.c2pa;
    let i = &a.info;
    let necesita: Vec<String> =
        (0..3).map(|n| a.necesita_limpieza(opciones(n)).to_string()).collect();
    format!(
        concat!(
            r#"{{"ok":true,"formato":{},"marca":{},"bloques_c2pa":{},"xmp_ia":{},"#,
            r#""ediciones":{},"herramientas":{},"firmante":{},"tipo":{},"#,
            r#""privados":{{"gps":{},"serie":{},"autor":{}}},"#,
            r#""valores":{{"gps":{},"serie":{},"autor":{},"camara":{},"objetivo":{},"fecha":{}}},"#,
            r#""metadatos":{},"necesita":[{}],"pistas":[{}]}}"#
        ),
        texto(a.formato.nombre()),
        a.tiene_marca(),
        a.bloques_c2pa,
        a.xmp_ia,
        if a.bloques_c2pa > 0 { c.ediciones } else { 0 },
        lista(c.herramientas.iter().map(String::as_str)),
        opcional(&c.firmante),
        opcional(&i.tipo_ia),
        a.privados.gps,
        a.privados.serie,
        a.privados.autor,
        opcional(&i.gps),
        opcional(&i.serie),
        opcional(&i.autor),
        opcional(&i.camara),
        opcional(&i.objetivo),
        opcional(&i.fecha),
        lista(a.metadatos.iter().copied()),
        necesita.join(","),
        a.pistas_ia
            .iter()
            .map(|x| format!(r#"{{"campo":{},"valor":{}}}"#, texto(&x.campo), texto(&x.valor)))
            .collect::<Vec<_>>()
            .join(","),
    )
}

/// Devuelve la foto limpia. Si algo falla, lanza un error con un código
/// ("no_soportado", "danado", "verificacion").
#[wasm_bindgen]
pub fn limpiar(datos: &[u8], nivel: u8) -> Result<Vec<u8>, JsError> {
    nucleo::limpiar(datos, opciones(nivel))
        .map(|(salida, _)| salida)
        .map_err(|e| JsError::new(codigo_error(&e)))
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
