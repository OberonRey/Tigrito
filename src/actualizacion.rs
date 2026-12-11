//! Aviso de versión nueva: al abrir, consulta en segundo plano la última
//! versión publicada en GitHub. No envía ningún dato de las fotos.

use std::time::Duration;

const API: &str = "https://api.github.com/repos/OberonRey/Tigrito/releases/latest";
pub const PAGINA: &str = "https://github.com/OberonRey/Tigrito/releases/latest";

#[derive(Debug, Clone, PartialEq)]
pub struct Nueva {
    pub version: String,
}

/// "v1.2.3" → [1, 2, 3]
fn numeros(version: &str) -> Vec<u64> {
    version
        .trim_start_matches(['v', 'V'])
        .split(['.', '-'])
        .map_while(|p| p.parse().ok())
        .collect()
}

fn es_mas_nueva(remota: &str, actual: &str) -> bool {
    numeros(remota) > numeros(actual)
}

/// Lee `"tag_name": "v0.3.0"` del JSON sin necesidad de un analizador completo.
fn etiqueta(json: &str) -> Option<String> {
    let resto = &json[json.find("\"tag_name\"")? + 10..];
    let resto = &resto[resto.find('"')? + 1..];
    Some(resto[..resto.find('"')?].to_string())
}

/// Devuelve la versión nueva si la hay. Cualquier error (sin internet, etc.)
/// simplemente no muestra aviso.
pub fn buscar() -> Option<Nueva> {
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    let mut respuesta = agente
        .get(API)
        .header("User-Agent", concat!("Tigrito/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let json = respuesta.body_mut().read_to_string().ok()?;
    let version = etiqueta(&json)?;
    es_mas_nueva(&version, env!("CARGO_PKG_VERSION"))
        .then(|| Nueva { version: version.trim_start_matches('v').to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("v0.3.1", "0.3.0"));
        assert!(es_mas_nueva("v1.0.0", "0.9.9"));
        assert!(!es_mas_nueva("v0.3.0", "0.3.0"));
        assert!(!es_mas_nueva("v0.2.9", "0.3.0"));
    }

    #[test]
    fn lee_etiqueta() {
        let json = r#"{"url":"x","tag_name": "v0.3.0","name":"Tigrito"}"#;
        assert_eq!(etiqueta(json).as_deref(), Some("v0.3.0"));
    }
}
