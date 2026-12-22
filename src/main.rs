// Sin ventana de consola en Windows (solo en compilación release).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizacion;
// El núcleo (análisis y limpieza) está en la biblioteca `tigrito-nucleo`,
// que también usa la versión web.
use tigrito_nucleo as limpieza;
mod textos;
mod vista;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke,
    Theme, UiBuilder, Visuals, vec2,
};
use limpieza::{Analisis, Destino, EXTENSIONES, EXTENSIONES_VIDEO, Opciones};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use textos::{Idioma, Textos};

// ---------------------------------------------------------------------------
// Paletas: casi todo es neutro; el naranja solo marca lo que importa.
// ---------------------------------------------------------------------------

struct Paleta {
    fondo: Color32,
    /// Fondo del panel de detalles.
    panel: Color32,
    superficie: Color32,
    linea: Color32,
    texto: Color32,
    suave: Color32,
    tenue: Color32,
    acento: Color32,
    ok: Color32,
    error: Color32,
}

const OSCURA: Paleta = Paleta {
    fondo: Color32::from_rgb(17, 17, 19),
    panel: Color32::from_rgb(23, 23, 26),
    superficie: Color32::from_rgb(29, 29, 33),
    linea: Color32::from_rgb(52, 52, 58),
    texto: Color32::from_rgb(237, 237, 240),
    suave: Color32::from_rgb(172, 172, 180),
    tenue: Color32::from_rgb(132, 132, 140),
    acento: Color32::from_rgb(249, 115, 22),
    ok: Color32::from_rgb(74, 222, 128),
    error: Color32::from_rgb(248, 113, 113),
};

const CLARA: Paleta = Paleta {
    fondo: Color32::from_rgb(250, 250, 249),
    panel: Color32::from_rgb(244, 243, 241),
    superficie: Color32::from_rgb(240, 239, 237),
    linea: Color32::from_rgb(222, 220, 217),
    texto: Color32::from_rgb(28, 25, 23),
    suave: Color32::from_rgb(92, 86, 82),
    tenue: Color32::from_rgb(128, 122, 117),
    acento: Color32::from_rgb(234, 98, 10),
    ok: Color32::from_rgb(22, 150, 70),
    error: Color32::from_rgb(210, 40, 40),
};

/// La paleta del tema que se está mostrando.
fn paleta(ui: &egui::Ui) -> &'static Paleta {
    if ui.visuals().dark_mode { &OSCURA } else { &CLARA }
}

fn visuales(p: &Paleta, oscuro: bool) -> Visuals {
    let mut v = if oscuro { Visuals::dark() } else { Visuals::light() };
    v.window_fill = p.fondo;
    v.panel_fill = p.fondo;
    v.faint_bg_color = p.superficie;
    v.extreme_bg_color = p.superficie;
    v.window_stroke = Stroke::new(1.0, p.linea);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    v.hyperlink_color = p.acento;
    v.selection.bg_fill = p.acento.gamma_multiply(0.3);
    v.selection.stroke = Stroke::new(1.0, p.acento);

    let radio = CornerRadius::same(8);
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.linea);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.suave);
    w.noninteractive.corner_radius = radio;

    for estado in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        estado.bg_stroke = Stroke::NONE;
        estado.corner_radius = radio;
        estado.expansion = 0.0;
    }
    w.inactive.bg_fill = p.superficie;
    w.inactive.weak_bg_fill = p.superficie;
    w.inactive.fg_stroke = Stroke::new(1.0, p.texto);
    w.hovered.bg_fill = p.linea;
    w.hovered.weak_bg_fill = p.superficie;
    w.hovered.fg_stroke = Stroke::new(1.0, p.texto);
    w.active.bg_fill = p.linea;
    w.active.weak_bg_fill = p.linea;
    // egui usa este color también para el texto "strong".
    w.active.fg_stroke = Stroke::new(1.0, p.texto);
    w.open.weak_bg_fill = p.superficie;
    v
}

/// Manrope (fuente variable, licencia OFL) para todo el texto.
fn aplicar_fuentes(ctx: &egui::Context) {
    let mut fuentes = egui::FontDefinitions::default();
    let datos = egui::FontData::from_static(include_bytes!("../assets/fuentes/Manrope-Variable.ttf")).tweak(
        egui::FontTweak { coords: egui::epaint::text::VariationCoords::new([("wght", 500.0)]), ..Default::default() },
    );
    fuentes.font_data.insert("Manrope".into(), std::sync::Arc::new(datos));
    fuentes.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "Manrope".into());
    ctx.set_fonts(fuentes);
}

/// Grosor de la fuente variable (400 normal, 600 seminegrita, 700 negrita).
fn peso(texto: RichText, grosor: f32) -> RichText {
    texto.variation("wght", grosor)
}

fn aplicar_temas(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Dark, visuales(&OSCURA, true));
    ctx.set_visuals_of(Theme::Light, visuales(&CLARA, false));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.menu_margin = Margin::same(6);
        // En una app de escritorio, hacer clic en un texto no debe seleccionarlo.
        style.interaction.selectable_labels = false;
    });
}

/// Modo sin ventana, para usar Tigrito desde otros programas (por ejemplo el
/// plugin de Lightroom Classic):
///
/// `tigrito --limpiar [--nivel 0|1|2] [--reemplazar] archivo…`
///
/// Nivel 0 = solo la marca de IA (por defecto), 1 = también datos privados,
/// 2 = limpieza profunda. Sin `--reemplazar` guarda una copia en la subcarpeta
/// de siempre. Devuelve 0 si todo salió bien y 1 si algún archivo falló.
fn modo_sin_ventana(args: &[std::ffi::OsString]) -> Option<i32> {
    if args.first().and_then(|a| a.to_str()) != Some("--limpiar") {
        return None;
    }
    let t = Idioma::del_sistema().textos();
    let mut nivel = 0u8;
    let mut destino = Destino::Subcarpeta;
    let mut archivos = Vec::new();
    let mut resto = args[1..].iter();
    while let Some(a) = resto.next() {
        match a.to_str() {
            Some("--nivel") => nivel = resto.next().and_then(|n| n.to_str()?.parse().ok()).unwrap_or(0),
            Some("--reemplazar") => destino = Destino::Sobrescribir,
            _ => archivos.push(PathBuf::from(a)),
        }
    }
    let opciones = Opciones { privacidad: nivel >= 1, profunda: nivel >= 2 };
    let mut codigo = 0;
    for ruta in archivos {
        match limpieza::limpiar_archivo(&ruta, destino, t.subcarpeta, opciones) {
            Ok((antes, salida)) => {
                let que = if antes.necesita_limpieza(opciones) { "limpia" } else { "sin cambios" };
                println!("OK {} ({que}) -> {}", ruta.display(), salida.display());
            }
            Err(e) => {
                println!("ERROR {}: {e}", ruta.display());
                codigo = 1;
            }
        }
    }
    Some(codigo)
}

