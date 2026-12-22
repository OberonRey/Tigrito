//! Lectura y limpieza del XMP (el XML de metadatos de Adobe).
//!
//! - Marca de IA: `DigitalSourceType` de IPTC con un valor de IA.
//! - Datos privados (opcional): ubicación GPS, números de serie y autor.

use super::{Pista, Privados};
use regex::bytes::{Match, Regex};
use std::ops::Range;
use std::sync::LazyLock;

/// Valores de `DigitalSourceType` que indican IA.
static RE_VALOR_IA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)algorithmicmedia|compositesynthetic").unwrap());

static RE_VALOR_DST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)digitalsourcetype/([A-Za-z]+)").unwrap());

/// Nombres (sin prefijo) de las propiedades que se pueden quitar, por categoría.
const NOMBRES_GPS: &str =
    r"GPS[A-Za-z]*|City|State|Country|CountryCode|Location|Sublocation|ProvinceState|CountryName";
const NOMBRES_SERIE: &str = r"SerialNumber|LensSerialNumber|BodySerialNumber";
const NOMBRES_AUTOR: &str = r"creator|Artist|OwnerName|CameraOwnerName|CreatorContactInfo";
const NOMBRE_IA: &str = r"DigitalSourceType";

/// Expresiones para encontrar una propiedad escrita como atributo,
/// como elemento vacío o como elemento con contenido.
struct Patrones {
    atributo: Regex,
    vacio: Regex,
    elemento: Regex,
}

impl Patrones {
    fn new(nombres: &str) -> Self {
        Self::con_opciones(nombres, "i")
    }

    /// Distingue mayúsculas: `dc:description` no es `rdf:Description`.
    fn exactos(nombres: &str) -> Self {
        Self::con_opciones(nombres, "")
    }

    fn con_opciones(nombres: &str, i: &str) -> Self {
        let n = format!(r"[A-Za-z0-9_\-]+:(?:{nombres})(?-u:\b)");
        Self {
            atributo: Regex::new(&format!(r#"(?{i}-u)\s+{n}\s*=\s*("[^"]*"|'[^']*')"#)).unwrap(),
            vacio: Regex::new(&format!(r"(?{i}s-u)<{n}[^>]*?/>")).unwrap(),
            elemento: Regex::new(&format!(r"(?{i}s-u)<{n}[^>]*>.*?</{n}\s*>")).unwrap(),
        }
    }

    fn coincidencias<'a>(&self, xml: &'a [u8]) -> Vec<Match<'a>> {
        let mut v: Vec<Match> = self
            .elemento
            .find_iter(xml)
            .chain(self.vacio.find_iter(xml))
            .chain(self.atributo.find_iter(xml))
            .collect();
        v.sort_by_key(|m| m.start());
        v
    }
}

static IA: LazyLock<Patrones> = LazyLock::new(|| Patrones::new(NOMBRE_IA));
/// `dcterms:provenance`: referencia al manifiesto C2PA. Si el C2PA ya no está
/// (o se quita), queda huérfana y se borra con la marca de IA.
static PROCEDENCIA: LazyLock<Patrones> = LazyLock::new(|| Patrones::new("provenance"));
/// Campos de texto donde algunas herramientas escriben su nombre.
static CAMPOS_TEXTO: LazyLock<Patrones> =
    LazyLock::new(|| Patrones::exactos("CreatorTool|Software|Credit|Source|description|title|Headline|Instructions"));

/// Generadores y frases que delatan IA en cualquier texto, también en títulos
/// y descripciones que escribe una persona.
static RE_GENERADOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:adobe firefly|midjourney|dall[\-·]e|dall[\s\-·]?e[\s\-]?[23]|stable[\s\-]?diffusion|openai|",
        r"chatgpt|google gemini|google ai|made with ai|ai[\s\-]generated|generated (?:with|by) ai|",
        r"generative (?:ai|fill|expand|remove)|generate[\s\-]fill|magic editor|galaxy ai|leonardo\.ai|",
        r"bing image creator|nano banana|novelai|comfyui|invokeai|automatic1111)\b"
    ))
    .unwrap()
});

