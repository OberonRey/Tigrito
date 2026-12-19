//! Textos de la interfaz en español e inglés. El idioma se elige según el de
//! Windows (o del sistema): español si empieza por "es", inglés en otro caso.

use crate::limpieza::{Error, Privados};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Es,
    En,
}

impl Idioma {
    pub fn del_sistema() -> Self {
        match sys_locale::get_locale() {
            Some(l) if l.to_lowercase().starts_with("es") => Idioma::Es,
            Some(_) => Idioma::En,
            None => Idioma::Es,
        }
    }

    pub fn textos(self) -> &'static Textos {
        match self {
            Idioma::Es => &ES,
            Idioma::En => &EN,
        }
    }
}

pub struct Textos {
    pub idioma: Idioma,
    pub subcarpeta: &'static str,
    pub agregar_fotos: &'static str,
    pub agregar_carpeta: &'static str,
    pub filtro_fotos: &'static str,
    pub modo_claro: &'static str,
    pub modo_oscuro: &'static str,
    pub nueva_version: &'static str,
    pub vacio_titulo: &'static str,
    pub vacio_ayuda: &'static str,
    pub vacio_explicacion: &'static str,
    pub soltar: &'static str,
    pub revisando_detalle: &'static str,
    pub limpiando_detalle: &'static str,
    pub con_marca_detalle: &'static str,
    pub privados_detalle: &'static str,
    pub ninguna_titulo: &'static str,
    pub ninguna_detalle: &'static str,
    pub ninguna_leida: &'static str,
    pub abrir_carpeta: &'static str,
    pub reemplazados: &'static str,
    pub vaciar_lista: &'static str,
    pub quitar_de_lista: &'static str,
    pub guardar_en: &'static str,
    pub opcion_subcarpeta_ayuda: &'static str,
    pub opcion_reemplazar: &'static str,
    pub opcion_reemplazar_ayuda: &'static str,
    pub quitar: &'static str,
    pub nivel_ia: &'static str,
    pub nivel_ia_ayuda: &'static str,
    pub nivel_privados: &'static str,
    pub nivel_privados_ayuda: &'static str,
    pub nivel_todo: &'static str,
    pub nivel_todo_ayuda: &'static str,
    pub valor_nivel_ia: &'static str,
    pub valor_nivel_privados: &'static str,
    pub valor_nivel_todo: &'static str,
    pub profunda_detalle: &'static str,
    pub otros_metadatos: &'static str,
    pub nivel_ia_detalle: &'static str,
    pub nivel_privados_detalle: &'static str,
    pub nivel_todo_detalle: &'static str,
    pub opcion_reemplazar_detalle: &'static str,
    pub configuracion: &'static str,
    pub etiqueta_idioma: &'static str,
    pub idioma_sistema: &'static str,
    pub idioma_sistema_ayuda: &'static str,
    pub buscar_version: &'static str,
    pub pistas_titulo: &'static str,
    pub pistas_nota: &'static str,
    pub marca_agua_nota: &'static str,
    pub estado_pistas: &'static str,
    pub campo_pistas: &'static str,
    pub buscar_version_ayuda: &'static str,
    pub trabajando: &'static str,
    pub nada_que_quitar: &'static str,
    pub estado_revisando: &'static str,
    pub estado_sin_marca: &'static str,
    pub estado_quitando: &'static str,
    pub estado_limpia: &'static str,
    pub estado_error: &'static str,
    pub marca_xmp: &'static str,
    // Panel de detalles
    pub cerrar: &'static str,
    pub cargando_vista: &'static str,
    pub sin_vista: &'static str,
    pub seccion_ia: &'static str,
    pub sin_marca_ia: &'static str,
    pub herramienta: &'static str,
    pub firmado_por: &'static str,
    pub tipo: &'static str,
    pub marca_iptc: &'static str,
    pub ubicacion_gps: &'static str,
    pub numero_serie: &'static str,
    pub autor: &'static str,
    pub si: &'static str,
    pub camara: &'static str,
    pub objetivo: &'static str,
    pub fecha: &'static str,
    pub mostrar_en_carpeta: &'static str,
    pub privados_nota: &'static str,
    pub historial: &'static str,
    pub seccion_metadatos: &'static str,
    pub seccion_cambios: &'static str,
    pub se_quitara: &'static str,
    pub quitado: &'static str,
    pub se_conserva: &'static str,
    pub conservado: &'static str,
    pub content_credentials: &'static str,
    pub marca_xmp_etiqueta: &'static str,
}