fn main() -> eframe::Result {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Some(codigo) = modo_sin_ventana(&args) {
        std::process::exit(codigo);
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("Tigrito")
        .with_inner_size([900.0, 620.0])
        .with_min_inner_size([600.0, 460.0])
        .with_drag_and_drop(true);
    // Barra de título propia: en Windows y Linux se quita el marco del sistema;
    // en macOS se mantienen los botones de colores sobre el contenido.
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    #[cfg(not(target_os = "macos"))]
    let viewport = viewport.with_decorations(false);
    let mut viewport = viewport;
    if let Ok(icono) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono-256.png")) {
        viewport = viewport.with_icon(icono);
    }
    let opciones = eframe::NativeOptions { viewport, ..Default::default() };

    // Fotos o carpetas recibidas al abrir: "Abrir con", arrastrar sobre el
    // ejecutable o desde la línea de comandos.
    let iniciales: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
    eframe::run_native(
        "Tigrito",
        opciones,
        Box::new(|cc| {
            // El tema elegido se recuerda entre sesiones; la primera vez se
            // sigue el del sistema.
            aplicar_temas(&cc.egui_ctx);
            aplicar_fuentes(&cc.egui_ctx);
            let mut app = App::new(Idioma::del_sistema().textos(), &cc.egui_ctx);
            if let Some(s) = cc.storage {
                app.destino = match s.get_string("destino").as_deref() {
                    Some("reemplazar") => Destino::Sobrescribir,
                    _ => Destino::Subcarpeta,
                };
                app.pref_idioma = match s.get_string("idioma") {
                    Some(c) if c != "sistema" => PrefIdioma::Fijo(Idioma::de_codigo(&c)),
                    _ => PrefIdioma::Sistema,
                };
                app.auto_limpiar = s.get_string("auto_limpiar").as_deref() == Some("1");
                app.t = app.pref_idioma.textos();
                app.buscar_version = s.get_string("buscar_version").as_deref() != Some("0");
                app.nivel = match (s.get_string("nivel").as_deref(), s.get_string("privacidad").as_deref()) {
                    (Some("todo"), _) => Nivel::Todo,
                    (Some("privados"), _) | (None, Some("1")) => Nivel::Privados,
                    _ => Nivel::Ia,
                };
            }
            if app.buscar_version {
                app.buscar_version_nueva(&cc.egui_ctx);
            }
            app.agregar(iniciales, &cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

// ---------------------------------------------------------------------------
// Estado de la app
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Estado {
    Analizando,
    Analizada(Box<Analisis>),
    Limpiando,
    Limpiada {
        antes: Box<Analisis>,
        /// Análisis del archivo ya limpio (para comparar antes y después).
        despues: Option<Box<Analisis>>,
        opciones: Opciones,
        ruta: PathBuf,
    },
    Error(String),
}

struct Foto {
    id: u64,
    ruta: PathBuf,
    nombre: String,
    bytes: u64,
    estado: Estado,
}

/// Idioma elegido en la configuración.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrefIdioma {
    Sistema,
    Fijo(Idioma),
}

impl PrefIdioma {
    fn textos(self) -> &'static Textos {
        match self {
            PrefIdioma::Sistema => Idioma::del_sistema().textos(),
            PrefIdioma::Fijo(i) => i.textos(),
        }
    }
}

/// Cuánto quitar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nivel {
    /// Solo la marca de IA.
    Ia,
    /// La marca de IA y los datos privados (GPS, serie, autor).
    Privados,
    /// Todos los metadatos (limpieza profunda).
    Todo,
}

impl Nivel {
    fn opciones(self) -> Opciones {
        Opciones { privacidad: self != Nivel::Ia, profunda: self == Nivel::Todo }
    }
}

enum Trabajo {
    Analizar,
    Limpiar(Destino, Opciones),
}

/// Para qué es una miniatura: la fila de la lista o el panel de detalles.
#[derive(Clone, Copy)]
enum Uso {
    Fila,
    Detalle,
}

enum Vista {
    Cargando,
    Lista { textura: egui::TextureHandle, ancho: u32, alto: u32 },
    Sin,
}

struct App {
    t: &'static Textos,
    fotos: Vec<Foto>,
    siguiente_id: u64,
    destino: Destino,
    nivel: Nivel,
    pref_idioma: PrefIdioma,
    tx: Sender<(u64, Estado)>,
    rx: Receiver<(u64, Estado)>,
    /// Última carpeta donde se guardaron fotos (modo subcarpeta).
    ultima_carpeta: Option<PathBuf>,
    /// Cuántas fotos tiene la limpieza en curso (para la barra de progreso).
    lote: usize,
    /// Foto abierta en el panel de detalles.
    seleccion: Option<u64>,
    vistas: HashMap<u64, Vista>,
    /// Miniaturas pequeñas de la lista.
    miniaturas: HashMap<u64, Vista>,
    tx_vista: Sender<(u64, Uso, Option<vista::Miniatura>)>,
    rx_vista: Receiver<(u64, Uso, Option<vista::Miniatura>)>,
    /// Mostrar el historial C2PA completo en el panel de detalles.
    historial_completo: bool,
    /// El puntero está en un borde de la ventana (para redimensionar).
    en_borde: bool,
    icono: egui::TextureHandle,
    nueva: Option<actualizacion::Nueva>,
    /// Consultar GitHub al abrir para avisar de versiones nuevas (se puede desactivar).
    buscar_version: bool,
    /// Modo un clic: limpiar en cuanto terminan de revisarse las fotos agregadas.
    auto_limpiar: bool,
    /// Llegaron análisis nuevos desde la última limpieza automática.
    auto_pendiente: bool,
    tx_nueva: Sender<Option<actualizacion::Nueva>>,
    rx_nueva: Receiver<Option<actualizacion::Nueva>>,
}

fn es_soportada(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONES.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn es_video(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONES_VIDEO.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Abre una carpeta o una dirección web con el programa del sistema.
fn abrir(objetivo: &std::ffi::OsStr) {
    #[cfg(windows)]
    let programa = "explorer";
    #[cfg(target_os = "macos")]
    let programa = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let programa = "xdg-open";
    let _ = std::process::Command::new(programa).arg(objetivo).spawn();
}

/// Abre la carpeta de un archivo con el archivo seleccionado.
fn mostrar_en_carpeta(ruta: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", ruta.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(ruta).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(carpeta) = ruta.parent() {
        abrir(carpeta.as_os_str());
    }
}

impl App {
    fn new(t: &'static Textos, ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let (tx_vista, rx_vista) = mpsc::channel();
        let (tx_nueva, rx_nueva) = mpsc::channel();
        Self {
            t,
            fotos: Vec::new(),
            siguiente_id: 0,
            destino: Destino::Subcarpeta,
            nivel: Nivel::Ia,
            pref_idioma: PrefIdioma::Sistema,
            tx,
            rx,
            ultima_carpeta: None,
            lote: 0,
            seleccion: None,
            vistas: HashMap::new(),
            miniaturas: HashMap::new(),
            historial_completo: false,
            en_borde: false,
            icono: cargar_icono(ctx),
            tx_vista,
            rx_vista,
            nueva: None,
            buscar_version: true,
            auto_limpiar: false,
            auto_pendiente: false,
            tx_nueva,
            rx_nueva,
        }
    }

    /// Consulta en segundo plano si hay una versión nueva en GitHub.
    fn buscar_version_nueva(&self, ctx: &egui::Context) {
        // En la Microsoft Store las actualizaciones las entrega la tienda.
        if cfg!(feature = "tienda") {
            return;
        }
        let (tx, c) = (self.tx_nueva.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = tx.send(actualizacion::buscar());
            c.request_repaint();
        });
    }

    fn opciones(&self) -> Opciones {
        self.nivel.opciones()
    }

    /// ¿Esta foto tiene algo que quitar con las opciones actuales?
    fn pendiente(&self, e: &Estado) -> bool {
        match e {
            Estado::Analizada(a) => a.necesita_limpieza(self.opciones()),
            // Ya limpia, pero con un nivel menor que el elegido ahora.
            Estado::Limpiada { despues: Some(d), .. } => d.necesita_limpieza(self.opciones()),
            _ => false,
        }
    }

    /// Agrega archivos o carpetas (las carpetas se leen sin entrar en subcarpetas).
    fn agregar(&mut self, rutas: Vec<PathBuf>, ctx: &egui::Context) {
        let mut nuevas = Vec::new();
        for ruta in rutas {
            if ruta.is_dir() {
                if let Ok(entradas) = std::fs::read_dir(&ruta) {
                    let mut archivos: Vec<PathBuf> = entradas
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| p.is_file() && es_soportada(p))
                        .collect();
                    archivos.sort();
                    nuevas.extend(archivos);
                }
            } else if ruta.is_file() {
                nuevas.push(ruta);
            }
        }

        let mut trabajo = Vec::new();
        for ruta in nuevas {
            if self.fotos.iter().any(|f| f.ruta == ruta) {
                continue;
            }
            let id = self.siguiente_id;
            self.siguiente_id += 1;
            let estado = if es_soportada(&ruta) {
                trabajo.push((id, ruta.clone()));
                Estado::Analizando
            } else {
                Estado::Error(self.t.error(&limpieza::Error::NoSoportado))
            };
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = std::fs::metadata(&ruta).map(|m| m.len()).unwrap_or(0);
            self.fotos.push(Foto { id, ruta, nombre, bytes, estado });
        }
        // Miniaturas de la lista, en otro hilo y una a una.
        let (tx, c) = (self.tx_vista.clone(), ctx.clone());
        let para_miniaturas = trabajo.clone();
        thread::spawn(move || {
            for (id, ruta) in para_miniaturas {
                if tx.send((id, Uso::Fila, vista::miniatura(&ruta, 96))).is_err() {
                    return;
                }
                c.request_repaint();
            }
        });
        self.lanzar(trabajo, Trabajo::Analizar, ctx);
    }

    /// Procesa las fotos en otro hilo para que la ventana no se congele.
    fn lanzar(&self, lista: Vec<(u64, PathBuf)>, trabajo: Trabajo, ctx: &egui::Context) {
        if lista.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let t = self.t;
        thread::spawn(move || {
            for (id, ruta) in lista {
                // Si un archivo raro hace fallar el análisis, las demás fotos siguen.
                let hacer = || match trabajo {
                    Trabajo::Analizar => match limpieza::analizar_archivo(&ruta) {
                        Ok(a) => Estado::Analizada(Box::new(a)),
                        Err(e) => Estado::Error(t.error(&e)),
                    },
                    Trabajo::Limpiar(destino, opciones) => {
                        match limpieza::limpiar_archivo(&ruta, destino, t.subcarpeta, opciones) {
                            Ok((antes, ruta)) => Estado::Limpiada {
                                antes: Box::new(antes),
                                despues: limpieza::analizar_archivo(&ruta).ok().map(Box::new),
                                opciones,
                                ruta,
                            },
                            Err(e) => Estado::Error(t.error(&e)),
                        }
                    }
                };
                let estado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(hacer))
                    .unwrap_or_else(|_| Estado::Error(t.error(&limpieza::Error::Danado("fallo interno"))));
                if tx.send((id, estado)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    /// Limpia lo pendiente. Con `solo_nuevas` no repite las que ya se limpiaron
    /// con otro nivel (modo un clic).
    fn limpiar_pendientes(&mut self, solo_nuevas: bool, ctx: &egui::Context) {
        let opciones = self.opciones();
        let lista: Vec<(u64, PathBuf)> = self
            .fotos
            .iter()
            .filter(|f| self.pendiente(&f.estado) && !(solo_nuevas && matches!(f.estado, Estado::Limpiada { .. })))
            .map(|f| (f.id, f.ruta.clone()))
            .collect();
        for foto in &mut self.fotos {
            if lista.iter().any(|(id, _)| *id == foto.id) {
                foto.estado = Estado::Limpiando;
            }
        }
        self.lote = lista.len();
        self.lanzar(lista, Trabajo::Limpiar(self.destino, opciones), ctx);
    }

    fn contar(&self, f: impl Fn(&Estado) -> bool) -> usize {
        self.fotos.iter().filter(|x| f(&x.estado)).count()
    }

    fn ocupado(&self) -> bool {
        self.contar(|e| matches!(e, Estado::Analizando | Estado::Limpiando)) > 0
    }

    fn recibir_resultados(&mut self, ctx: &egui::Context) {
        while let Ok((id, estado)) = self.rx.try_recv() {
            if let Estado::Limpiada { ruta, .. } = &estado
                && self.destino == Destino::Subcarpeta
            {
                self.ultima_carpeta = ruta.parent().map(Path::to_path_buf);
            }
            if matches!(estado, Estado::Analizada(_)) {
                self.auto_pendiente = true;
            }
            if let Some(foto) = self.fotos.iter_mut().find(|f| f.id == id) {
                if matches!(estado, Estado::Limpiada { .. }) {
                    foto.bytes = std::fs::metadata(&foto.ruta).map(|m| m.len()).unwrap_or(foto.bytes);
                }
                foto.estado = estado;
            }
        }
        while let Ok((id, uso, miniatura)) = self.rx_vista.try_recv() {
            let nombre = match uso {
                Uso::Fila => format!("fila-{id}"),
                Uso::Detalle => format!("vista-{id}"),
            };
            let vista = match miniatura {
                Some(m) => Vista::Lista {
                    textura: ctx.load_texture(nombre, m.imagen, Default::default()),
                    ancho: m.ancho,
                    alto: m.alto,
                },
                None => Vista::Sin,
            };
            match uso {
                Uso::Fila => self.miniaturas.insert(id, vista),
                Uso::Detalle => self.vistas.insert(id, vista),
            };
        }
        if let Ok(nueva) = self.rx_nueva.try_recv() {
            self.nueva = nueva;
        }
    }

    fn seleccionar(&mut self, id: u64, ctx: &egui::Context) {
        self.seleccion = Some(id);
        self.historial_completo = false;
        if self.vistas.contains_key(&id) {
            return;
        }
        let Some(foto) = self.fotos.iter().find(|f| f.id == id) else { return };
        self.vistas.insert(id, Vista::Cargando);
        let (ruta, tx, ctx) = (foto.ruta.clone(), self.tx_vista.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = tx.send((id, Uso::Detalle, vista::miniatura(&ruta, 640)));
            ctx.request_repaint();
        });
    }

    fn quitar(&mut self, id: u64) {
        self.fotos.retain(|f| f.id != id);
        self.vistas.remove(&id);
        self.miniaturas.remove(&id);
        if self.seleccion == Some(id) {
            self.seleccion = None;
        }
    }

    fn elegir_fotos(&mut self, ctx: &egui::Context) {
        if let Some(rutas) = rfd::FileDialog::new().add_filter(self.t.filtro_fotos, EXTENSIONES).pick_files() {
            self.agregar(rutas, ctx);
        }
    }

    fn elegir_carpeta(&mut self, ctx: &egui::Context) {
        if let Some(carpeta) = rfd::FileDialog::new().pick_folder() {
            self.agregar(vec![carpeta], ctx);
        }
    }

    // -----------------------------------------------------------------------
    // Secciones de la ventana
    // -----------------------------------------------------------------------

    fn cabecera(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        // Toda la cabecera sirve para mover la ventana (doble clic: maximizar).
        // Se crea primero para que los botones queden por encima.
        let zona = ui.max_rect().expand2(vec2(28.0, 14.0));
        let arrastre = ui.interact(zona, egui::Id::unique("arrastrar-ventana"), Sense::click_and_drag());
        if arrastre.drag_started_by(egui::PointerButton::Primary) && !self.en_borde {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if arrastre.double_clicked() {
            let maximizada = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximizada));
        }

        ui.horizontal(|ui| {
            // En macOS se deja sitio para los botones de colores.
            #[cfg(target_os = "macos")]
            ui.add_space(64.0);
            ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(self.icono.id(), vec2(26.0, 26.0))));
            ui.add_space(2.0);
            ui.label(peso(RichText::new("Tigrito").size(17.0).color(p.texto), 750.0));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                #[cfg(not(target_os = "macos"))]
                {
                    controles_ventana(ui, p);
                    ui.add_space(6.0);
                }
                ui.spacing_mut().item_spacing.x = 14.0;
                let config = boton_configuracion(ui, p, t);
                let antes = self.pref_idioma;
                egui::Popup::menu(&config).width(260.0).show(|ui| {
                    ui.add_space(4.0);
                    ui.label(peso(RichText::new(t.configuracion).size(14.0).color(p.texto), 650.0));
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.etiqueta_idioma).size(12.0).color(p.tenue));
                    let i = &mut self.pref_idioma;
                    opcion_menu(ui, p, i, PrefIdioma::Sistema, t.idioma_sistema, t.idioma_sistema_ayuda, None);
                    for idioma in Idioma::TODOS {
                        let ti = idioma.textos();
                        opcion_menu(ui, p, i, PrefIdioma::Fijo(idioma), ti.nombre_idioma, ti.interfaz_en, None);
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.checkbox(&mut self.auto_limpiar, RichText::new(t.auto_limpiar).size(13.0).color(p.texto))
                        .on_hover_text(t.auto_limpiar_ayuda);
                    let casilla = ui
                        .checkbox(&mut self.buscar_version, RichText::new(t.buscar_version).size(13.0).color(p.texto))
                        .on_hover_text(t.buscar_version_ayuda);
                    if casilla.changed() {
                        if self.buscar_version {
                            self.buscar_version_nueva(ui.ctx());
                        } else {
                            self.nueva = None;
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(t.version(env!("CARGO_PKG_VERSION"))).size(12.0).color(p.tenue));
                });
                if self.pref_idioma != antes {
                    self.t = self.pref_idioma.textos();
                }
                boton_tema(ui, p, t);
                if boton_fantasma(ui, p, t.agregar_carpeta).clicked() {
                    self.elegir_carpeta(ui.ctx());
                }
                if boton_fantasma(ui, p, t.agregar_fotos).clicked() {
                    self.elegir_fotos(ui.ctx());
                }
                if let Some(nueva) = &self.nueva {
                    let texto = RichText::new(format!("{} {} ↗", t.nueva_version, nueva.version))
                        .size(13.0)
                        .color(p.acento);
                    if ui.add(egui::Button::new(texto).frame(false)).clicked() {
                        abrir(std::ffi::OsStr::new(actualizacion::PAGINA));
                    }
                }
            });
        });
    }

    fn vacio(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 110.0).max(20.0));
            ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(self.icono.id(), vec2(96.0, 96.0))));
            ui.add_space(18.0);
            ui.label(peso(RichText::new(t.vacio_titulo).size(26.0).color(p.texto), 650.0));
            ui.add_space(6.0);
            ui.label(RichText::new(t.vacio_ayuda).size(14.0).color(p.suave));
            ui.add_space(26.0);
            ui.label(RichText::new(t.vacio_explicacion).size(12.5).color(p.tenue));
        });
    }

    /// Titular grande y explicación.
    fn resumen(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        let total = self.fotos.len();
        let analizando = self.contar(|e| matches!(e, Estado::Analizando));
        let limpiando = self.contar(|e| matches!(e, Estado::Limpiando));
        let con_marca = self.contar(|e| matches!(e, Estado::Analizada(a) if a.tiene_marca()));
        let opciones = self.opciones();
        // Fotos sin marca de IA pero con algo que quitar (datos privados u otros metadatos).
        let con_privados =
            self.contar(|e| matches!(e, Estado::Analizada(a) if !a.tiene_marca() && a.necesita_limpieza(opciones)));
        let pendientes = self.contar(|e| self.pendiente(e));
        let limpiadas = self.contar(|e| matches!(e, Estado::Limpiada { .. }));
        let errores = self.contar(|e| matches!(e, Estado::Error(_)));

        let (titulo, mut detalle) = if analizando > 0 {
            (t.revisando(total), t.revisando_detalle.to_string())
        } else if limpiando > 0 {
            (t.quitando(limpiando), t.limpiando_detalle.to_string())
        } else if con_marca > 0 {
            let mut d = t.con_marca_detalle.to_string();
            if con_privados > 0 && self.nivel == Nivel::Todo {
                d.push_str(&t.mas_metadatos(con_privados));
            } else if con_privados > 0 {
                d.push_str(&t.mas_privados(con_privados));
            }
            (t.con_marca(con_marca, total), d)
        } else if pendientes > 0 && self.nivel == Nivel::Todo {
            (t.con_metadatos(pendientes, total), t.profunda_detalle.to_string())
        } else if pendientes > 0 {
            (t.con_privados(pendientes, total), t.privados_detalle.to_string())
        } else if limpiadas > 0 {
            let donde = match self.destino {
                Destino::Subcarpeta => t.guardadas_en(t.subcarpeta),
                Destino::Sobrescribir => t.reemplazados.to_string(),
            };
            (t.listo(limpiadas), donde)
        } else if errores == total {
            (t.ninguna_leida.to_string(), String::new())
        } else {
            (t.ninguna_titulo.to_string(), t.ninguna_detalle.to_string())
        };
        if errores > 0 && errores < total {
            detalle.push_str(&t.no_se_pudieron(errores));
        }

        ui.add_space(10.0);
        ui.add(egui::Label::new(peso(RichText::new(titulo).size(27.0).color(p.texto), 650.0)).truncate());
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(detalle).size(13.5).color(p.suave));
            if limpiadas > 0
                && pendientes == 0
                && limpiando == 0
                && let Some(carpeta) = self.ultima_carpeta.clone()
                && ui.link(RichText::new(t.abrir_carpeta).size(13.5)).clicked()
            {
                abrir(carpeta.as_os_str());
            }
        });
    }

    fn lista(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.fotos(self.fotos.len())).size(12.5).color(p.tenue));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Mismo hueco que el botón ✕ de las filas, para alinear con la columna de estado.
                ui.add_space(28.0);
                let vaciar = ui.add_enabled(
                    !self.ocupado(),
                    egui::Button::new(RichText::new(t.vaciar_lista).size(12.5).color(p.tenue)).frame(false),
                );
                if vaciar.clicked() {
                    self.fotos.clear();
                    self.vistas.clear();
                    self.miniaturas.clear();
                    self.seleccion = None;
                    self.ultima_carpeta = None;
                }
            });
        });
        ui.add_space(2.0);

        let mut accion = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for foto in &self.fotos {
                let pendiente = self.pendiente(&foto.estado);
                let elegida = self.seleccion == Some(foto.id);
                let miniatura = self.miniaturas.get(&foto.id);
                if let Some(a) = fila(ui, p, t, foto, miniatura, pendiente, elegida) {
                    accion = Some((foto.id, a));
                }
            }
        });
        match accion {
            Some((id, AccionFila::Quitar)) => self.quitar(id),
            Some((id, AccionFila::Seleccionar)) => {
                if self.seleccion == Some(id) {
                    self.seleccion = None;
                } else {
                    self.seleccionar(id, ui.ctx());
                }
            }
            None => {}
        }
    }

    fn pie(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        let pendientes = self.contar(|e| self.pendiente(e));
        let ocupado = self.ocupado();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let valor = match self.destino {
                        Destino::Subcarpeta => t.valor_subcarpeta(),
                        Destino::Sobrescribir => t.valor_reemplazar().to_string(),
                    };
                    ui.label(RichText::new(t.guardar_en).size(13.0).color(p.tenue));
                    ui.menu_button(RichText::new(format!("{valor}  ▾")).size(13.0).color(p.texto), |ui| {
                        ui.set_min_width(270.0);
                        opcion_menu(
                            ui,
                            p,
                            &mut self.destino,
                            Destino::Subcarpeta,
                            &t.opcion_subcarpeta(),
                            t.opcion_subcarpeta_ayuda,
                            Some(&t.opcion_subcarpeta_detalle()),
                        );
                        opcion_menu(
                            ui,
                            p,
                            &mut self.destino,
                            Destino::Sobrescribir,
                            t.opcion_reemplazar,
                            t.opcion_reemplazar_ayuda,
                            Some(t.opcion_reemplazar_detalle),
                        );
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let valor = match self.nivel {
                        Nivel::Ia => t.valor_nivel_ia,
                        Nivel::Privados => t.valor_nivel_privados,
                        Nivel::Todo => t.valor_nivel_todo,
                    };
                    ui.label(RichText::new(t.quitar).size(13.0).color(p.tenue));
                    ui.menu_button(RichText::new(format!("{valor}  ▾")).size(13.0).color(p.texto), |ui| {
                        ui.set_min_width(330.0);
                        let n = &mut self.nivel;
                        opcion_menu(ui, p, n, Nivel::Ia, t.nivel_ia, t.nivel_ia_ayuda, Some(t.nivel_ia_detalle));
                        opcion_menu(
                            ui,
                            p,
                            n,
                            Nivel::Privados,
                            t.nivel_privados,
                            t.nivel_privados_ayuda,
                            Some(t.nivel_privados_detalle),
                        );
                        opcion_menu(ui, p, n, Nivel::Todo, t.nivel_todo, t.nivel_todo_ayuda, Some(t.nivel_todo_detalle));
                    });
                });
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let limpiando = self.contar(|e| matches!(e, Estado::Limpiando));
                if limpiando > 0 && self.lote > 0 {
                    let hechas = self.lote.saturating_sub(limpiando);
                    boton_progreso(ui, p, &t.progreso(hechas, self.lote), hechas as f32 / self.lote as f32);
                    return;
                }
                let activo = pendientes > 0 && !ocupado;
                let texto = if ocupado {
                    t.trabajando.to_string()
                } else if pendientes > 0 {
                    t.boton(pendientes, self.nivel != Nivel::Ia)
                } else {
                    t.nada_que_quitar.to_string()
                };
                let boton = egui::Button::new(
                    peso(RichText::new(texto).size(14.5), 650.0).color(if activo { Color32::WHITE } else { p.tenue }),
                )
                .fill(if activo { p.acento } else { p.superficie })
                .corner_radius(CornerRadius::same(10))
                .min_size(vec2(210.0, 42.0));
                if ui.add_enabled(activo, boton).clicked() {
                    self.limpiar_pendientes(false, ui.ctx());
                }
            });
        });
    }

    /// Panel lateral con la vista previa y lo que se encontró en la foto.
    fn detalles(&mut self, ui: &mut egui::Ui, id: u64) {
        let (p, t) = (paleta(ui), self.t);
        let Some(foto) = self.fotos.iter().find(|f| f.id == id) else { return };
        let mut cerrar = false;
        let mut ver_todo = false;

        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("✕").size(13.0).color(p.suave)).frame(false))
                    .on_hover_text(t.cerrar)
                    .clicked()
                {
                    cerrar = true;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(peso(RichText::new(&foto.nombre).size(14.5).color(p.texto), 650.0)).truncate());
                });
            });
        });
        ui.add_space(8.0);

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let ancho = ui.available_width();
            let mut dimensiones = None;
            match self.vistas.get(&id) {
                Some(Vista::Lista { textura, ancho: w, alto: h }) => {
                    dimensiones = Some((*w, *h));
                    ui.add(
                        egui::Image::new(egui::load::SizedTexture::from_handle(textura))
                            .max_width(ancho)
                            .max_height(ancho * 1.2)
                            .corner_radius(8),
                    );
                }
                otro => {
                    let texto = if matches!(otro, Some(Vista::Sin)) { t.sin_vista } else { t.cargando_vista };
                    let (r, _) = ui.allocate_exact_size(vec2(ancho, ancho * 0.66), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(8), p.superficie);
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        texto,
                        egui::FontId::proportional(12.5),
                        p.tenue,
                    );
                }
            }
            ui.add_space(14.0);

            let analisis = match &foto.estado {
                Estado::Analizada(a) => Some(a.as_ref()),
                Estado::Limpiada { antes, .. } => Some(antes.as_ref()),
                _ => None,
            };
            let limpiada = matches!(foto.estado, Estado::Limpiada { .. });

            if let Estado::Error(e) = &foto.estado {
                ui.label(RichText::new(e).size(13.0).color(p.error));
                ui.add_space(10.0);
            }

            if let Some(a) = analisis {
                // Formato, tamaño y dimensiones, debajo de la vista previa.
                let mut formato = format!("{} · {}", a.formato.nombre(), t.tamano_archivo(foto.bytes));
                if let Some((w, h)) = dimensiones {
                    formato.push_str(&format!(" · {w} × {h}"));
                }
                ui.label(RichText::new(formato).size(12.0).color(p.tenue));
                ui.add_space(16.0);

                // Marca de IA
                seccion(ui, p, t.seccion_ia, limpiada && a.tiene_marca());
                if a.bloques_c2pa > 0 {
                    let c = &a.info.c2pa;
                    texto_linea(ui, p.texto, &t.ediciones(c.ediciones));
                    if !c.herramientas.is_empty() {
                        par(ui, p, t.herramienta, &c.herramientas.join(", "));
                    }
                    if let Some(f) = &c.firmante {
                        par(ui, p, t.firmado_por, f);
                    }
                }
                if a.xmp_ia {
                    texto_linea(ui, p.texto, t.marca_iptc);
                }
                if let Some(tipo) = &a.info.tipo_ia {
                    par(ui, p, t.tipo, &t.tipo_ia(tipo));
                }
                if !a.tiene_marca() {
                    texto_linea(ui, p.suave, t.sin_marca_ia);
                } else {
                    // Qué verá la gente en Instagram, Facebook y Threads, antes y después.
                    let sin_marca_despues = matches!(&foto.estado,
                        Estado::Limpiada { despues: Some(d), .. } if !d.tiene_marca());
                    ui.add_space(4.0);
                    if sin_marca_despues {
                        texto_linea(ui, p.ok, t.aviso_meta_limpia);
                    } else if !limpiada {
                        texto_linea(ui, p.acento, t.aviso_meta);
                    }
                }
                // Otras pistas: nombres de generadores en los metadatos.
                let pistas: Vec<&limpieza::Pista> =
                    a.pistas_ia.iter().filter(|x| x.campo != "dcterms:provenance").collect();
                if !pistas.is_empty() && !limpiada {
                    ui.add_space(6.0);
                    texto_linea(ui, p.acento, t.pistas_titulo);
                    for pista in &pistas {
                        par(ui, p, &pista.campo, &pista.valor);
                    }
                    if self.nivel != Nivel::Todo {
                        ui.label(RichText::new(t.pistas_nota).size(12.0).color(p.tenue));
                    }
                }
                // Imagen generada entera con IA: puede tener una marca invisible en los píxeles.
                let generada = matches!(a.info.tipo_ia.as_deref(), Some("trainedAlgorithmicMedia") | Some("algorithmicMedia"));
                if generada || !pistas.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(t.marca_agua_nota).size(12.0).color(p.tenue));
                }

                // Historial de ediciones del C2PA ("abrir" no aporta nada).
                let historial: Vec<&limpieza::Accion> =
                    a.info.c2pa.historial.iter().filter(|x| x.accion != "c2pa.opened").collect();
                if !historial.is_empty() {
                    ui.add_space(16.0);
                    seccion(ui, p, t.historial, false);
                    let limite = if self.historial_completo { historial.len() } else { historial.len().min(5) };
                    for (i, accion) in historial.iter().take(limite).enumerate() {
                        let que = accion.herramienta.clone().unwrap_or_else(|| t.accion(&accion.accion));
                        let cuando = accion.cuando.as_deref().unwrap_or("—");
                        linea_tiempo(ui, p, cuando, &que, i == 0, i + 1 == limite);
                    }
                    if historial.len() > limite
                        && ui.link(RichText::new(t.mas(historial.len() - limite)).size(12.5)).clicked()
                    {
                        ver_todo = true;
                    }
                }
                ui.add_space(16.0);

                // Qué se quita y qué se conserva (antes → después).
                let (despues, opciones) = match &foto.estado {
                    Estado::Limpiada { despues, opciones, .. } => (despues.as_deref(), *opciones),
                    _ => (None, self.opciones()),
                };
                let campos: Vec<Campo> = Campo::TODOS.into_iter().filter(|c| c.presente(a)).collect();
                if !campos.is_empty() {
                    seccion(ui, p, if limpiada { t.seccion_cambios } else { t.seccion_metadatos }, false);
                }
                for campo in campos {
                    let quitado = match despues {
                        Some(d) if limpiada => !campo.presente(d),
                        _ => campo.se_quita(opciones),
                    };
                    let (estado, color) = match (limpiada, quitado) {
                        (false, true) => (t.se_quitara, p.acento),
                        (false, false) => (t.se_conserva, p.tenue),
                        (true, true) => (t.quitado, p.ok),
                        (true, false) => (t.conservado, p.tenue),
                    };
                    fila_cambio(ui, p, campo.etiqueta(t), &campo.valor(a, t), quitado, estado, color);
                }
                if a.privados.alguno() && self.nivel == Nivel::Ia && !limpiada {
                    ui.add_space(4.0);
                    ui.label(RichText::new(t.privados_nota).size(12.0).color(p.tenue));
                }
            }

            if let Estado::Limpiada { ruta, .. } = &foto.estado {
                ui.add_space(14.0);
                if ui.link(RichText::new(t.mostrar_en_carpeta).size(13.0)).clicked() {
                    mostrar_en_carpeta(ruta);
                }
            }
        });

        if cerrar {
            self.seleccion = None;
        }
        if ver_todo {
            self.historial_completo = true;
        }
    }
}