/// Nombres que también son palabras o nombres de persona ("Sora", "Gemini"):
/// solo cuentan en los campos donde un programa escribe su propio nombre.
static RE_PROGRAMA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:firefly|gemini|dall[\s\-·]?e|generative|ideogram|copilot|sora|grok)\b").unwrap()
});

/// ¿El texto de este campo nombra un generador de IA?
pub(crate) fn es_generador(campo: &str, texto: &str) -> bool {
    const DE_PROGRAMA: [&str; 4] = ["CreatorTool", "Software", "Credit", "Source"];
    RE_GENERADOR.is_match(texto.as_bytes())
        || (DE_PROGRAMA.contains(&campo) && RE_PROGRAMA.is_match(texto.as_bytes()))
}

static RE_ETIQUETAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
static RE_VALOR_ATRIBUTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"=\s*["']([^"']*)["']"#).unwrap());
static RE_NOMBRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u)[A-Za-z0-9_\-]+:([A-Za-z]+)").unwrap());

fn es_referencia_c2pa(m: &Match) -> bool {
    String::from_utf8_lossy(m.as_bytes()).to_lowercase().contains("c2pa")
}

/// Texto legible de una propiedad (atributo o elemento) del XMP.
fn texto_de(m: &Match) -> String {
    let b = m.as_bytes();
    let valor = if b.trim_ascii_start().starts_with(b"<") {
        RE_ETIQUETAS.replace_all(b, &b" "[..]).into_owned()
    } else {
        RE_VALOR_ATRIBUTO.captures(b).map(|c| c[1].to_vec()).unwrap_or_default()
    };
    let t = String::from_utf8_lossy(&valor).split_whitespace().collect::<Vec<_>>().join(" ");
    recortar(&t)
}

/// Deja como mucho 70 caracteres, para mostrarlo en una línea.
pub(crate) fn recortar(t: &str) -> String {
    if t.chars().count() > 70 { format!("{}…", t.chars().take(70).collect::<String>()) } else { t.to_string() }
}

/// Otras pistas de IA que no son la marca oficial: el nombre de un generador
/// en un campo de texto, o una referencia a un C2PA que ya no está.
pub fn pistas(xml: &[u8]) -> Vec<Pista> {
    let mut v = Vec::new();
    if PROCEDENCIA.coincidencias(xml).iter().any(es_referencia_c2pa) {
        v.push(Pista { campo: "dcterms:provenance".into(), valor: "C2PA".into() });
    }
    for m in CAMPOS_TEXTO.coincidencias(xml) {
        let texto = texto_de(&m);
        let campo = RE_NOMBRE
            .captures(m.as_bytes())
            .map(|c| String::from_utf8_lossy(&c[1]).into_owned())
            .unwrap_or_default();
        if es_generador(&campo, &texto) {
            v.push(Pista { campo, valor: texto });
        }
    }
    v
}
static GPS: LazyLock<Patrones> = LazyLock::new(|| Patrones::new(NOMBRES_GPS));
static SERIE: LazyLock<Patrones> = LazyLock::new(|| Patrones::new(NOMBRES_SERIE));
static AUTOR: LazyLock<Patrones> = LazyLock::new(|| Patrones::new(NOMBRES_AUTOR));

/// Un atributo vacío (`x:City=""`) no cuenta como dato privado.
fn tiene_valor(m: &Match) -> bool {
    let b = m.as_bytes();
    !(b.ends_with(b"\"\"") || b.ends_with(b"''"))
}

pub fn tiene_ia(xml: &[u8]) -> bool {
    IA.coincidencias(xml).iter().any(|m| RE_VALOR_IA.is_match(m.as_bytes()))
}

/// El valor de `DigitalSourceType` de IA, por ejemplo `compositeWithTrainedAlgorithmicMedia`.
pub fn valor_ia(xml: &[u8]) -> Option<String> {
    IA.coincidencias(xml).iter().find_map(|m| {
        let c = RE_VALOR_DST.captures(m.as_bytes())?;
        let valor = String::from_utf8_lossy(&c[1]).into_owned();
        RE_VALOR_IA.is_match(valor.as_bytes()).then_some(valor)
    })
}