pub const ES: Textos = Textos {
    idioma: Idioma::Es,
    subcarpeta: "sin-ia",
    agregar_fotos: "Agregar fotos",
    agregar_carpeta: "Agregar carpeta",
    filtro_fotos: "Fotos",
    modo_claro: "Modo claro",
    modo_oscuro: "Modo oscuro",
    nueva_version: "Nueva versión",
    vacio_titulo: "Suelta tus fotos aquí",
    vacio_ayuda: "O usa «Agregar fotos» o «Agregar carpeta». JPG, PNG, WebP y HEIC.",
    vacio_explicacion: "Tigrito quita las Content Credentials (C2PA) y la marca de IA\n\
                        que Instagram usa para la etiqueta «Información de IA».\n\
                        La imagen no se recomprime.",
    soltar: "Suelta para revisar",
    revisando_detalle: "Buscando Content Credentials y marcas de IA en los metadatos.",
    limpiando_detalle: "La imagen se copia byte a byte, sin recomprimir.",
    con_marca_detalle: "Instagram les pondría la etiqueta «Información de IA». Tigrito quita la marca sin tocar la imagen.",
    privados_detalle: "Tigrito quitará la ubicación GPS, los números de serie y el autor.",
    ninguna_titulo: "Ninguna foto tiene marca de IA",
    ninguna_detalle: "Puedes subirlas tal cual.",
    ninguna_leida: "No se pudo leer ninguna foto",
    abrir_carpeta: "Abrir carpeta",
    reemplazados: "Se reemplazaron los originales.",
    vaciar_lista: "Vaciar lista",
    quitar_de_lista: "Quitar de la lista",
    guardar_en: "Guardar en",
    opcion_subcarpeta_ayuda: "Los originales no se tocan",
    opcion_reemplazar: "Reemplazar originales",
    opcion_reemplazar_ayuda: "Se sobrescriben las fotos",
    quitar: "Quitar",
    nivel_ia: "Solo la marca de IA",
    nivel_ia_ayuda: "Conserva todos los demás metadatos",
    nivel_privados: "Marca de IA y datos privados",
    nivel_privados_ayuda: "También la ubicación GPS, los números de serie y el autor",
    nivel_todo: "Limpieza profunda",
    nivel_todo_ayuda: "Todos los metadatos. Se conservan el perfil de color y la orientación;\nlas fotos HDR quedan como fotos normales.",
    valor_nivel_ia: "solo la marca de IA",
    valor_nivel_privados: "marca de IA y datos privados",
    valor_nivel_todo: "todos los metadatos",
    profunda_detalle: "La limpieza profunda quitará todos los metadatos; se conservan el perfil de color y la orientación.",
    otros_metadatos: "Bloques",
    nivel_ia_detalle: "Quita solo lo que hace que Instagram ponga «Información de IA»: las Content Credentials (C2PA) y la marca DigitalSourceType del XMP. Todo lo demás (cámara, objetivo, fecha, ubicación, copyright) queda igual.",
    nivel_privados_detalle: "Además de la marca de IA, borra la ubicación GPS (también ciudad y país), los números de serie de la cámara y del objetivo, y el nombre del autor. Se conservan la cámara, el objetivo, la fecha y el copyright.",
    nivel_todo_detalle: "Borra todos los metadatos: EXIF, XMP, IPTC, comentarios, C2PA y las imágenes extra que algunos JPEG llevan al final. Solo se conservan el perfil de color (ICC) y la orientación, que son parte de cómo se ve la foto. Las fotos HDR quedan como fotos normales.",
    opcion_reemplazar_detalle: "Las fotos limpias reemplazan a las originales. No se puede deshacer.",
    configuracion: "Configuración",
    etiqueta_idioma: "Idioma",
    idioma_sistema: "Automático",
    idioma_sistema_ayuda: "Según el idioma del sistema",
    buscar_version: "Avisar de versiones nuevas",
    pistas_titulo: "Otras pistas de IA en los metadatos",
    pistas_nota: "No hacen que Instagram ponga la etiqueta, pero delatan la herramienta. La limpieza profunda las quita.",
    marca_agua_nota: "Si la imagen se generó entera con IA, puede llevar además una marca de agua invisible en los píxeles (como SynthID de Google). No está en los metadatos y ninguna herramienta como Tigrito puede quitarla.",
    estado_pistas: "pistas de IA",
    campo_pistas: "Otras pistas",
    buscar_version_ayuda: "Al abrir, consulta GitHub para ver si hay una versión nueva. No envía ningún dato de tus fotos.",
    trabajando: "Trabajando…",
    nada_que_quitar: "Nada que quitar",
    estado_revisando: "revisando…",
    estado_sin_marca: "sin marca",
    estado_quitando: "quitando…",
    estado_limpia: "limpia",
    estado_error: "no se pudo leer",
    marca_xmp: "marca IA en XMP",
    cerrar: "Cerrar",
    cargando_vista: "Cargando vista previa…",
    sin_vista: "Sin vista previa para este formato",
    seccion_ia: "Marca de IA",
    sin_marca_ia: "Sin marca de IA",
    herramienta: "Herramienta",
    firmado_por: "Firmado por",
    tipo: "Tipo",
    marca_iptc: "Marca IPTC en el XMP",
    ubicacion_gps: "Ubicación GPS",
    numero_serie: "Número de serie",
    autor: "Autor",
    si: "sí",
    camara: "Cámara",
    objetivo: "Objetivo",
    fecha: "Fecha",
    mostrar_en_carpeta: "Mostrar en la carpeta",
    privados_nota: "Elige «Marca de IA y datos privados» abajo para borrarlos.",
    historial: "Historial de ediciones",
    seccion_metadatos: "Qué se quita",
    seccion_cambios: "Antes → después",
    se_quitara: "se quitará",
    quitado: "✓ quitado",
    se_conserva: "se conserva",
    conservado: "conservado",
    content_credentials: "Content Credentials",
    marca_xmp_etiqueta: "Marca IA (XMP)",
};