/// Un dato de la foto en la comparación antes/después.
#[derive(Clone, Copy)]
enum Campo {
    C2pa,
    Xmp,
    Gps,
    Serie,
    Autor,
    Camara,
    Objetivo,
    Fecha,
    Otros,
    Pistas,
}

impl Campo {
    const TODOS: [Campo; 10] = [
        Campo::C2pa,
        Campo::Xmp,
        Campo::Gps,
        Campo::Serie,
        Campo::Autor,
        Campo::Camara,
        Campo::Objetivo,
        Campo::Fecha,
        Campo::Otros,
        Campo::Pistas,
    ];

    fn presente(self, a: &Analisis) -> bool {
        match self {
            Campo::C2pa => a.bloques_c2pa > 0,
            Campo::Xmp => a.xmp_ia,
            Campo::Gps => a.privados.gps,
            Campo::Serie => a.privados.serie,
            Campo::Autor => a.privados.autor,
            Campo::Camara => a.info.camara.is_some(),
            Campo::Objetivo => a.info.objetivo.is_some(),
            Campo::Fecha => a.info.fecha.is_some(),
            Campo::Otros => !a.metadatos.is_empty(),
            Campo::Pistas => !a.pistas_ia.is_empty(),
        }
    }

    /// Si Tigrito lo quita con estas opciones.
    fn se_quita(self, opciones: Opciones) -> bool {
        match self {
            Campo::C2pa | Campo::Xmp => true,
            Campo::Gps | Campo::Serie | Campo::Autor => opciones.quita_privados(),
            Campo::Camara | Campo::Objetivo | Campo::Fecha | Campo::Otros | Campo::Pistas => opciones.profunda,
        }
    }