/// Valor de un atributo `prefijo:Nombre="valor"` (el primero que aparezca).
fn atributo(xml: &[u8], nombres: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?i-u)[A-Za-z0-9_\-]+:(?:{nombres})\s*=\s*"([^"]+)""#)).ok()?;
    let c = re.captures(xml)?;
    Some(String::from_utf8_lossy(&c[1]).into_owned())
}

static RE_CREADOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is-u)<dc:creator(?-u:\b)[^>]*>.*?<rdf:li[^>]*>([^<]+)</rdf:li>").unwrap()
});

/// Valores legibles de los datos privados: (ubicación, número de serie, autor).
pub fn valores_privados(xml: &[u8]) -> (Option<String>, Option<String>, Option<String>) {
    let lat = atributo(xml, "GPSLatitude");
    let lon = atributo(xml, "GPSLongitude");
    let ciudad = atributo(xml, "City");
    let gps = match (lat, lon, ciudad) {
        (Some(la), Some(lo), Some(c)) => Some(format!("{c} ({la}, {lo})")),
        (Some(la), Some(lo), None) => Some(format!("{la}, {lo}")),
        (_, _, Some(c)) => Some(c),
        _ => None,
    };
    let serie = atributo(xml, "BodySerialNumber|SerialNumber|LensSerialNumber");
    let autor = RE_CREADOR
        .captures(xml)
        .map(|c| String::from_utf8_lossy(&c[1]).trim().to_string())
        .or_else(|| atributo(xml, "Artist|OwnerName|CameraOwnerName"));
    (gps, serie, autor)
}

pub fn privados(xml: &[u8]) -> Privados {
    let hay = |p: &Patrones| p.coincidencias(xml).iter().any(tiene_valor);
    Privados { gps: hay(&GPS), serie: hay(&SERIE), autor: hay(&AUTOR) }
}

/// Rangos a quitar, ordenados y sin solaparse.
fn rangos(xml: &[u8], privacidad: bool) -> Vec<Range<usize>> {
    let mut todos: Vec<Range<usize>> = IA
        .coincidencias(xml)
        .into_iter()
        .filter(|m| RE_VALOR_IA.is_match(m.as_bytes()))
        .map(|m| m.range())
        .collect();
    // La referencia al C2PA se quita junto con la marca de IA.
    todos.extend(PROCEDENCIA.coincidencias(xml).iter().filter(|m| es_referencia_c2pa(m)).map(|m| m.range()));
    if privacidad {
        for p in [&*GPS, &*SERIE, &*AUTOR] {
            todos.extend(p.coincidencias(xml).into_iter().map(|m| m.range()));
        }
    }
    todos.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut resultado: Vec<Range<usize>> = Vec::new();
    for r in todos {
        match resultado.last() {
            Some(ultimo) if r.start < ultimo.end => {} // dentro de otro ya elegido
            _ => resultado.push(r),
        }
    }
    resultado
}

/// Referencia al XMP extendido (JPEG) dentro del XMP principal.
static RE_HAS_EXTENDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\s+[A-Za-z0-9_\-]+:HasExtendedXMP\s*=\s*("[^"]*"|'[^']*')"#).unwrap()
});

pub fn quitar_referencia_extendido(xml: &[u8]) -> Vec<u8> {
    RE_HAS_EXTENDED.replace_all(xml, &b""[..]).into_owned()
}

/// Devuelve el XMP sin la marca de IA (y sin datos privados si se pide).
pub fn limpiar(xml: &[u8], privacidad: bool) -> Vec<u8> {
    let mut salida = Vec::with_capacity(xml.len());
    let mut desde = 0;
    for r in rangos(xml, privacidad) {
        salida.extend_from_slice(&xml[desde..r.start]);
        desde = r.end;
    }
    salida.extend_from_slice(&xml[desde..]);
    salida
}