pub const EN: Textos = Textos {
    idioma: Idioma::En,
    subcarpeta: "no-ai",
    agregar_fotos: "Add photos",
    agregar_carpeta: "Add folder",
    filtro_fotos: "Photos",
    modo_claro: "Light mode",
    modo_oscuro: "Dark mode",
    nueva_version: "New version",
    vacio_titulo: "Drop your photos here",
    vacio_ayuda: "Or use “Add photos” or “Add folder”. JPG, PNG, WebP and HEIC.",
    vacio_explicacion: "Tigrito removes Content Credentials (C2PA) and the AI mark\n\
                        that Instagram uses for its “AI info” label.\n\
                        The image is not recompressed.",
    soltar: "Drop to check",
    revisando_detalle: "Looking for Content Credentials and AI marks in the metadata.",
    limpiando_detalle: "The image is copied byte for byte, with no recompression.",
    con_marca_detalle: "Instagram would label them “AI info”. Tigrito removes the mark without touching the image.",
    privados_detalle: "Tigrito will remove GPS location, serial numbers and author.",
    ninguna_titulo: "No photo has an AI mark",
    ninguna_detalle: "You can upload them as they are.",
    ninguna_leida: "No photo could be read",
    abrir_carpeta: "Open folder",
    reemplazados: "The originals were replaced.",
    vaciar_lista: "Clear list",
    quitar_de_lista: "Remove from list",
    guardar_en: "Save to",
    opcion_subcarpeta_ayuda: "Originals are left untouched",
    opcion_reemplazar: "Replace originals",
    opcion_reemplazar_ayuda: "Photos are overwritten",
    quitar: "Remove",
    nivel_ia: "Only the AI mark",
    nivel_ia_ayuda: "Keeps all other metadata",
    nivel_privados: "AI mark and private data",
    nivel_privados_ayuda: "Also GPS location, serial numbers and author",
    nivel_todo: "Deep clean",
    nivel_todo_ayuda: "All metadata. Color profile and orientation are kept;\nHDR photos become standard photos.",
    valor_nivel_ia: "only the AI mark",
    valor_nivel_privados: "AI mark and private data",
    valor_nivel_todo: "all metadata",
    profunda_detalle: "Deep clean will remove all metadata; color profile and orientation are kept.",
    otros_metadatos: "Blocks",
    nivel_ia_detalle: "Removes only what makes Instagram show “AI info”: Content Credentials (C2PA) and the DigitalSourceType mark in the XMP. Everything else (camera, lens, date, location, copyright) stays the same.",
    nivel_privados_detalle: "Besides the AI mark, removes the GPS location (including city and country), the camera and lens serial numbers, and the author's name. Camera, lens, date and copyright are kept.",
    nivel_todo_detalle: "Removes all metadata: EXIF, XMP, IPTC, comments, C2PA and the extra images some JPEGs carry at the end. Only the color profile (ICC) and orientation are kept, since they are part of how the photo looks. HDR photos become standard photos.",
    opcion_reemplazar_detalle: "Cleaned photos replace the originals. This can't be undone.",
    configuracion: "Settings",
    etiqueta_idioma: "Language",
    idioma_sistema: "Automatic",
    idioma_sistema_ayuda: "Follows the system language",
    buscar_version: "Notify about new versions",
    pistas_titulo: "Other AI clues in the metadata",
    pistas_nota: "They don't make Instagram show the label, but they reveal the tool. Deep clean removes them.",
    marca_agua_nota: "If the image was generated entirely with AI, it may also carry an invisible watermark in the pixels (such as Google's SynthID). It isn't in the metadata, and no tool like Tigrito can remove it.",
    estado_pistas: "AI clues",
    campo_pistas: "Other clues",
    buscar_version_ayuda: "At startup, checks GitHub for a new version. No data about your photos is sent.",
    trabajando: "Working…",
    nada_que_quitar: "Nothing to remove",
    estado_revisando: "checking…",
    estado_sin_marca: "no mark",
    estado_quitando: "removing…",
    estado_limpia: "clean",
    estado_error: "couldn't read",
    marca_xmp: "AI mark in XMP",
    cerrar: "Close",
    cargando_vista: "Loading preview…",
    sin_vista: "No preview for this format",
    seccion_ia: "AI mark",
    sin_marca_ia: "No AI mark",
    herramienta: "Tool",
    firmado_por: "Signed by",
    tipo: "Type",
    marca_iptc: "IPTC mark in XMP",
    ubicacion_gps: "GPS location",
    numero_serie: "Serial number",
    autor: "Author",
    si: "yes",
    camara: "Camera",
    objetivo: "Lens",
    fecha: "Date",
    mostrar_en_carpeta: "Show in folder",
    privados_nota: "Choose “AI mark and private data” below to remove them.",
    historial: "Edit history",
    seccion_metadatos: "What gets removed",
    seccion_cambios: "Before → after",
    se_quitara: "will be removed",
    quitado: "✓ removed",
    se_conserva: "kept",
    conservado: "kept",
    content_credentials: "Content Credentials",
    marca_xmp_etiqueta: "AI mark (XMP)",
};