    fn etiqueta(self, t: &Textos) -> &'static str {
        match self {
            Campo::C2pa => t.content_credentials,
            Campo::Xmp => t.marca_xmp_etiqueta,
            Campo::Gps => t.ubicacion_gps,
            Campo::Serie => t.numero_serie,
            Campo::Autor => t.autor,
            Campo::Camara => t.camara,
            Campo::Objetivo => t.objetivo,
            Campo::Fecha => t.fecha,
            Campo::Otros => t.otros_metadatos,
            Campo::Pistas => t.campo_pistas,
        }
    }

    fn valor(self, a: &Analisis, t: &Textos) -> String {
        let o = |v: &Option<String>| v.clone().unwrap_or_else(|| t.si.to_string());
        match self {
            Campo::C2pa => t.ediciones_corto(a.info.c2pa.ediciones),
            Campo::Xmp => a.info.tipo_ia.as_deref().map(|v| t.tipo_ia(v)).unwrap_or_else(|| "DigitalSourceType".into()),
            Campo::Gps => o(&a.info.gps),
            Campo::Serie => o(&a.info.serie),
            Campo::Autor => o(&a.info.autor),
            Campo::Camara => o(&a.info.camara),
            Campo::Objetivo => o(&a.info.objetivo),
            Campo::Fecha => o(&a.info.fecha),
            Campo::Otros => a.metadatos.join(" · "),
            Campo::Pistas => a.pistas_ia.iter().map(|x| format!("{}: {}", x.campo, x.valor)).collect::<Vec<_>>().join(" · "),
        }
    }
}

