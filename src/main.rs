// Sin ventana de consola en Windows (solo en compilación release).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod limpieza;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
    Theme, UiBuilder, Visuals, vec2,
};
use limpieza::{Analisis, Destino, NOMBRE_SUBCARPETA};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

// ---------------------------------------------------------------------------
// Paletas: casi todo es neutro; el naranja solo marca lo que importa
// (fotos con marca de IA y la acción principal).
// ---------------------------------------------------------------------------

struct Paleta {
    fondo: Color32,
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
    superficie: Color32::from_rgb(29, 29, 33),
    linea: Color32::from_rgb(52, 52, 58),
    texto: Color32::from_rgb(237, 237, 240),
    suave: Color32::from_rgb(160, 160, 168),
    tenue: Color32::from_rgb(100, 100, 108),
    acento: Color32::from_rgb(249, 115, 22),
    ok: Color32::from_rgb(74, 222, 128),
    error: Color32::from_rgb(248, 113, 113),
};

const CLARA: Paleta = Paleta {
    fondo: Color32::from_rgb(250, 250, 249),
    superficie: Color32::from_rgb(240, 239, 237),
    linea: Color32::from_rgb(222, 220, 217),
    texto: Color32::from_rgb(28, 25, 23),
    suave: Color32::from_rgb(110, 104, 99),
    tenue: Color32::from_rgb(165, 159, 154),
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

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tigrito")
            .with_inner_size([820.0, 600.0])
            .with_min_inner_size([560.0, 440.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    // Fotos o carpetas recibidas al abrir: "Abrir con", arrastrar sobre el .exe
    // o desde la línea de comandos.
    let iniciales: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    eframe::run_native(
        "Tigrito",
        opciones,
        Box::new(|cc| {
            // El tema elegido se recuerda entre sesiones; la primera vez se
            // sigue el de Windows.
            aplicar_temas(&cc.egui_ctx);
            let mut app = App::default();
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
    Limpia,
    ConMarca(Analisis),
    Limpiando,
    Limpiada { ruta: PathBuf },
    Error(String),
}

struct Foto {
    id: u64,
    ruta: PathBuf,
    nombre: String,
    estado: Estado,
}

enum Trabajo {
    Analizar,
    Limpiar(Destino),
}

struct App {
    fotos: Vec<Foto>,
    siguiente_id: u64,
    destino: Destino,
    tx: Sender<(u64, Estado)>,
    rx: Receiver<(u64, Estado)>,
    /// Última carpeta `sin-ia` donde se guardaron fotos.
    ultima_carpeta: Option<PathBuf>,
}

impl Default for App {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            fotos: Vec::new(),
            siguiente_id: 0,
            destino: Destino::Subcarpeta,
            tx,
            rx,
            ultima_carpeta: None,
        }
    }
}

fn es_jpeg(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
}

fn fotos(n: usize) -> String {
    if n == 1 { "1 foto".into() } else { format!("{n} fotos") }
}

impl App {
    /// Agrega archivos o carpetas (las carpetas se leen sin entrar en subcarpetas).
    fn agregar(&mut self, rutas: Vec<PathBuf>, ctx: &egui::Context) {
        let mut nuevas = Vec::new();
        for ruta in rutas {
            if ruta.is_dir() {
                if let Ok(entradas) = std::fs::read_dir(&ruta) {
                    let mut archivos: Vec<PathBuf> = entradas
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| p.is_file() && es_jpeg(p))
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
            let estado = if es_jpeg(&ruta) {
                trabajo.push((id, ruta.clone()));
                Estado::Analizando
            } else {
                Estado::Error("Solo se aceptan fotos JPG".into())
            };
            let nombre = ruta
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.fotos.push(Foto { id, ruta, nombre, estado });
        }
        self.lanzar(trabajo, Trabajo::Analizar, ctx);
    }

    /// Procesa las fotos en otro hilo para que la ventana no se congele.
    fn lanzar(&self, lista: Vec<(u64, PathBuf)>, trabajo: Trabajo, ctx: &egui::Context) {
        if lista.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            for (id, ruta) in lista {
                let estado = match trabajo {
                    Trabajo::Analizar => match limpieza::analizar_archivo(&ruta) {
                        Ok(a) if a.tiene_marca() => Estado::ConMarca(a),
                        Ok(_) => Estado::Limpia,
                        Err(e) => Estado::Error(e.to_string()),
                    },
                    Trabajo::Limpiar(destino) => match limpieza::limpiar_archivo(&ruta, destino) {
                        Ok((_, ruta)) => Estado::Limpiada { ruta },
                        Err(e) => Estado::Error(e.to_string()),
                    },
                };
                if tx.send((id, estado)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    fn limpiar_marcadas(&mut self, ctx: &egui::Context) {
        let mut lista = Vec::new();
        for foto in &mut self.fotos {
            if matches!(foto.estado, Estado::ConMarca(_)) {
                lista.push((foto.id, foto.ruta.clone()));
                foto.estado = Estado::Limpiando;
            }
        }
        self.lanzar(lista, Trabajo::Limpiar(self.destino), ctx);
    }

    fn contar(&self, f: impl Fn(&Estado) -> bool) -> usize {
        self.fotos.iter().filter(|x| f(&x.estado)).count()
    }

    fn ocupado(&self) -> bool {
        self.contar(|e| matches!(e, Estado::Analizando | Estado::Limpiando)) > 0
    }

    fn recibir_resultados(&mut self) {
        while let Ok((id, estado)) = self.rx.try_recv() {
            if let Estado::Limpiada { ruta } = &estado
                && self.destino == Destino::Subcarpeta
            {
                self.ultima_carpeta = ruta.parent().map(Path::to_path_buf);
            }
            if let Some(foto) = self.fotos.iter_mut().find(|f| f.id == id) {
                foto.estado = estado;
            }
        }
    }

    fn elegir_fotos(&mut self, ctx: &egui::Context) {
        if let Some(rutas) = rfd::FileDialog::new()
            .add_filter("Fotos JPG", &["jpg", "jpeg", "JPG", "JPEG"])
            .pick_files()
        {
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
        let p = paleta(ui);
        ui.horizontal(|ui| {
            marca(ui, p, 3, vec2(4.0, 16.0));
            ui.add_space(2.0);
            ui.label(RichText::new("Tigrito").size(17.0).strong().color(p.texto));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                boton_tema(ui, p);
                if boton_fantasma(ui, p, "Agregar carpeta").clicked() {
                    self.elegir_carpeta(ui.ctx());
                }
                if boton_fantasma(ui, p, "Agregar fotos").clicked() {
                    self.elegir_fotos(ui.ctx());
                }
            });
        });
    }

    fn vacio(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 110.0).max(20.0));
            marca(ui, p, 5, vec2(9.0, 46.0));
            ui.add_space(22.0);
            ui.label(RichText::new("Suelta tus fotos aquí").size(26.0).color(p.texto));
            ui.add_space(6.0);
            ui.label(
                RichText::new("O usa «Agregar fotos» o «Agregar carpeta». Solo JPG.")
                    .size(14.0)
                    .color(p.suave),
            );
            ui.add_space(26.0);
            ui.label(
                RichText::new(
                    "Tigrito quita las Content Credentials (C2PA) y la marca de IA\n\
                     que Instagram usa para la etiqueta «Información de IA».\n\
                     La imagen no se recomprime.",
                )
                .size(12.5)
                .color(p.tenue),
            );
        });
    }

    /// Titular grande, explicación y la barra de rayas (una raya por foto).
    fn resumen(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let total = self.fotos.len();
        let analizando = self.contar(|e| matches!(e, Estado::Analizando));
        let limpiando = self.contar(|e| matches!(e, Estado::Limpiando));
        let con_marca = self.contar(|e| matches!(e, Estado::ConMarca(_)));
        let limpiadas = self.contar(|e| matches!(e, Estado::Limpiada { .. }));
        let errores = self.contar(|e| matches!(e, Estado::Error(_)));

        let (titulo, mut detalle) = if analizando > 0 {
            (
                format!("Revisando {}…", fotos(total)),
                "Buscando Content Credentials y marcas de IA en los metadatos.".to_string(),
            )
        } else if limpiando > 0 {
            (
                format!("Quitando la marca de {}…", fotos(limpiando)),
                "La imagen se copia byte a byte, sin recomprimir.".to_string(),
            )
        } else if con_marca > 0 {
            let verbo = if con_marca == 1 { "tiene" } else { "tienen" };
            (
                format!("{con_marca} de {} {verbo} marca de IA", fotos(total)),
                "Instagram les pondría la etiqueta «Información de IA». \
                 Tigrito quita la marca sin tocar la imagen."
                    .to_string(),
            )
        } else if limpiadas > 0 {
            let donde = match self.destino {
                Destino::Subcarpeta => format!("Guardadas en la subcarpeta «{NOMBRE_SUBCARPETA}»."),
                Destino::Sobrescribir => "Se reemplazaron los originales.".to_string(),
            };
            (format!("Listo: {} sin marca de IA", fotos(limpiadas)), donde)
        } else if errores == total {
            ("No se pudo leer ninguna foto".to_string(), String::new())
        } else {
            (
                "Ninguna foto tiene marca de IA".to_string(),
                "Puedes subirlas tal cual.".to_string(),
            )
        };
        if errores > 0 && errores < total {
            detalle.push_str(&format!("  ·  {} no se pudieron leer.", fotos(errores)));
        }

        ui.add_space(10.0);
        ui.label(RichText::new(titulo).size(27.0).color(p.texto));
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(detalle).size(13.5).color(p.suave));
            if limpiadas > 0
                && con_marca == 0
                && limpiando == 0
                && let Some(carpeta) = self.ultima_carpeta.clone()
                && ui.link(RichText::new("Abrir carpeta").size(13.5)).clicked()
            {
                let _ = std::process::Command::new("explorer").arg(&carpeta).spawn();
            }
        });
        ui.add_space(18.0);
        self.rayas(ui, p);
    }

    /// Una raya inclinada por foto: naranja si tiene marca, verde al limpiarla.
    fn rayas(&self, ui: &mut egui::Ui, p: &Paleta) {
        let n = self.fotos.len().max(1);
        let (rect, respuesta) =
            ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
        let separacion = if n > 60 { 1.0 } else { 3.0 };
        let inclinacion = 5.0;
        // La inclinación se descuenta para que la última raya no se salga del borde.
        let ancho = ((rect.width() - inclinacion - separacion * (n as f32 - 1.0)) / n as f32).max(0.5);
        let tiempo = ui.input(|i| i.time) as f32;
        let mut animando = false;

        for (i, foto) in self.fotos.iter().enumerate() {
            let x = rect.left() + i as f32 * (ancho + separacion);
            // Transición suave de naranja a verde al limpiar.
            let hecho = ui.ctx().animate_value_with_time(
                egui::Id::unique(("raya", foto.id)),
                if matches!(foto.estado, Estado::Limpiada { .. }) { 1.0 } else { 0.0 },
                0.6,
            );
            let latido = 0.55 + 0.45 * (tiempo * 4.0 - i as f32 * 0.35).sin();
            let color = match foto.estado {
                Estado::Analizando => {
                    animando = true;
                    p.tenue.gamma_multiply(latido)
                }
                Estado::Limpiando => {
                    animando = true;
                    p.acento.gamma_multiply(latido)
                }
                Estado::Limpia => p.linea,
                Estado::ConMarca(_) => p.acento,
                Estado::Limpiada { .. } => p.acento.lerp_to_gamma(p.ok, hecho),
                Estado::Error(_) => p.error,
            };
            raya(ui.painter(), Rect::from_min_size(Pos2::new(x, rect.top()), vec2(ancho, rect.height())), inclinacion, color);
        }
        if animando {
            ui.ctx().request_repaint();
        }

        if let Some(pos) = respuesta.hover_pos() {
            let i = ((pos.x - rect.left()) / (ancho + separacion)) as usize;
            if let Some(foto) = self.fotos.get(i) {
                respuesta.on_hover_text_at_pointer(&foto.nombre);
            }
        }
    }

    fn lista(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(fotos(self.fotos.len())).size(12.5).color(p.tenue));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Mismo hueco que el botón ✕ de las filas, para alinear con la columna de estado.
                ui.add_space(28.0);
                let ocupado = self.ocupado();
                let vaciar = ui.add_enabled(
                    !ocupado,
                    egui::Button::new(RichText::new("Vaciar lista").size(12.5).color(p.tenue))
                        .frame(false),
                );
                if vaciar.clicked() {
                    self.fotos.clear();
                    self.ultima_carpeta = None;
                }
            });
        });
        ui.add_space(2.0);

        let mut quitar = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for foto in &self.fotos {
                if fila(ui, p, foto) {
                    quitar = Some(foto.id);
                }
            }
        });
        if let Some(id) = quitar {
            self.fotos.retain(|f| f.id != id);
        }
    }

    fn pie(&mut self, ui: &mut egui::Ui) {
        let p = paleta(ui);
        let con_marca = self.contar(|e| matches!(e, Estado::ConMarca(_)));
        let ocupado = self.ocupado();

        ui.horizontal(|ui| {
            let valor = match self.destino {
                Destino::Subcarpeta => format!("subcarpeta «{NOMBRE_SUBCARPETA}»"),
                Destino::Sobrescribir => "reemplazar originales".to_string(),
            };
            ui.label(RichText::new("Guardar en").size(13.0).color(p.tenue));
            ui.menu_button(RichText::new(format!("{valor}  ▾")).size(13.0).color(p.texto), |ui| {
                ui.set_min_width(260.0);
                opcion_menu(
                    ui,
                    p,
                    &mut self.destino,
                    Destino::Subcarpeta,
                    &format!("Subcarpeta «{NOMBRE_SUBCARPETA}»"),
                    "Los originales no se tocan",
                );
                opcion_menu(
                    ui,
                    p,
                    &mut self.destino,
                    Destino::Sobrescribir,
                    "Reemplazar originales",
                    "Se sobrescriben las fotos",
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let activo = con_marca > 0 && !ocupado;
                let texto = if ocupado {
                    "Trabajando…".to_string()
                } else if con_marca > 0 {
                    format!("Quitar marca de {}", fotos(con_marca))
                } else {
                    "Nada que quitar".to_string()
                };
                let boton = egui::Button::new(
                    RichText::new(texto)
                        .size(14.5)
                        .color(if activo { Color32::WHITE } else { p.tenue }),
                )
                .fill(if activo { p.acento } else { p.superficie })
                .corner_radius(CornerRadius::same(10))
                .min_size(vec2(210.0, 42.0));
                if ui.add_enabled(activo, boton).clicked() {
                    self.limpiar_marcadas(ui.ctx());
                }
            });
        });
    }
}

