#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui;
use egui::{
    Color32, CornerRadius, Frame, Margin, ProgressBar, RichText, Stroke, TextureHandle, Vec2,
    ViewportBuilder, ViewportCommand,
};
use mailcopier_common::APP_VERSION;
use mailcopier_common::theme::{
    ACCENT_GREEN, BORDER_SUBTLE, STATUS_ERR_BG, STATUS_ERR_FG, STATUS_INFO_BG, STATUS_OK_BG,
    STATUS_OK_FG, STATUS_WARN_BG, STATUS_WARN_FG, SURFACE_CARD, TEXT_MUTED, TEXT_PRIMARY,
    configure_app_theme, danger_button, load_logo_texture, secondary_button, window_icon_data,
};
use mailcopier_common::win::{
    current_exe_dir, delete_registry_entries, delete_shortcuts, notify_shell,
    schedule_folder_cleanup, stop_running_mailcopier,
};

enum WorkerMsg {
    Progress { text: String, percent: f32 },
    Finished {
        success: bool,
        message: String,
        install_dir: Option<PathBuf>,
    },
}

#[derive(Clone, Copy)]
enum BannerKind {
    Info,
    Success,
    Warning,
    Error,
}

struct UninstallerApp {
    logo: Option<TextureHandle>,
    status_text: String,
    progress: f32,
    note_text: String,
    note_kind: BannerKind,
    is_uninstalling: bool,
    uninstall_completed: bool,
    cleanup_scheduled: bool,
    cleanup_install_dir: Option<PathBuf>,
    rx: Option<Receiver<WorkerMsg>>,
}

impl UninstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_app_theme(&cc.egui_ctx);
        let disk_png = current_exe_dir().join("icon.png");
        let logo = load_logo_texture(&cc.egui_ctx, Some(&disk_png));

        Self {
            logo,
            status_text: "Listo para desinstalar.".to_owned(),
            progress: 0.0,
            note_text: "El resultado se mostrara aqui y podras cerrar esta ventana al final."
                .to_owned(),
            note_kind: BannerKind::Info,
            is_uninstalling: false,
            uninstall_completed: false,
            cleanup_scheduled: false,
            cleanup_install_dir: None,
            rx: None,
        }
    }

    fn start_uninstall(&mut self, ctx: &egui::Context) {
        if self.is_uninstalling {
            return;
        }

        self.is_uninstalling = true;
        self.note_text = "Desinstalando. Espera a que termine el proceso.".to_owned();
        self.note_kind = BannerKind::Info;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let egui_ctx = ctx.clone();

        thread::spawn(move || {
            let install_dir = current_exe_dir();

            let send_step = |text: &str, percent: f32| {
                let _ = tx.send(WorkerMsg::Progress {
                    text: text.to_owned(),
                    percent,
                });
                egui_ctx.request_repaint();
            };

            send_step("Cerrando MailCopier...", 0.15);
            stop_running_mailcopier();

            send_step("Eliminando accesos directos...", 0.35);
            delete_shortcuts();

            send_step("Eliminando registros...", 0.60);
            delete_registry_entries();

            send_step("Notificando cambios a Windows...", 0.80);
            notify_shell();

            send_step("Desinstalacion completada.", 1.0);
            let _ = tx.send(WorkerMsg::Finished {
                success: true,
                message: "Desinstalacion completada. Ya puedes cerrar esta ventana.".to_owned(),
                install_dir: Some(install_dir),
            });
            egui_ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        let mut done = false;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    WorkerMsg::Progress { text, percent } => {
                        self.status_text = text;
                        self.progress = percent.clamp(0.0, 1.0);
                    }
                    WorkerMsg::Finished {
                        success,
                        message,
                        install_dir,
                    } => {
                        self.is_uninstalling = false;
                        self.uninstall_completed = success;
                        self.cleanup_install_dir = install_dir;
                        self.note_text = message;
                        self.note_kind = if success {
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
        match self.note_kind {
            BannerKind::Info => (TEXT_MUTED, STATUS_INFO_BG),
            BannerKind::Success => (STATUS_OK_FG, STATUS_OK_BG),
            BannerKind::Warning => (STATUS_WARN_FG, STATUS_WARN_BG),
            BannerKind::Error => (STATUS_ERR_FG, STATUS_ERR_BG),
        }
    }

    fn trigger_cleanup_if_needed(&mut self) {
        if self.uninstall_completed && !self.cleanup_scheduled {
            if let Some(dir) = &self.cleanup_install_dir {
                self.cleanup_scheduled = true;
                schedule_folder_cleanup(dir);
            }
        }
    }
}

impl eframe::App for UninstallerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker();

        if ctx.input(|i| i.viewport().close_requested()) {
            if self.is_uninstalling {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.note_text =
                    "La desinstalacion sigue en curso. Espera a que termine y luego cierra esta ventana."
                        .to_owned();
                self.note_kind = BannerKind::Warning;
            } else {
                self.trigger_cleanup_if_needed();
            }
        }

        egui::Panel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(SURFACE_CARD)
                    .inner_margin(Margin::symmetric(20, 12))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE)),
            )
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_enabled = !self.is_uninstalling;
                    if ui
                        .add_enabled(
                            close_enabled,
                            secondary_button("Cerrar").min_size(Vec2::new(128.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.trigger_cleanup_if_needed();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }

                    ui.add_space(8.0);

                    let uninstall_enabled = !self.is_uninstalling && !self.uninstall_completed;
                    if ui
                        .add_enabled(
                            uninstall_enabled,
                            danger_button("Desinstalar").min_size(Vec2::new(132.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.start_uninstall(&ctx);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(mailcopier_common::theme::SURFACE_DARK).inner_margin(Margin::same(22)))
            .show(ui, |ui| {
                // Header
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo {
                        ui.image((tex.id(), Vec2::splat(44.0)));
                        ui.add_space(10.0);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Desinstalar MailCopier")
                                .size(21.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!("Version v{APP_VERSION}"))
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    });
                });

                ui.add_space(14.0);

                ui.label(
                    RichText::new(
                        "Esto va a eliminar MailCopier, sus accesos directos y los registros de integracion que se crearon en tu perfil de Windows.",
                    )
                    .size(13.0)
                    .color(TEXT_PRIMARY),
                );

                ui.add_space(16.0);

                // Note banner
                let (fg, bg) = self.banner_colors();
                Frame::new()
                    .fill(bg)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0, fg.linear_multiply(0.35)))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&self.note_text).size(12.5).color(fg));
                    });

                ui.add_space(16.0);

                // Progress bar + status
                ui.add(
                    ProgressBar::new(self.progress)
                        .desired_height(10.0)
                        .corner_radius(CornerRadius::same(5))
                        .fill(ACCENT_GREEN),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(&self.status_text).size(12.5).color(TEXT_MUTED));
            });
    }
}

fn main() {
    let mut viewport = ViewportBuilder::default()
        .with_title("MailCopier - Desinstalar")
        .with_inner_size([520.0, 310.0])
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
        "MailCopier - Desinstalar",
        options,
        Box::new(|cc| Ok(Box::new(UninstallerApp::new(cc)))),
    );
}