// ---------------------------------------------------------------------------
// Piezas de interfaz
// ---------------------------------------------------------------------------

fn cargar_icono(ctx: &egui::Context) -> egui::TextureHandle {
    let img = image::load_from_memory(include_bytes!("../assets/icono-256.png"))
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let tam = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(tam, img.as_raw());
    ctx.load_texture("icono", color, egui::TextureOptions::LINEAR)
}

/// Botones de minimizar, maximizar y cerrar (Windows y Linux).
#[cfg(not(target_os = "macos"))]
fn controles_ventana(ui: &mut egui::Ui, p: &Paleta) {
    let maximizada = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    // Orden de derecha a izquierda: cerrar, maximizar, minimizar.
    for boton in 0..3 {
        let (rect, r) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
        let encima = r.hovered();
        let cerrar = boton == 0;
        if encima {
            let fondo = if cerrar { Color32::from_rgb(232, 17, 35) } else { p.superficie };
            ui.painter().rect_filled(rect, CornerRadius::same(6), fondo);
        }
        let color = if encima && cerrar { Color32::WHITE } else if encima { p.texto } else { p.suave };
        let trazo = Stroke::new(1.2, color);
        let c = rect.center();
        let pintor = ui.painter();
        match boton {
            0 => {
                pintor.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], trazo);
                pintor.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], trazo);
            }
            1 if maximizada => {
                let r1 = Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0));
                let r2 = Rect::from_center_size(c + vec2(1.5, -1.5), vec2(8.0, 8.0));
                pintor.rect_stroke(r2, CornerRadius::same(1), trazo, egui::StrokeKind::Middle);
                pintor.rect_filled(r1, CornerRadius::same(1), if encima { p.superficie } else { p.fondo });
                pintor.rect_stroke(r1, CornerRadius::same(1), trazo, egui::StrokeKind::Middle);
            }
            1 => {
                let r = Rect::from_center_size(c, vec2(10.0, 10.0));
                pintor.rect_stroke(r, CornerRadius::same(1), trazo, egui::StrokeKind::Middle);
            }
            _ => {
                pintor.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], trazo);
            }
        }
        if r.clicked() {
            let orden = match boton {
                0 => egui::ViewportCommand::Close,
                1 => egui::ViewportCommand::Maximized(!maximizada),
                _ => egui::ViewportCommand::Minimized(true),
            };
            ui.ctx().send_viewport_cmd(orden);
        }
    }
}