impl Textos {
    fn es(&self) -> bool {
        self.idioma == Idioma::Es
    }

    pub fn fotos(&self, n: usize) -> String {
        match (self.es(), n) {
            (true, 1) => "1 foto".into(),
            (true, n) => format!("{n} fotos"),
            (false, 1) => "1 photo".into(),
            (false, n) => format!("{n} photos"),
        }
    }

    pub fn revisando(&self, n: usize) -> String {
        if self.es() { format!("Revisando {}…", self.fotos(n)) } else { format!("Checking {}…", self.fotos(n)) }
    }

    pub fn quitando(&self, n: usize) -> String {
        if self.es() { format!("Limpiando {}…", self.fotos(n)) } else { format!("Cleaning {}…", self.fotos(n)) }
    }

    pub fn mas(&self, n: usize) -> String {
        if self.es() { format!("y {n} más") } else { format!("and {n} more") }
    }

    pub fn ediciones_corto(&self, n: usize) -> String {
        match (self.es(), n == 1) {
            (true, true) => "1 edición firmada".into(),
            (true, false) => format!("{n} ediciones firmadas"),
            (false, true) => "1 signed edit".into(),
            (false, false) => format!("{n} signed edits"),
        }
    }

    /// Nombre legible de una acción C2PA.
    pub fn accion(&self, accion: &str) -> String {
        let (es, en) = match accion {
            "c2pa.created" => ("Creada", "Created"),
            "c2pa.edited" => ("Editada", "Edited"),
            "c2pa.placed" => ("Elemento añadido", "Element placed"),
            "c2pa.cropped" => ("Recorte", "Cropped"),
            "c2pa.resized" => ("Cambio de tamaño", "Resized"),
            "c2pa.filtered" => ("Filtro", "Filtered"),
            "c2pa.color_adjustments" => ("Ajustes de color", "Color adjustments"),
            "c2pa.converted" => ("Conversión", "Converted"),
            "c2pa.published" => ("Publicada", "Published"),
            otra => return otra.trim_start_matches("c2pa.").to_string(),
        };
        if self.es() { es.into() } else { en.into() }
    }

