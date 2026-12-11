// Sin ventana de consola en Windows (solo en compilación release).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizacion;
mod limpieza;
mod textos;
mod vista;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
    Theme, UiBuilder, Visuals, vec2,
};
use limpieza::{Analisis, Destino, EXTENSIONES, Opciones};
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
    suave: Color32::from_rgb(160, 160, 168),
    tenue: Color32::from_rgb(100, 100, 108),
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
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Tigrito")
        .with_inner_size([900.0, 620.0])
        .with_min_inner_size([600.0, 460.0])
        .with_drag_and_drop(true);
    if let Ok(icono) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono-256.png")) {
        viewport = viewport.with_icon(icono);
    }
    let opciones = eframe::NativeOptions { viewport, ..Default::default() };

    // Fotos o carpetas recibidas al abrir: "Abrir con", arrastrar sobre el
    // ejecutable o desde la línea de comandos.
    let iniciales: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    eframe::run_native(
        "Tigrito",
        opciones,
        Box::new(|cc| {
            // El tema elegido se recuerda entre sesiones; la primera vez se
            // sigue el del sistema.
            aplicar_temas(&cc.egui_ctx);
            let mut app = App::new(Idioma::del_sistema().textos(), &cc.egui_ctx);
            if let Some(s) = cc.storage {
                app.destino = match s.get_string("destino").as_deref() {
                    Some("reemplazar") => Destino::Sobrescribir,
                    _ => Destino::Subcarpeta,
                };
                app.privacidad = s.get_string("privacidad").as_deref() == Some("1");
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
    Analizada(Analisis),
    Limpiando,
    Limpiada { antes: Analisis, ruta: PathBuf },
    Error(String),
}

struct Foto {
    id: u64,
    ruta: PathBuf,
    nombre: String,
    bytes: u64,
    estado: Estado,
}

enum Trabajo {
    Analizar,
    Limpiar(Destino, Opciones),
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
    privacidad: bool,
    tx: Sender<(u64, Estado)>,
    rx: Receiver<(u64, Estado)>,
    /// Última carpeta donde se guardaron fotos (modo subcarpeta).
    ultima_carpeta: Option<PathBuf>,
    /// Foto abierta en el panel de detalles.
    seleccion: Option<u64>,
    vistas: HashMap<u64, Vista>,
    tx_vista: Sender<(u64, Option<vista::Miniatura>)>,
    rx_vista: Receiver<(u64, Option<vista::Miniatura>)>,
    nueva: Option<actualizacion::Nueva>,
    rx_nueva: Receiver<Option<actualizacion::Nueva>>,
}

fn es_soportada(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONES.iter().any(|x| e.eq_ignore_ascii_case(x)))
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
        // Aviso de versión nueva, en segundo plano.
        let c = ctx.clone();
        thread::spawn(move || {
            let _ = tx_nueva.send(actualizacion::buscar());
            c.request_repaint();
        });
        Self {
            t,
            fotos: Vec::new(),
            siguiente_id: 0,
            destino: Destino::Subcarpeta,
            privacidad: false,
            tx,
            rx,
            ultima_carpeta: None,
            seleccion: None,
            vistas: HashMap::new(),
            tx_vista,
            rx_vista,
            nueva: None,
            rx_nueva,
        }
    }

    fn opciones(&self) -> Opciones {
        Opciones { privacidad: self.privacidad }
    }

    /// ¿Esta foto tiene algo que quitar con las opciones actuales?
    fn pendiente(&self, e: &Estado) -> bool {
        matches!(e, Estado::Analizada(a) if a.necesita_limpieza(self.opciones()))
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
                let estado = match trabajo {
                    Trabajo::Analizar => match limpieza::analizar_archivo(&ruta) {
                        Ok(a) => Estado::Analizada(a),
                        Err(e) => Estado::Error(t.error(&e)),
                    },
                    Trabajo::Limpiar(destino, opciones) => {
                        match limpieza::limpiar_archivo(&ruta, destino, t.subcarpeta, opciones) {
                            Ok((antes, ruta)) => Estado::Limpiada { antes, ruta },
                            Err(e) => Estado::Error(t.error(&e)),
                        }
                    }
                };
                if tx.send((id, estado)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    fn limpiar_pendientes(&mut self, ctx: &egui::Context) {
        let opciones = self.opciones();
        let mut lista = Vec::new();
        for foto in &mut self.fotos {
            if matches!(&foto.estado, Estado::Analizada(a) if a.necesita_limpieza(opciones)) {
                lista.push((foto.id, foto.ruta.clone()));
                foto.estado = Estado::Limpiando;
            }
        }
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
            if let Some(foto) = self.fotos.iter_mut().find(|f| f.id == id) {
                if matches!(estado, Estado::Limpiada { .. }) {
                    foto.bytes = std::fs::metadata(&foto.ruta).map(|m| m.len()).unwrap_or(foto.bytes);
                }
                foto.estado = estado;
            }
        }
        while let Ok((id, miniatura)) = self.rx_vista.try_recv() {
            let vista = match miniatura {
                Some(m) => Vista::Lista {
                    textura: ctx.load_texture(format!("vista-{id}"), m.imagen, Default::default()),
                    ancho: m.ancho,
                    alto: m.alto,
                },
                None => Vista::Sin,
            };
            self.vistas.insert(id, vista);
        }
        if let Ok(nueva) = self.rx_nueva.try_recv() {
            self.nueva = nueva;
        }
    }

    fn seleccionar(&mut self, id: u64, ctx: &egui::Context) {
        self.seleccion = Some(id);
        if self.vistas.contains_key(&id) {
            return;
        }
        let Some(foto) = self.fotos.iter().find(|f| f.id == id) else { return };
        self.vistas.insert(id, Vista::Cargando);
        let (ruta, tx, ctx) = (foto.ruta.clone(), self.tx_vista.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = tx.send((id, vista::miniatura(&ruta, 640)));
            ctx.request_repaint();
        });
    }

    fn quitar(&mut self, id: u64) {
        self.fotos.retain(|f| f.id != id);
        self.vistas.remove(&id);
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
        ui.horizontal(|ui| {
            marca(ui, p, 3, vec2(4.0, 16.0));
            ui.add_space(2.0);
            ui.label(RichText::new("Tigrito").size(17.0).strong().color(p.texto));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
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
            marca(ui, p, 5, vec2(9.0, 46.0));
            ui.add_space(22.0);
            ui.label(RichText::new(t.vacio_titulo).size(26.0).color(p.texto));
            ui.add_space(6.0);
            ui.label(RichText::new(t.vacio_ayuda).size(14.0).color(p.suave));
            ui.add_space(26.0);
            ui.label(RichText::new(t.vacio_explicacion).size(12.5).color(p.tenue));
        });
    }

    /// Titular grande, explicación y la barra de rayas (una raya por foto).
    fn resumen(&mut self, ui: &mut egui::Ui) {
        let (p, t) = (paleta(ui), self.t);
        let total = self.fotos.len();
        let analizando = self.contar(|e| matches!(e, Estado::Analizando));
        let limpiando = self.contar(|e| matches!(e, Estado::Limpiando));
        let con_marca = self.contar(|e| matches!(e, Estado::Analizada(a) if a.tiene_marca()));
        let con_privados = if self.privacidad {
            self.contar(|e| matches!(e, Estado::Analizada(a) if a.privados.alguno()))
        } else {
            0
        };
        let pendientes = self.contar(|e| self.pendiente(e));
        let limpiadas = self.contar(|e| matches!(e, Estado::Limpiada { .. }));
        let errores = self.contar(|e| matches!(e, Estado::Error(_)));

        let (titulo, mut detalle) = if analizando > 0 {
            (t.revisando(total), t.revisando_detalle.to_string())
        } else if limpiando > 0 {
            (t.quitando(limpiando), t.limpiando_detalle.to_string())
        } else if con_marca > 0 {
            let mut d = t.con_marca_detalle.to_string();
            if con_privados > 0 {
                d.push_str(&t.mas_privados(con_privados));
            }
            (t.con_marca(con_marca, total), d)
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
        ui.add(egui::Label::new(RichText::new(titulo).size(27.0).color(p.texto)).truncate());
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
        ui.add_space(18.0);
        self.rayas(ui, p);
    }

    /// Una raya inclinada por foto: naranja si hay algo que quitar, verde al limpiarla.
    fn rayas(&self, ui: &mut egui::Ui, p: &Paleta) {
        let n = self.fotos.len().max(1);
        let (rect, respuesta) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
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
            let color = match &foto.estado {
                Estado::Analizando => {
                    animando = true;
                    p.tenue.gamma_multiply(latido)
                }
                Estado::Limpiando => {
                    animando = true;
                    p.acento.gamma_multiply(latido)
                }
                e @ Estado::Analizada(_) if self.pendiente(e) => p.acento,
                Estado::Analizada(_) => p.linea,
                Estado::Limpiada { .. } => p.acento.lerp_to_gamma(p.ok, hecho),
                Estado::Error(_) => p.error,
            };
            let r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(ancho, rect.height()));
            raya(ui.painter(), r, inclinacion, color);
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
        let (p, t) = (paleta(ui), self.t);
        ui.add_space(24.0);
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
                if let Some(a) = fila(ui, p, t, foto, pendiente, elegida) {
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
                        );
                        opcion_menu(
                            ui,
                            p,
                            &mut self.destino,
                            Destino::Sobrescribir,
                            t.opcion_reemplazar,
                            t.opcion_reemplazar_ayuda,
                        );
                    });
                });
                ui.add_space(2.0);
                interruptor(ui, p, &mut self.privacidad, t.privacidad, t.privacidad_ayuda);
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let activo = pendientes > 0 && !ocupado;
                let texto = if ocupado {
                    t.trabajando.to_string()
                } else if pendientes > 0 {
                    t.boton(pendientes, self.privacidad)
                } else {
                    t.nada_que_quitar.to_string()
                };
                let boton = egui::Button::new(
                    RichText::new(texto).size(14.5).color(if activo { Color32::WHITE } else { p.tenue }),
                )
                .fill(if activo { p.acento } else { p.superficie })
                .corner_radius(CornerRadius::same(10))
                .min_size(vec2(210.0, 42.0));
                if ui.add_enabled(activo, boton).clicked() {
                    self.limpiar_pendientes(ui.ctx());
                }
            });
        });
    }

    /// Panel lateral con la vista previa y lo que se encontró en la foto.
    fn detalles(&mut self, ui: &mut egui::Ui, id: u64) {
        let (p, t) = (paleta(ui), self.t);
        let Some(foto) = self.fotos.iter().find(|f| f.id == id) else { return };
        let mut cerrar = false;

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
                    ui.add(egui::Label::new(RichText::new(&foto.nombre).size(14.5).color(p.texto)).truncate());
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
                Estado::Analizada(a) => Some(a),
                Estado::Limpiada { antes, .. } => Some(antes),
                _ => None,
            };
            let limpiada = matches!(foto.estado, Estado::Limpiada { .. });

            if let Estado::Error(e) = &foto.estado {
                ui.label(RichText::new(e).size(13.0).color(p.error));
                ui.add_space(10.0);
            }

            if let Some(a) = analisis {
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
                }
                ui.add_space(14.0);

                // Datos privados
                let quitados = limpiada && self.privacidad && a.privados.alguno();
                seccion(ui, p, t.seccion_privados, quitados);
                let si_no = |v: bool| if v { t.si } else { t.no };
                par(ui, p, t.ubicacion_gps, si_no(a.privados.gps));
                par(ui, p, t.numero_serie, si_no(a.privados.serie));
                par(ui, p, t.autor, si_no(a.privados.autor));
                if a.privados.alguno() && !self.privacidad && !limpiada {
                    ui.add_space(2.0);
                    ui.label(RichText::new(t.privados_nota).size(12.0).color(p.tenue));
                }
                ui.add_space(14.0);

                // Foto
                seccion(ui, p, t.seccion_foto, false);
                let mut formato = format!("{} · {}", a.formato.nombre(), t.tamano_archivo(foto.bytes));
                if let Some((w, h)) = dimensiones {
                    formato.push_str(&format!(" · {w} × {h}"));
                }
                par(ui, p, t.formato, &formato);
                if let Some(c) = &a.info.camara {
                    par(ui, p, t.camara, c);
                }
                if let Some(o) = &a.info.objetivo {
                    par(ui, p, t.objetivo, o);
                }
                if let Some(f) = &a.info.fecha {
                    par(ui, p, t.fecha, f);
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

/// Interruptor de encendido/apagado con texto.
fn interruptor(ui: &mut egui::Ui, p: &Paleta, valor: &mut bool, texto: &str, ayuda: &str) {
    let respuesta = ui
        .scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(28.0, 16.0), Sense::hover());
                let t = ui.ctx().animate_bool(ui.scope_id().with("interruptor"), *valor);
                let fondo = p.linea.lerp_to_gamma(p.acento, t);
                ui.painter().rect_filled(r, CornerRadius::same(8), fondo);
                let x = egui::lerp(r.left() + 8.0..=r.right() - 8.0, t);
                ui.painter().circle_filled(Pos2::new(x, r.center().y), 6.0, Color32::WHITE);
                ui.label(RichText::new(texto).size(13.0).color(if *valor { p.texto } else { p.suave }));
            });
        })
        .response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(ayuda);
    if respuesta.clicked() {
        *valor = !*valor;
    }
}