/// Sin marco del sistema, los bordes se usan para cambiar el tamaño de la
/// ventana. Devuelve `true` si el puntero está en un borde.
#[cfg(not(target_os = "macos"))]
fn bordes_redimensionar(ctx: &egui::Context) -> bool {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return false;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return false };
    let r = ctx.content_rect();
    let m = 6.0;
    let (izq, der, arr, aba) = (pos.x < r.left() + m, pos.x > r.right() - m, pos.y < r.top() + m, pos.y > r.bottom() - m);
    let (dir, cursor) = match (izq, der, arr, aba) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
        (true, ..) => (D::West, C::ResizeWest),
        (_, true, ..) => (D::East, C::ResizeEast),
        (_, _, true, _) => (D::North, C::ResizeNorth),
        (.., true) => (D::South, C::ResizeSouth),
        _ => return false,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
    true
}

fn boton_fantasma(ui: &mut egui::Ui, p: &Paleta, texto: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(texto).size(13.5).color(p.suave)).frame(false))
}

/// Botón redondo de configuración, con un engranaje dibujado.
fn boton_configuracion(ui: &mut egui::Ui, p: &Paleta, t: &Textos) -> egui::Response {
    let (rect, respuesta) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let respuesta = respuesta.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t.configuracion);
    let pintor = ui.painter();
    let encima = respuesta.hovered();
    let fondo = if encima { p.superficie } else { p.fondo };
    pintor.circle_filled(rect.center(), 15.0, fondo);
    let color = if encima { p.texto } else { p.suave };
    let c = rect.center();
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let d = vec2(a.cos(), a.sin());
        pintor.line_segment([c + d * 5.0, c + d * 8.5], Stroke::new(2.6, color));
    }
    pintor.circle_filled(c, 6.0, color);
    pintor.circle_filled(c, 2.6, fondo);
    respuesta
}

