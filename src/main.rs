// Sin ventana de consola en Windows (solo en compilación release).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod limpieza;

use eframe::egui;
use limpieza::{Analisis, Destino, NOMBRE_SUBCARPETA};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const VERDE: egui::Color32 = egui::Color32::from_rgb(70, 170, 90);
const NARANJA: egui::Color32 = egui::Color32::from_rgb(230, 140, 40);
const ROJO: egui::Color32 = egui::Color32::from_rgb(220, 70, 70);

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tigrito · Limpiar marca de IA")
            .with_inner_size([760.0, 560.0])
            .with_min_inner_size([520.0, 380.0])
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
            let mut app = App::default();
            app.agregar(iniciales, &cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

#[derive(Debug, Clone)]
enum Estado {
    Analizando,
    Limpia,
    ConMarca(Analisis),
    Limpiando,
    Limpiada { quitado: Analisis, ruta: PathBuf },
    Error(String),
}

struct Foto {
    id: u64,
    ruta: PathBuf,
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
                Estado::Error("solo se aceptan fotos JPG".into())
            };
            self.fotos.push(Foto { id, ruta, estado });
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
                        Ok((quitado, ruta)) => Estado::Limpiada { quitado, ruta },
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

    fn ocupado(&self) -> bool {
        self.fotos
            .iter()
            .any(|f| matches!(f.estado, Estado::Analizando | Estado::Limpiando))
    }

    fn recibir_resultados(&mut self) {
        while let Ok((id, estado)) = self.rx.try_recv() {
            if let Estado::Limpiada { ruta, .. } = &estado
                && self.destino == Destino::Subcarpeta {
                    self.ultima_carpeta = ruta.parent().map(Path::to_path_buf);
                }
            if let Some(foto) = self.fotos.iter_mut().find(|f| f.id == id) {
                foto.estado = estado;
            }
        }
    }

    fn cabecera(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("Tigrito");
        ui.label(
            "Quita las Content Credentials (C2PA) y la marca de IA del XMP de tus fotos JPG, \
             para que Instagram no las etiquete como hechas con IA. La imagen no se toca: \
             no se recomprime ni pierde calidad.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Agregar fotos…").clicked()
                && let Some(rutas) = rfd::FileDialog::new()
                    .add_filter("Fotos JPG", &["jpg", "jpeg", "JPG", "JPEG"])
                    .pick_files()
                {
                    self.agregar(rutas, ui.ctx());
                }
            if ui.button("Agregar carpeta…").clicked()
                && let Some(carpeta) = rfd::FileDialog::new().pick_folder() {
                    self.agregar(vec![carpeta], ui.ctx());
                }
            let vaciar = ui.add_enabled(
                !self.fotos.is_empty() && !self.ocupado(),
                egui::Button::new("Vaciar lista"),
            );
            if vaciar.clicked() {
                self.fotos.clear();
                self.ultima_carpeta = None;
            }
        });
        ui.add_space(8.0);
    }

    fn pie(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let con_marca = self
            .fotos
            .iter()
            .filter(|f| matches!(f.estado, Estado::ConMarca(_)))
            .count();
        let limpias = self
            .fotos
            .iter()
            .filter(|f| matches!(f.estado, Estado::Limpia | Estado::Limpiada { .. }))
            .count();
        let errores = self
            .fotos
            .iter()
            .filter(|f| matches!(f.estado, Estado::Error(_)))
            .count();

        ui.horizontal(|ui| {
            ui.label("Guardar las fotos limpias:");
            ui.radio_value(
                &mut self.destino,
                Destino::Subcarpeta,
                format!("en una subcarpeta «{NOMBRE_SUBCARPETA}»"),
            );
            ui.radio_value(&mut self.destino, Destino::Sobrescribir, "reemplazando los originales");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let texto = egui::RichText::new(format!("Quitar marcas de IA ({con_marca})")).strong();
            let boton = ui.add_enabled(
                con_marca > 0 && !self.ocupado(),
                egui::Button::new(texto).min_size(egui::vec2(200.0, 32.0)),
            );
            if boton.clicked() {
                self.limpiar_marcadas(ui.ctx());
            }
            if self.ocupado() {
                ui.spinner();
            }
            let mut resumen = format!(
                "{} fotos · {} con marca de IA · {} limpias",
                self.fotos.len(),
                con_marca,
                limpias
            );
            if errores > 0 {
                resumen.push_str(&format!(" · {errores} con error"));
            }
            ui.label(resumen);
        });
        if let Some(carpeta) = self.ultima_carpeta.clone()
            && ui.link(format!("Abrir la carpeta «{NOMBRE_SUBCARPETA}»")).clicked() {
                let _ = std::process::Command::new("explorer").arg(&carpeta).spawn();
            }
        ui.add_space(8.0);
    }

    fn lista(&self, ui: &mut egui::Ui) {
        if self.fotos.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Arrastra aquí tus fotos o carpetas")
                        .size(20.0)
                        .weak(),
                );
            });
            return;
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("fotos")
                .num_columns(2)
                .striped(true)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("Foto");
                    ui.strong("Estado");
                    ui.end_row();
                    for foto in &self.fotos {
                        let nombre = foto
                            .ruta
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        ui.label(nombre).on_hover_text(foto.ruta.display().to_string());
                        match &foto.estado {
                            Estado::Analizando => ui.weak("Revisando…"),
                            Estado::Limpiando => ui.weak("Quitando marcas…"),
                            Estado::Limpia => ui.colored_label(VERDE, "Limpia, sin marca de IA"),
                            Estado::ConMarca(a) => ui.colored_label(
                                NARANJA,
                                format!("Tiene marca de IA: {}", a.descripcion()),
                            ),
                            Estado::Limpiada { quitado, ruta } => ui
                                .colored_label(VERDE, format!("Limpiada: se quitó {}", quitado.descripcion()))
                                .on_hover_text(format!("Guardada en {}", ruta.display())),
                            Estado::Error(e) => ui.colored_label(ROJO, format!("Error: {e}")),
                        };
                        ui.end_row();
                    }
                });
        });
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

        egui::Panel::top("cabecera").show(ui, |ui| self.cabecera(ui));
        egui::Panel::bottom("pie").show(ui, |ui| self.pie(ui));
        egui::CentralPanel::default().show(ui, |ui| self.lista(ui));

        if arrastrando {
            let pantalla = ctx.content_rect();
            let pintor = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("soltar"),
            ));
            pintor.rect_filled(pantalla, 0.0, egui::Color32::from_black_alpha(180));
            pintor.text(
                pantalla.center(),
                egui::Align2::CENTER_CENTER,
                "Suelta las fotos aquí",
                egui::FontId::proportional(28.0),
                egui::Color32::WHITE,
            );
        }
    }
}
