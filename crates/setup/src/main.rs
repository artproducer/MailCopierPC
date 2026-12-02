#![windows_subsystem = "windows"]

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui;
use egui::{
    Color32, CornerRadius, Frame, Margin, ProgressBar, RichText, ScrollArea, Stroke, TextureHandle,
    Vec2, ViewportBuilder, ViewportCommand,
};
use flate2::read::GzDecoder;
use mailcopier_common::theme::{
    ACCENT_GREEN, BORDER_SUBTLE, ICON_PNG_BYTES, STATUS_ERR_BG, STATUS_ERR_FG, STATUS_INFO_BG,
    STATUS_OK_BG, STATUS_OK_FG, STATUS_WARN_BG, STATUS_WARN_FG, SURFACE_CARD, SURFACE_DARK,
    SURFACE_LOG, TEXT_MUTED, TEXT_PRIMARY, configure_app_theme, load_logo_texture, primary_button,
    secondary_button, window_icon_data,
};
use mailcopier_common::win::{
    create_shortcuts, get_install_dir, notify_shell, register_app_paths, register_mailto_candidate,
    register_uninstaller, start_installed_app, stop_running_mailcopier,
};
use mailcopier_common::{APP_NAME, APP_VERSION};

const MAILCOPIER_EXE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/MailCopier.exe.gz"));
const UNINSTALLER_EXE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Uninstaller.exe.gz"));
const ICON_ICO_BYTES: &[u8] = include_bytes!("../../../icon.ico");

#[derive(Clone, Copy)]
enum LogKind {
    Normal,
    Success,
    Error,
}

#[derive(Clone, Copy)]
enum BannerKind {
    Info,
    Success,
    Warning,
    Error,
}

enum WorkerMsg {
    Status { text: String, percent: f32 },
    Log { text: String, kind: LogKind },
    Finished { success: bool, message: String },
}

struct SetupApp {
    logo: Option<TextureHandle>,
    install_dir: String,
    status_text: String,
    progress: f32,
    banner_text: String,
    banner_kind: BannerKind,
    logs: Vec<(String, LogKind)>,
    is_installing: bool,
    install_succeeded: bool,
    rx: Option<Receiver<WorkerMsg>>,
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_app_theme(&cc.egui_ctx);
        let logo = load_logo_texture(&cc.egui_ctx, None);
        let install_dir = get_install_dir().to_string_lossy().into_owned();