/// Botón redondo para cambiar de tema, con un sol o una luna dibujados.
fn boton_tema(ui: &mut egui::Ui, p: &Paleta, t: &Textos) {
    let oscuro = ui.visuals().dark_mode;
    let (rect, respuesta) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let respuesta = respuesta
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if oscuro { t.modo_claro } else { t.modo_oscuro });
    let pintor = ui.painter();
    let fondo = if respuesta.hovered() { p.superficie } else { p.fondo };
    pintor.circle_filled(rect.center(), 15.0, fondo);
    let color = if respuesta.hovered() { p.texto } else { p.suave };
    let c = rect.center();
    if oscuro {
        pintor.circle_filled(c, 4.0, color);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::TAU / 8.0;
            let d = vec2(a.cos(), a.sin());
            pintor.line_segment([c + d * 6.5, c + d * 9.0], Stroke::new(1.6, color));
        }
    } else {
        pintor.circle_filled(c, 7.0, color);
        pintor.circle_filled(c + vec2(3.5, -3.0), 6.0, fondo);
    }
    if respuesta.clicked() {
        ui.ctx().set_theme(if oscuro { Theme::Light } else { Theme::Dark });
    }
}

/// El botón principal mientras limpia: se va llenando de naranja.
fn boton_progreso(ui: &mut egui::Ui, p: &Paleta, texto: &str, avance: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(210.0, 42.0), Sense::hover());
    let avance = ui.ctx().animate_value_with_time(egui::Id::unique("progreso"), avance, 0.35);
    let radio = CornerRadius::same(10);
    let lleno = Rect::from_min_size(rect.min, vec2(rect.width() * avance, rect.height()));
    let fuente = egui::FontId::proportional(14.5);
    let pintor = ui.painter();
    let texto = &texto.to_string();
    pintor.rect_filled(rect, radio, p.superficie);
    pintor.text(rect.center(), egui::Align2::CENTER_CENTER, texto, fuente.clone(), p.texto);
    // La parte llena se pinta recortada, con el texto en blanco encima.
    let recorte = pintor.with_clip_rect(lleno);
    recorte.rect_filled(rect, radio, p.acento);
    recorte.text(rect.center(), egui::Align2::CENTER_CENTER, texto, fuente, Color32::WHITE);
}

enum AccionFila {
    Seleccionar,
    Quitar,
}

/// Fila de una foto.
fn fila(
    ui: &mut egui::Ui,
    p: &Paleta,
    t: &Textos,
    foto: &Foto,
    miniatura: Option<&Vista>,
    pendiente: bool,
    elegida: bool,
) -> Option<AccionFila> {
    let (rect, respuesta) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    // Miniatura cuadrada a la izquierda (recorte centrado).
    let cuadro = Rect::from_min_size(rect.left_center() - vec2(0.0, 17.0), vec2(34.0, 34.0));
    match miniatura {
        Some(Vista::Lista { textura, .. }) => {
            let [w, h] = textura.resolution().map(|v| v as f32);
            let uv = if w > h {
                let m = (1.0 - h / w) / 2.0;
                Rect::from_min_max(egui::pos2(m, 0.0), egui::pos2(1.0 - m, 1.0))
            } else {
                let m = (1.0 - w / h) / 2.0;
                Rect::from_min_max(egui::pos2(0.0, m), egui::pos2(1.0, 1.0 - m))
            };
            egui::Image::from_texture(egui::load::SizedTexture::from_handle(textura))
                .uv(uv)
                .corner_radius(6)
                .paint_at(ui, cuadro);
        }
        _ => {
            ui.painter().rect_filled(cuadro, CornerRadius::same(6), p.superficie);
            if es_video(&foto.ruta) {
                // Triángulo de "reproducir" para distinguir los videos.
                let c = cuadro.center();
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![c + vec2(-4.0, -6.0), c + vec2(7.0, 0.0), c + vec2(-4.0, 6.0)],
                    p.tenue,
                    Stroke::NONE,
                ));
            }
        }
    }
    if elegida {
        ui.painter().rect_stroke(cuadro.expand(1.5), CornerRadius::same(7), Stroke::new(1.5, p.acento), egui::StrokeKind::Outside);
    }
    // Sin fondo al pasar el ratón: solo se aclara el nombre y aparece el ✕.
    let encima = ui.rect_contains_pointer(rect);

    let (punto, estado, color_estado, ayuda): (Option<Color32>, String, Color32, Option<String>) =
        match &foto.estado {
            Estado::Analizando => (None, t.estado_revisando.into(), p.tenue, None),
            Estado::Analizada(a) | Estado::Limpiada { despues: Some(a), .. } if pendiente => {
                let texto = if a.bloques_c2pa > 0 {
                    t.bloques_c2pa(a.bloques_c2pa)
                } else if a.xmp_ia {
                    t.marca_xmp.into()
                } else if a.privados.alguno() {
                    t.lista_privados(a.privados)
                } else {
                    a.metadatos.join(" · ")
                };
                (Some(p.acento), texto, p.acento, None)
            }
            Estado::Analizada(a) if a.pistas_ia.iter().any(|x| x.campo != "dcterms:provenance") => {
                (None, t.estado_pistas.into(), p.acento, None)
            }
            Estado::Analizada(_) => (None, t.estado_sin_marca.into(), p.tenue, None),
            Estado::Limpiando => (Some(p.acento), t.estado_quitando.into(), p.suave, None),
            Estado::Limpiada { ruta, .. } => (Some(p.ok), t.estado_limpia.into(), p.ok, Some(ruta.display().to_string())),
            Estado::Error(e) => (Some(p.error), t.estado_error.into(), p.error, Some(e.clone())),
        };
    let color_nombre = if elegida {
        p.acento
    } else {
        match &foto.estado {
            Estado::Analizando | Estado::Analizada(_) if !pendiente && !encima => p.suave,
            _ => p.texto,
        }
    };

    let mut quitar = false;
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    hijo.allocate_ui_with_layout(
        vec2(20.0, rect.height()),
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            let ocupada = matches!(foto.estado, Estado::Analizando | Estado::Limpiando);
            if encima && !ocupada {
                let boton = ui
                    .add(egui::Button::new(RichText::new("✕").size(12.0).color(p.tenue)).frame(false))
                    .on_hover_text(t.quitar_de_lista);
                quitar = boton.clicked();
            }
        },
    );
    hijo.add_space(8.0);
    let etiqueta = hijo.label(RichText::new(estado).size(12.5).color(color_estado));
    if let Some(ayuda) = ayuda {
        etiqueta.on_hover_text(ayuda);
    }
    if let Some(color) = punto {
        let (r, _) = hijo.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        hijo.painter().circle_filled(r.center(), 3.5, color);
    }
    hijo.add_space(16.0);
    hijo.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(48.0);
        let nombre = RichText::new(&foto.nombre).size(13.5).color(color_nombre);
        let nombre = if elegida { peso(nombre, 650.0) } else { nombre };
        ui.add(egui::Label::new(nombre).truncate());
    });

    if quitar {
        Some(AccionFila::Quitar)
    } else if respuesta.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        Some(AccionFila::Seleccionar)
    } else {
        None
    }
}

/// Título de sección del panel de detalles, con "✓" si ya se quitó.
fn seccion(ui: &mut egui::Ui, p: &Paleta, titulo: &str, quitado: bool) {
    ui.horizontal(|ui| {
        ui.label(peso(RichText::new(titulo).size(12.0).color(p.tenue), 650.0));
        if quitado {
            ui.label(RichText::new("✓").size(12.0).color(p.ok));
        }
    });
    ui.add_space(2.0);
}

fn texto_linea(ui: &mut egui::Ui, color: Color32, texto: &str) {
    ui.label(RichText::new(texto).size(13.0).color(color));
}