enum AccionFila {
    Seleccionar,
    Quitar,
}

/// Fila de una foto.
fn fila(ui: &mut egui::Ui, p: &Paleta, t: &Textos, foto: &Foto, pendiente: bool, elegida: bool) -> Option<AccionFila> {
    let (rect, respuesta) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    // Sin fondo al pasar el ratón: solo se aclara el nombre y aparece el ✕.
    let encima = ui.rect_contains_pointer(rect);

    let (punto, estado, color_estado, ayuda): (Option<Color32>, String, Color32, Option<String>) =
        match &foto.estado {
            Estado::Analizando => (None, t.estado_revisando.into(), p.tenue, None),
            Estado::Analizada(a) if pendiente => {
                let texto = if a.bloques_c2pa > 0 {
                    t.bloques_c2pa(a.bloques_c2pa)
                } else if a.xmp_ia {
                    t.marca_xmp.into()
                } else {
                    t.lista_privados(a.privados)
                };
                (Some(p.acento), texto, p.acento, None)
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
        ui.add(egui::Label::new(RichText::new(&foto.nombre).size(13.5).color(color_nombre)).truncate());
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
        ui.label(RichText::new(titulo).size(12.0).strong().color(p.tenue));
        if quitado {
            ui.label(RichText::new("✓").size(12.0).color(p.ok));
        }
    });
    ui.add_space(2.0);
}

fn texto_linea(ui: &mut egui::Ui, color: Color32, texto: &str) {
    ui.label(RichText::new(texto).size(13.0).color(color));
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
fn opcion_menu(ui: &mut egui::Ui, p: &Paleta, actual: &mut Destino, valor: Destino, titulo: &str, explicacion: &str) {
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
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let destino = match self.destino {
            Destino::Subcarpeta => "subcarpeta",
            Destino::Sobrescribir => "reemplazar",
        };
        storage.set_string("destino", destino.into());
        storage.set_string("privacidad", if self.privacidad { "1" } else { "0" }.into());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.recibir_resultados(&ctx);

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
            .frame(egui::Frame::new().fill(p.fondo).inner_margin(margen(28, 28, 18, 6)))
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
                    .exact_size(320.0)
                    .show_separator_line(false)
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