    pub fn progreso(&self, hechas: usize, total: usize) -> String {
        if self.es() { format!("Limpiando {hechas} de {total}…") } else { format!("Cleaning {hechas} of {total}…") }
    }

    pub fn con_marca(&self, k: usize, total: usize) -> String {
        match (self.es(), k == 1) {
            (true, true) => format!("1 de {} tiene marca de IA", self.fotos(total)),
            (true, false) => format!("{k} de {} tienen marca de IA", self.fotos(total)),
            (false, true) => format!("1 of {} has an AI mark", self.fotos(total)),
            (false, false) => format!("{k} of {} have an AI mark", self.fotos(total)),
        }
    }

    pub fn con_metadatos(&self, k: usize, total: usize) -> String {
        match (self.es(), k == 1) {
            (true, true) => format!("1 de {} tiene metadatos", self.fotos(total)),
            (true, false) => format!("{k} de {} tienen metadatos", self.fotos(total)),
            (false, true) => format!("1 of {} has metadata", self.fotos(total)),
            (false, false) => format!("{k} of {} have metadata", self.fotos(total)),
        }
    }

    pub fn con_privados(&self, k: usize, total: usize) -> String {
        match (self.es(), k == 1) {
            (true, true) => format!("1 de {} tiene datos privados", self.fotos(total)),
            (true, false) => format!("{k} de {} tienen datos privados", self.fotos(total)),
            (false, true) => format!("1 of {} has private data", self.fotos(total)),
            (false, false) => format!("{k} of {} have private data", self.fotos(total)),
        }
    }

    pub fn mas_privados(&self, k: usize) -> String {
        if self.es() {
            format!("  ·  Además, {} con datos privados.", self.fotos(k))
        } else {
            format!("  ·  Also, {} with private data.", self.fotos(k))
        }
    }

    pub fn mas_metadatos(&self, k: usize) -> String {
        if self.es() {
            format!("  ·  Además, {} con otros metadatos.", self.fotos(k))
        } else {
            format!("  ·  Also, {} with other metadata.", self.fotos(k))
        }
    }

    pub fn listo(&self, n: usize) -> String {
        match (self.es(), n == 1) {
            (true, true) => "Listo: 1 foto limpia".into(),
            (true, false) => format!("Listo: {n} fotos limpias"),
            (false, _) => format!("Done: {} cleaned", self.fotos(n)),
        }
    }

    pub fn guardadas_en(&self, carpeta: &str) -> String {
        if self.es() {
            format!("Guardadas en la subcarpeta «{carpeta}».")
        } else {
            format!("Saved in the “{carpeta}” subfolder.")
        }
    }

    pub fn no_se_pudieron(&self, n: usize) -> String {
        if self.es() {
            format!("  ·  {} no se pudieron leer.", self.fotos(n))
        } else {
            format!("  ·  {} couldn't be read.", self.fotos(n))
        }
    }