/// Igual que [`limpiar`], pero sin cambiar el largo: reemplaza con espacios.
/// Se usa en formatos donde mover bytes rompería las referencias (HEIF).
pub fn limpiar_en_sitio(xml: &mut [u8], privacidad: bool) -> bool {
    let rangos = rangos(xml, privacidad);
    for r in &rangos {
        xml[r.clone()].fill(b' ');
    }
    !rangos.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<rdf:Description exif:GPSLatitude="33,26.5S" photoshop:City="Santiago" aux:SerialNumber="123" photoshop:State="" tiff:Model="ILCE-7RM4" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia"><dc:creator><rdf:Seq><rdf:li>Nicolas</rdf:li></rdf:Seq></dc:creator><dc:rights>Todos los derechos</dc:rights></rdf:Description>"#;

    #[test]
    fn detecta_ia_y_privados() {
        assert!(tiene_ia(XML.as_bytes()));
        assert_eq!(valor_ia(XML.as_bytes()).as_deref(), Some("compositeWithTrainedAlgorithmicMedia"));
        assert_eq!(privados(XML.as_bytes()), Privados { gps: true, serie: true, autor: true });
    }

    #[test]
    fn palabras_normales_no_son_pistas() {
        for t in ["Retrato de la profesora", "Asesora de imagen", "Sora y Martín", "Constelación Gemini", "dalle montagne"] {
            assert!(!es_generador("Headline", t), "{t}");
        }
        for t in ["La profesora", "Resource Center"] {
            assert!(!es_generador("Credit", t), "{t}");
        }
        for (campo, t) in [
            ("Software", "Sora"),
            ("Credit", "Made with Google AI"),
            ("CreatorTool", "Gemini 3"),
            ("CreatorTool", "DALL E"),
            ("Headline", "Made in Midjourney v7"),
            ("description", "DALL·E 3 portrait"),
        ] {
            assert!(es_generador(campo, t), "{campo}: {t}");
        }
    }

    #[test]
    fn detecta_pistas_y_quita_la_referencia_c2pa() {
        let xml = br#"<rdf:Description xmp:CreatorTool="Adobe Firefly Image 3" dcterms:provenance="self#jumbf=/c2pa/adobe:urn:uuid:5f5b/c2pa.manifest" photoshop:Credit="Foto de Nicolas"><dc:description><rdf:Alt><rdf:li xml:lang="x-default">Made with Google AI</rdf:li></rdf:Alt></dc:description></rdf:Description>"#;
        let p = pistas(xml);
        let campos: Vec<&str> = p.iter().map(|x| x.campo.as_str()).collect();
        assert_eq!(campos, vec!["dcterms:provenance", "CreatorTool", "description"]);
        assert_eq!(p[1].valor, "Adobe Firefly Image 3");
        assert_eq!(p[2].valor, "Made with Google AI");
        // Al limpiar se va la referencia huérfana, pero no los demás campos.
        let limpio = String::from_utf8(limpiar(xml, false)).unwrap();
        assert!(!limpio.contains("provenance") && limpio.contains("CreatorTool"));
    }

    #[test]
    fn lee_valores_privados() {
        let (gps, serie, autor) = valores_privados(XML.as_bytes());
        assert_eq!(gps.as_deref(), Some("Santiago"));
        assert_eq!(serie.as_deref(), Some("123"));
        assert_eq!(autor.as_deref(), Some("Nicolas"));
    }

    #[test]
    fn sin_privacidad_solo_quita_ia() {
        let limpio = String::from_utf8(limpiar(XML.as_bytes(), false)).unwrap();
        assert!(!limpio.contains("DigitalSourceType"));
        assert!(limpio.contains("GPSLatitude") && limpio.contains("dc:creator"));
    }

    #[test]
    fn con_privacidad_quita_todo_menos_lo_demas() {
        let limpio = String::from_utf8(limpiar(XML.as_bytes(), true)).unwrap();
        assert_eq!(
            limpio,
            r#"<rdf:Description tiff:Model="ILCE-7RM4"><dc:rights>Todos los derechos</dc:rights></rdf:Description>"#
        );
    }

    #[test]
    fn en_sitio_conserva_el_largo() {
        let mut v = XML.as_bytes().to_vec();
        assert!(limpiar_en_sitio(&mut v, true));
        assert_eq!(v.len(), XML.len());
        assert!(!tiene_ia(&v));
        assert_eq!(privados(&v), Privados::default());
    }
}