/// Fila de la comparación: dato, valor (tachado si se quitó) y estado.
fn fila_cambio(ui: &mut egui::Ui, p: &Paleta, etiqueta: &str, valor: &str, tachado: bool, estado: &str, color: Color32) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(104.0, 18.0), Layout::left_to_right(Align::Min), |ui| {
            ui.set_width(104.0);
            ui.label(RichText::new(etiqueta).size(12.5).color(p.suave));
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.label(peso(RichText::new(estado).size(11.5).color(color), 600.0));
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                let mut v = RichText::new(valor).size(12.5).color(if tachado { p.tenue } else { p.texto });
                if tachado {
                    v = v.strikethrough();
                }
                ui.add(egui::Label::new(v).wrap());
            });
        });
    });
    ui.add_space(2.0);
}

/// Un punto de la línea de tiempo del historial C2PA.
fn linea_tiempo(ui: &mut egui::Ui, p: &Paleta, cuando: &str, que: &str, primero: bool, ultimo: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 22.0), Sense::hover());
        let c = r.center();
        let pintor = ui.painter();
        let trazo = Stroke::new(1.5, p.linea);
        if !primero {
            pintor.line_segment([egui::pos2(c.x, r.top() - 3.0), c], trazo);
        }
        if !ultimo {
            pintor.line_segment([c, egui::pos2(c.x, r.bottom() + 3.0)], trazo);
        }
        pintor.circle_filled(c, 3.5, p.acento);
        ui.label(RichText::new(cuando).size(12.0).color(p.tenue));
        ui.label(RichText::new(que).size(12.5).color(p.texto));
    });
}

/// Fila "clave   valor" del panel de detalles.
fn par(ui: &mut egui::Ui, p: &Paleta, clave: &str, valor: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(110.0, 18.0), Layout::left_to_right(Align::Min), |ui| {
            ui.set_width(110.0);
            ui.label(RichText::new(clave).size(12.5).color(p.suave));
        });
        ui.add(egui::Label::new(RichText::new(valor).size(12.5).color(p.texto)).wrap());
    });
}

/// Opción del menú "Guardar en", con título y una línea de explicación.
fn opcion_menu<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    p: &Paleta,
    actual: &mut T,
    valor: T,
    titulo: &str,
    explicacion: &str,
    detalle: Option<&str>,
) {
    let elegida = *actual == valor;
    let respuesta = ui
        .scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
            let encima = ui.response().hovered();
            egui::Frame::new()
                .fill(if encima { p.superficie } else { Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let color = if elegida { p.acento } else { Color32::TRANSPARENT };
                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, color);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(peso(RichText::new(titulo).size(13.5).color(p.texto), 600.0));
                            ui.label(RichText::new(explicacion).size(12.0).color(p.tenue));
                        });
                    });
                });
        })
        .response;
    let respuesta = match detalle {
        Some(d) => respuesta.on_hover_ui(|ui| {
            ui.set_max_width(300.0);
            ui.label(RichText::new(d).size(12.5));
        }),
        None => respuesta,
    };
    if respuesta.clicked() {
        *actual = valor;
        ui.close();
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let destino = match self.destino {
            Destino::Subcarpeta => "subcarpeta",
            Destino::Sobrescribir => "reemplazar",
        };
        storage.set_string("destino", destino.into());
        let nivel = match self.nivel {
            Nivel::Ia => "ia",
            Nivel::Privados => "privados",
            Nivel::Todo => "todo",
        };
        storage.set_string("nivel", nivel.into());
        let idioma = match self.pref_idioma {
            PrefIdioma::Sistema => "sistema",
            PrefIdioma::Fijo(i) => i.codigo(),
        };
        storage.set_string("idioma", idioma.into());
        storage.set_string("auto_limpiar", if self.auto_limpiar { "1" } else { "0" }.into());
        storage.set_string("buscar_version", if self.buscar_version { "1" } else { "0" }.into());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.recibir_resultados(&ctx);
        // Modo un clic: cuando ya se revisó todo lo agregado, se limpia solo.
        if self.auto_limpiar && self.auto_pendiente && !self.ocupado() {
            self.auto_pendiente = false;
            self.limpiar_pendientes(true, &ctx);
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.en_borde = bordes_redimensionar(&ctx);
        }

        let soltados: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !soltados.is_empty() {
            self.agregar(soltados, &ctx);
        }
        let arrastrando = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let p = paleta(ui);
        let margen = |izq, der, arriba, abajo| Margin { left: izq, right: der, top: arriba, bottom: abajo };

        egui::Panel::top("cabecera")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(28, 14, 12, 6)))
            .show(ui, |ui| self.cabecera(ui));

        if self.fotos.is_empty() {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(28, 28, 0, 0)))
                .show(ui, |ui| self.vacio(ui));
        } else {
            egui::Panel::bottom("pie")
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(28, 28, 14, 20)))
                .show(ui, |ui| self.pie(ui));
            if let Some(id) = self.seleccion {
                egui::Panel::right("detalles")
                    .resizable(false)
                    .exact_size(330.0)
                    .show_separator_line(true)
                    .frame(
                        egui::Frame::new()
                            .fill(p.panel)
                            .inner_margin(margen(22, 22, 12, 12)),
                    )
                    .show(ui, |ui| self.detalles(ui, id));
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(28, 28, 4, 0)))
                .show(ui, |ui| {
                    self.resumen(ui);
                    self.lista(ui);
                });
        }

        // Sin marco del sistema, una línea fina marca el borde de la ventana.
        #[cfg(not(target_os = "macos"))]
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("borde")));
            pintor.rect_stroke(ctx.content_rect(), 0.0, Stroke::new(1.0, p.linea), egui::StrokeKind::Inside);
        }

        if arrastrando {
            let pantalla = ctx.content_rect();
            let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("soltar")));
            pintor.rect_filled(pantalla, 0.0, p.fondo.gamma_multiply(0.94));
            pintor.rect_stroke(
                pantalla.shrink(16.0),
                CornerRadius::same(16),
                Stroke::new(2.0, p.acento),
                egui::StrokeKind::Inside,
            );
            pintor.text(
                pantalla.center(),
                egui::Align2::CENTER_CENTER,
                self.t.soltar,
                egui::FontId::proportional(26.0),
                p.texto,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn esperar(app: &mut App, ctx: &egui::Context) {
        let inicio = Instant::now();
        while app.ocupado() {
            assert!(inicio.elapsed() < Duration::from_secs(20), "no terminó");
            thread::sleep(Duration::from_millis(5));
            app.recibir_resultados(ctx);
        }
    }

    /// Una foto limpia con «solo la marca» se puede volver a limpiar con un nivel mayor.
    #[test]
    fn repite_con_un_nivel_mayor() {
        let xmp = br#"<x:xmpmeta><rdf:Description exif:GPSLatitude="33,1S" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia"/></x:xmpmeta>"#;
        let cuerpo = [&b"http://ns.adobe.com/xap/1.0/\0"[..], xmp].concat();
        let mut foto = vec![0xFF, 0xD8, 0xFF, 0xE1];
        foto.extend(((cuerpo.len() + 2) as u16).to_be_bytes());
        foto.extend(cuerpo);
        foto.extend([0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]);
        let carpeta = std::env::temp_dir().join(format!("tigrito-nivel-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("a.jpg");
        std::fs::write(&ruta, foto).unwrap();

        let ctx = egui::Context::default();
        let mut app = App::new(Idioma::del_sistema().textos(), &ctx);
        app.agregar(vec![ruta], &ctx);
        esperar(&mut app, &ctx);
        app.limpiar_pendientes(false, &ctx);
        esperar(&mut app, &ctx);
        assert!(!app.pendiente(&app.fotos[0].estado));

        app.nivel = Nivel::Privados;
        assert!(app.pendiente(&app.fotos[0].estado));
        // El modo un clic no repite las que ya estaban limpias.
        app.limpiar_pendientes(true, &ctx);
        assert!(!app.ocupado());
        app.limpiar_pendientes(false, &ctx);
        esperar(&mut app, &ctx);
        assert!(!app.pendiente(&app.fotos[0].estado));
        let Estado::Limpiada { despues: Some(d), .. } = &app.fotos[0].estado else { panic!("no quedó limpia") };
        assert!(!d.tiene_marca() && !d.privados.alguno());
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