        Self {
            logo,
            install_dir,
            status_text: "Listo para instalar.".to_owned(),
            progress: 0.0,
            banner_text: "Las sugerencias y el resultado se mostraran aqui.".to_owned(),
            banner_kind: BannerKind::Info,
            logs: Vec::new(),
            is_installing: false,
            install_succeeded: false,
            rx: None,
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        if self.is_installing {
            return;
        }

        self.is_installing = true;
        self.install_succeeded = false;
        self.progress = 0.0;
        self.banner_text = "Instalando. Espera a que termine el proceso.".to_owned();
        self.banner_kind = BannerKind::Info;
        self.logs.clear();
        self.logs.push((
            format!("Inicio de instalacion de {APP_NAME} {APP_VERSION}."),
            LogKind::Normal,
        ));

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let egui_ctx = ctx.clone();

        thread::spawn(move || {
            let send_status = |text: &str, percent: f32| {
                let _ = tx.send(WorkerMsg::Status {
                    text: text.to_owned(),
                    percent,
                });
                egui_ctx.request_repaint();
            };

            let send_log = |text: String, kind: LogKind| {
                let _ = tx.send(WorkerMsg::Log { text, kind });
                egui_ctx.request_repaint();
            };

            let run = || -> io::Result<()> {
                let install_dir = get_install_dir();
                let exe_path = install_dir.join("MailCopier.exe");
                let uninstall_path = install_dir.join("Uninstaller.exe");
                let ico_path = install_dir.join("icon.ico");
                let png_path = install_dir.join("icon.png");

                send_status("Cerrando version anterior...", 0.08);
                send_log(
                    "Cerrando cualquier instancia previa de MailCopier.".to_owned(),
                    LogKind::Normal,
                );
                stop_running_mailcopier();

                send_status("Creando directorio de instalacion...", 0.18);
                send_log(
                    format!("Directorio de instalacion: {}", install_dir.display()),
                    LogKind::Normal,
                );
                fs::create_dir_all(&install_dir)?;

                send_status("Extrayendo archivos...", 0.35);
                send_log(
                    "Copiando MailCopier.exe, Uninstaller.exe y los iconos.".to_owned(),
                    LogKind::Normal,
                );
                write_gzip_payload(MAILCOPIER_EXE_GZ, &exe_path)?;
                write_gzip_payload(UNINSTALLER_EXE_GZ, &uninstall_path)?;
                fs::write(&ico_path, ICON_ICO_BYTES)?;
                fs::write(&png_path, ICON_PNG_BYTES)?;

                send_status("Registrando la aplicacion...", 0.58);
                send_log(
                    "Registrando App Paths, Programas predeterminados y desinstalacion.".to_owned(),
                    LogKind::Normal,
                );
                register_app_paths(&exe_path, &install_dir)?;
                register_mailto_candidate(&exe_path)?;
                register_uninstaller(&uninstall_path, &exe_path, &install_dir)?;

                send_status("Creando accesos directos...", 0.74);
                send_log(
                    "Creando accesos directos en el menu Inicio.".to_owned(),
                    LogKind::Normal,
                );
                create_shortcuts(&exe_path, &uninstall_path)?;

                send_status("Notificando cambios a Windows...", 0.88);
                send_log(
                    "Actualizando asociaciones y cache del shell.".to_owned(),
                    LogKind::Normal,
                );
                notify_shell();

                send_status("Iniciando MailCopier...", 0.95);
                send_log(
                    "Lanzando la aplicacion instalada.".to_owned(),
                    LogKind::Normal,
                );
                start_installed_app(&exe_path, &install_dir)?;

                send_status("Instalacion completada.", 1.0);
                send_log(
                    "MailCopier se instalo correctamente.".to_owned(),
                    LogKind::Normal,
                );
                send_log(
                    "Sugerencia: si Windows pregunta como abrir enlaces mailto:, elige MailCopier."
                        .to_owned(),
                    LogKind::Success,
                );
                send_log("Ya puedes cerrar este setup.".to_owned(), LogKind::Success);
                Ok(())
            };

            match run() {
                Ok(()) => {
                    let _ = tx.send(WorkerMsg::Finished {
                        success: true,
                        message:
                            "Instalacion completada. Revisa las notas de abajo y luego cierra el setup."
                                .to_owned(),
                    });
                }
                Err(err) => {
                    send_log(
                        format!("Error durante la instalacion: {err}"),
                        LogKind::Error,
                    );
                    let _ = tx.send(WorkerMsg::Finished {
                        success: false,
                        message:
                            "La instalacion no termino bien. Revisa el detalle de abajo."
                                .to_owned(),
                    });
                }
            }
            egui_ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        let mut done = false;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    WorkerMsg::Status { text, percent } => {
                        self.status_text = text;
                        self.progress = percent.clamp(0.0, 1.0);
                    }
                    WorkerMsg::Log { text, kind } => {
                        self.logs.push((text, kind));
                    }
                    WorkerMsg::Finished { success, message } => {
                        self.is_installing = false;
                        self.install_succeeded = success;
                        self.banner_text = message;
                        self.banner_kind = if success {
                            BannerKind::Success
                        } else {
                            BannerKind::Error
                        };
                        done = true;
                    }
                }
            }
        }
        if done {
            self.rx = None;
        }
    }

    fn banner_colors(&self) -> (Color32, Color32) {
        match self.banner_kind {
            BannerKind::Info => (TEXT_MUTED, STATUS_INFO_BG),
            BannerKind::Success => (STATUS_OK_FG, STATUS_OK_BG),
            BannerKind::Warning => (STATUS_WARN_FG, STATUS_WARN_BG),
            BannerKind::Error => (STATUS_ERR_FG, STATUS_ERR_BG),
        }
    }
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker();

        if ctx.input(|i| i.viewport().close_requested()) && self.is_installing {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.banner_text =
                "La instalacion sigue en curso. Espera a que termine y luego cierra el setup."
                    .to_owned();
            self.banner_kind = BannerKind::Warning;
        }

        egui::Panel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(SURFACE_CARD)
                    .inner_margin(Margin::symmetric(22, 12))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE)),
            )
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_enabled = !self.is_installing;
                    if ui
                        .add_enabled(
                            close_enabled,
                            secondary_button("Cerrar setup").min_size(Vec2::new(136.0, 34.0)),
                        )
                        .clicked()
                    {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }

                    ui.add_space(10.0);

                    let install_enabled = !self.is_installing && !self.install_succeeded;
                    if ui
                        .add_enabled(
                            install_enabled,
                            primary_button("Instalar").min_size(Vec2::new(136.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.start_install(&ctx);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(SURFACE_DARK).inner_margin(Margin::same(22)))
            .show(ui, |ui| {
                // Header
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo {
                        ui.image((tex.id(), Vec2::splat(52.0)));
                        ui.add_space(12.0);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(APP_NAME)
                                .size(24.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!("Instalador v{APP_VERSION}"))
                                .size(13.0)
                                .color(TEXT_MUTED),
                        );
                    });
                });

                ui.add_space(14.0);

                // Feature summary card
                Frame::new()
                    .fill(SURFACE_CARD)
                    .corner_radius(CornerRadius::same(10))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Este instalador va a:")
                                .size(13.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        for item in [
                            "Copiar MailCopier a tu carpeta de usuario",
                            "Registrar la app para enlaces mailto:",
                            "Crear accesos directos y el desinstalador",
                            "Dejar listo el auto inicio sin systray",
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("•").color(ACCENT_GREEN).strong());
                                ui.label(RichText::new(item).size(12.5).color(TEXT_PRIMARY));
                            });
                        }
                    });

                ui.add_space(12.0);

                // Install path
                ui.label(
                    RichText::new("Directorio de instalacion:")
                        .size(12.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                Frame::new()
                    .fill(SURFACE_LOG)
                    .corner_radius(CornerRadius::same(6))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(&self.install_dir)
                                .monospace()
                                .size(12.0)
                                .color(TEXT_PRIMARY),
                        );
                    });

                ui.add_space(14.0);

                // Progress bar + status
                ui.add(
                    ProgressBar::new(self.progress)
                        .desired_height(10.0)
                        .corner_radius(CornerRadius::same(5))
                        .fill(ACCENT_GREEN),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(&self.status_text).size(12.5).color(TEXT_MUTED));

                ui.add_space(10.0);

                // Recommendation banner
                let (fg, bg) = self.banner_colors();
                Frame::new()
                    .fill(bg)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0, fg.linear_multiply(0.35)))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&self.banner_text).size(12.5).strong().color(fg));
                    });

                ui.add_space(10.0);

                // Log area
                Frame::new()
                    .fill(SURFACE_LOG)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let available_h = ui.available_height().max(90.0);
                        ui.set_width(ui.available_width());
                        ui.set_min_height(available_h);
                        ScrollArea::vertical()
                            .max_height(available_h)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if self.logs.is_empty() {
                                    ui.label(
                                        RichText::new("El registro de instalacion aparecera aqui...")
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    );
                                } else {
                                    for (line, kind) in &self.logs {
                                        let color = match kind {
                                            LogKind::Normal => TEXT_PRIMARY,
                                            LogKind::Success => STATUS_OK_FG,
                                            LogKind::Error => STATUS_ERR_FG,
                                        };
                                        ui.label(
                                            RichText::new(line)
                                                .monospace()
                                                .size(11.5)
                                                .color(color),
                                        );
                                    }
                                }
                            });
                    });
            });
    }
}

fn write_gzip_payload(gz_bytes: &[u8], dst: &Path) -> io::Result<()> {
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    let mut file = File::create(dst)?;
    file.write_all(&out)?;
    file.flush()?;
    Ok(())
}

fn main() {
    let mut viewport = ViewportBuilder::default()
        .with_title("MailCopier - Instalador")
        .with_inner_size([600.0, 560.0])
        .with_resizable(false)
        .with_maximize_button(false);

    if let Some(icon) = window_icon_data() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let _ = eframe::run_native(
        "MailCopier - Instalador",
        options,
        Box::new(|cc| Ok(Box::new(SetupApp::new(cc)))),
    );
}