    pub fn boton(&self, n: usize, privacidad: bool) -> String {
        match (self.es(), privacidad) {
            (true, false) => format!("Quitar marca de {}", self.fotos(n)),
            (true, true) => format!("Limpiar {}", self.fotos(n)),
            (false, false) => format!("Remove mark from {}", self.fotos(n)),
            (false, true) => format!("Clean {}", self.fotos(n)),
        }
    }

    pub fn opcion_subcarpeta(&self) -> String {
        if self.es() { format!("Subcarpeta «{}»", self.subcarpeta) } else { format!("“{}” subfolder", self.subcarpeta) }
    }

    pub fn valor_subcarpeta(&self) -> String {
        if self.es() { format!("subcarpeta «{}»", self.subcarpeta) } else { format!("“{}” subfolder", self.subcarpeta) }
    }

    pub fn opcion_subcarpeta_detalle(&self) -> String {
        if self.es() {
            format!("Las fotos limpias se guardan en una subcarpeta «{}» junto a las originales, que no se modifican.", self.subcarpeta)
        } else {
            format!("Cleaned photos are saved in a “{}” subfolder next to the originals, which are left untouched.", self.subcarpeta)
        }
    }

    pub fn version(&self, v: &str) -> String {
        if self.es() { format!("Tigrito · versión {v}") } else { format!("Tigrito · version {v}") }
    }

    pub fn valor_reemplazar(&self) -> &'static str {
        if self.es() { "reemplazar originales" } else { "replace originals" }
    }

    pub fn bloques_c2pa(&self, n: usize) -> String {
        match (self.es(), n == 1) {
            (true, true) => "C2PA · 1 bloque".into(),
            (true, false) => format!("C2PA · {n} bloques"),
            (false, true) => "C2PA · 1 block".into(),
            (false, false) => format!("C2PA · {n} blocks"),
        }
    }

    pub fn ediciones(&self, n: usize) -> String {
        match (self.es(), n == 1) {
            (true, true) => "Content Credentials · 1 edición firmada".into(),
            (true, false) => format!("Content Credentials · {n} ediciones firmadas"),
            (false, true) => "Content Credentials · 1 signed edit".into(),
            (false, false) => format!("Content Credentials · {n} signed edits"),
        }
    }

    /// Lista corta de datos privados: "GPS · serie · autor".
    pub fn lista_privados(&self, p: Privados) -> String {
        let mut v = Vec::new();
        if p.gps {
            v.push("GPS");
        }
        if p.serie {
            v.push(if self.es() { "n.º de serie" } else { "serial no." });
        }
        if p.autor {
            v.push(if self.es() { "autor" } else { "author" });
        }
        v.join(" · ")
    }

    pub fn tipo_ia(&self, valor: &str) -> String {
        let (es, en) = match valor {
            "compositeWithTrainedAlgorithmicMedia" => ("Composición con IA generativa", "Composite with generative AI"),
            "trainedAlgorithmicMedia" => ("Creada con IA generativa", "Created with generative AI"),
            "algorithmicMedia" => ("Creada por un algoritmo", "Algorithmic media"),
            "compositeSynthetic" => ("Composición con elementos sintéticos", "Synthetic composite"),
            otro => return otro.to_string(),
        };
        if self.es() { es.into() } else { en.into() }
    }

    pub fn error(&self, e: &Error) -> String {
        let es = self.es();
        match e {
            Error::NoSoportado if es => "Formato no soportado. Tigrito lee JPG, PNG, WebP y HEIC.".into(),
            Error::NoSoportado => "Unsupported format. Tigrito reads JPG, PNG, WebP and HEIC.".into(),
            Error::Danado(que) if es => format!("El archivo está dañado ({que})."),
            Error::Danado(_) => "The file is damaged.".into(),
            Error::Io(err) if es => format!("No se pudo leer o guardar el archivo: {err}"),
            Error::Io(err) => format!("Couldn't read or save the file: {err}"),
            Error::Verificacion if es => "La verificación falló; no se guardó nada.".into(),
            Error::Verificacion => "Verification failed; nothing was saved.".into(),
        }
    }

    pub fn tamano_archivo(&self, bytes: u64) -> String {
        if bytes >= 1_048_576 {
            format!("{:.1} MB", bytes as f64 / 1_048_576.0)
        } else {
            format!("{} KB", bytes / 1024)
        }
    }
}