// ---------------------------------------------------------------------------
// Piezas de interfaz
// ---------------------------------------------------------------------------

/// Paralelogramo inclinado: la "raya de tigre" de la marca.
fn raya(pintor: &egui::Painter, r: Rect, inclinacion: f32, color: Color32) {
    pintor.add(Shape::convex_polygon(
        vec![
            Pos2::new(r.left() + inclinacion, r.top()),
            Pos2::new(r.right() + inclinacion, r.top()),
            Pos2::new(r.right(), r.bottom()),
            Pos2::new(r.left(), r.bottom()),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Logotipo: unas cuantas rayas naranjas inclinadas.
fn marca(ui: &mut egui::Ui, p: &Paleta, cantidad: usize, tam: egui::Vec2) {
    let separacion = tam.x * 0.9;
    let inclinacion = tam.y * 0.3;
    let ancho = cantidad as f32 * tam.x + (cantidad as f32 - 1.0) * separacion + inclinacion;
    let (rect, _) = ui.allocate_exact_size(vec2(ancho, tam.y), Sense::hover());
    for i in 0..cantidad {
        let x = rect.left() + i as f32 * (tam.x + separacion);
        let alfa = 1.0 - i as f32 * (0.55 / cantidad as f32);
        raya(
            ui.painter(),
            Rect::from_min_size(Pos2::new(x, rect.top()), tam),
            inclinacion,
            p.acento.gamma_multiply(alfa),
        );
    }
}

fn boton_fantasma(ui: &mut egui::Ui, p: &Paleta, texto: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(texto).size(13.5).color(p.suave)).frame(false))
}

/// Botón redondo para cambiar de tema, con un sol o una luna dibujados.
fn boton_tema(ui: &mut egui::Ui, p: &Paleta) {
    let oscuro = ui.visuals().dark_mode;
    let (rect, respuesta) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let respuesta = respuesta
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if oscuro { "Modo claro" } else { "Modo oscuro" });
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

/// Fila de una foto. Devuelve `true` si se pulsó "quitar de la lista".
fn fila(ui: &mut egui::Ui, p: &Paleta, foto: &Foto) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    // Sin fondo al pasar el ratón: solo se aclara el nombre y aparece el ✕.
    let encima = ui.rect_contains_pointer(rect);

    let (punto, estado, color_estado, ayuda): (Option<Color32>, String, Color32, Option<String>) =
        match &foto.estado {
            Estado::Analizando => (None, "revisando…".into(), p.tenue, None),
            Estado::Limpia => (None, "sin marca".into(), p.tenue, None),
            Estado::ConMarca(a) => (Some(p.acento), a.descripcion(), p.acento, None),
            Estado::Limpiando => (Some(p.acento), "quitando…".into(), p.suave, None),
            Estado::Limpiada { ruta } => (
                Some(p.ok),
                "marca quitada".into(),
                p.ok,
                Some(format!("Guardada en {}", ruta.display())),
            ),
            Estado::Error(e) => (Some(p.error), "no se pudo leer".into(), p.error, Some(e.clone())),
        };
    let color_nombre = match foto.estado {
        Estado::Limpia | Estado::Analizando if !encima => p.suave,
        _ => p.texto,
    };

    let mut quitar = false;
    let mut hijo = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    hijo.allocate_ui_with_layout(vec2(20.0, rect.height()), Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
        let ocupada = matches!(foto.estado, Estado::Analizando | Estado::Limpiando);
        if encima && !ocupada {
            let boton = ui
                .add(egui::Button::new(RichText::new("✕").size(12.0).color(p.tenue)).frame(false))
                .on_hover_text("Quitar de la lista");
            quitar = boton.clicked();
        }
    });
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
        ui.add(egui::Label::new(RichText::new(&foto.nombre).size(13.5).color(color_nombre)).truncate())
            .on_hover_text(foto.ruta.display().to_string());
    });
    quitar
}

/// Opción del menú "Guardar en", con título y una línea de explicación.
fn opcion_menu(
    ui: &mut egui::Ui,
    p: &Paleta,
    actual: &mut Destino,
    valor: Destino,
    titulo: &str,
    explicacion: &str,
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
                            ui.label(RichText::new(titulo).size(13.5).color(p.texto));
                            ui.label(RichText::new(explicacion).size(12.0).color(p.tenue));
                        });
                    });
                });
        })
        .response;
    if respuesta.clicked() {
        *actual = valor;
        ui.close();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.recibir_resultados();

        let ctx = ui.ctx().clone();
        let soltados: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !soltados.is_empty() {
            self.agregar(soltados, &ctx);
        }
        let arrastrando = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let p = paleta(ui);
        let margen = |arriba, abajo| Margin { left: 28, right: 28, top: arriba, bottom: abajo };

        egui::Panel::top("cabecera")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(18, 6)))
            .show(ui, |ui| self.cabecera(ui));

        if self.fotos.is_empty() {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(0, 0)))
                .show(ui, |ui| self.vacio(ui));
        } else {
            egui::Panel::bottom("pie")
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(14, 20)))
                .show(ui, |ui| self.pie(ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(4, 0)))
                .show(ui, |ui| {
                    self.resumen(ui);
                    self.lista(ui);
                });
        }

        if arrastrando {
            let pantalla = ctx.content_rect();
            let pintor = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("soltar"),
            ));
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
                "Suelta para revisar",
                egui::FontId::proportional(26.0),
                p.texto,
            );
        }
    }
}
