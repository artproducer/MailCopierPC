use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    Vec2, ViewportBuilder, ViewportCommand, WindowLevel,
};
use mailcopier_common::theme::{
    ACCENT_GREEN, TOAST_BG, install_windows_fonts, load_logo_texture, window_icon_data,
};
use mailcopier_common::win::{current_exe_dir, primary_work_area};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

use crate::clipboard::set_clipboard_text;
use crate::ipc::spawn_pipe_server;
use crate::mailto::short_email;

const TOAST_WIDTH: f32 = 364.0;
const TOAST_HEIGHT: f32 = 96.0;
const TOAST_MARGIN: f32 = 16.0;
const FADE_IN_SPEED: f32 = 6.5;
const FADE_OUT_SPEED: f32 = 5.2;
const HOLD_DURATION: Duration = Duration::from_millis(1300);
const HOVER_LEAVE_DURATION: Duration = Duration::from_millis(1600);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastPhase {
    Hidden,
    FadingIn,
    Visible,
    FadingOut,
}

struct ToastApp {
    rx: Receiver<String>,
    _stop_flag: Arc<AtomicBool>,
    logo: Option<TextureHandle>,
    hwnd: Option<isize>,
    win32_configured: bool,

    email: String,
    phase: ToastPhase,
    opacity: f32,
    hold_started: Instant,
    hold_duration: Duration,
    last_frame: Instant,
    was_hovered: bool,
    window_visible: bool,
    pending_initial_email: Option<(String, Instant)>,
}

impl ToastApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        rx: Receiver<String>,
        stop_flag: Arc<AtomicBool>,
        initial_email: Option<String>,
    ) -> Self {
        install_windows_fonts(&cc.egui_ctx);

        let disk_png = current_exe_dir().join("icon.png");
        let logo = load_logo_texture(&cc.egui_ctx, Some(&disk_png));

        let hwnd = extract_hwnd(cc);
        let mut win32_configured = false;
        if let Some(h) = hwnd {
            configure_toast_hwnd(h);
            win32_configured = true;
        }

        let now = Instant::now();
        let pending_initial_email = initial_email.map(|e| (e, now + Duration::from_millis(180)));
        if pending_initial_email.is_some() {
            cc.egui_ctx.request_repaint_after(Duration::from_millis(180));
        }

        Self {
            rx,
            _stop_flag: stop_flag,
            logo,
            hwnd,
            win32_configured,
            email: String::new(),
            phase: ToastPhase::Hidden,
            opacity: 0.0,
            hold_started: now,
            hold_duration: HOLD_DURATION,
            last_frame: now,
            was_hovered: false,
            window_visible: false,
            pending_initial_email,
        }
    }

    fn trigger_email(&mut self, ctx: &egui::Context, email: String) {
        let _ = set_clipboard_text(&email);
        self.email = short_email(&email);
        self.hold_started = Instant::now();
        self.hold_duration = HOLD_DURATION;
        self.last_frame = Instant::now();

        if self.phase == ToastPhase::Hidden {
            self.opacity = 0.05;
            self.phase = ToastPhase::FadingIn;
            self.show_window(ctx);
        } else {
            self.opacity = 1.0;
            self.phase = ToastPhase::Visible;
            self.reposition_window(ctx);
        }

        ctx.request_repaint();
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.reposition_window(ctx);
        if !self.window_visible {
            self.window_visible = true;
            if let Some(h) = self.hwnd {
                if !self.win32_configured {
                    configure_toast_hwnd(h);
                    self.win32_configured = true;
                }
                show_hwnd_no_activate(h, ctx.pixels_per_point());
            }
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        if self.window_visible {
            self.window_visible = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
    }

    fn reposition_window(&self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point().max(1.0);
        let (_, _, work_right, work_bottom) = primary_work_area();
        let logical_x = (work_right as f32 / ppp) - TOAST_WIDTH - TOAST_MARGIN;
        let logical_y = (work_bottom as f32 / ppp) - TOAST_HEIGHT - TOAST_MARGIN;
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
            logical_x.max(0.0),
            logical_y.max(0.0),
        )));
    }
}

impl eframe::App for ToastApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.1);
        self.last_frame = now;

        // Handle deferred initial launch email
        if let Some((_, due)) = &self.pending_initial_email {
            if now >= *due {
                if let Some((email, _)) = self.pending_initial_email.take() {
                    self.trigger_email(&ctx, email);
                }
            } else {
                ctx.request_repaint_after(*due - now);
            }
        }

        // Drain incoming IPC emails (keep latest if multiple queued)
        let mut latest_email = None;
        while let Ok(email) = self.rx.try_recv() {
            latest_email = Some(email);
        }
        if let Some(email) = latest_email {
            self.trigger_email(&ctx, email);
        }

        // Keep background daemon alive if close was somehow requested
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.phase = ToastPhase::Hidden;
            self.opacity = 0.0;
            self.hide_window(&ctx);
            return;
        }

        if self.phase == ToastPhase::Hidden {
            self.hide_window(&ctx);
            return;
        }

        // Hover & click interaction
        let is_hovered = ctx.input(|i| i.pointer.hover_pos().is_some());
        let clicked = ctx.input(|i| i.pointer.any_click());

        if clicked && self.phase != ToastPhase::FadingOut {
            self.phase = ToastPhase::FadingOut;
        }

        if is_hovered {
            self.was_hovered = true;
            if self.phase == ToastPhase::Visible {
                self.hold_started = now;
            }
        } else if self.was_hovered {
            self.was_hovered = false;
            if self.phase == ToastPhase::Visible {
                self.hold_started = now;
                self.hold_duration = HOVER_LEAVE_DURATION;
            }
        }

        // Advance toast state machine
        match self.phase {
            ToastPhase::Hidden => return,
            ToastPhase::FadingIn => {
                self.opacity = (self.opacity + FADE_IN_SPEED * dt).min(1.0);
                if self.opacity >= 1.0 {
                    self.phase = ToastPhase::Visible;
                    self.hold_started = now;
                }
                ctx.request_repaint();
            }
            ToastPhase::Visible => {
                let elapsed = now.saturating_duration_since(self.hold_started);
                if !is_hovered && elapsed >= self.hold_duration {
                    self.phase = ToastPhase::FadingOut;
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            ToastPhase::FadingOut => {
                self.opacity = (self.opacity - FADE_OUT_SPEED * dt).max(0.0);
                if self.opacity <= 0.0 {
                    self.phase = ToastPhase::Hidden;
                    self.hide_window(&ctx);
                    return;
                }
                ctx.request_repaint();
            }
        }

        // Render rounded floating toast card
        let alpha = self.opacity.clamp(0.0, 1.0);
        let a = |base: u8| -> u8 { ((base as f32) * alpha).round() as u8 };

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let card_rect = rect.shrink(1.0);
                let rounding = CornerRadius::same(16);
                let painter = ui.painter();

                // Background
                let bg = Color32::from_rgba_unmultiplied(
                    TOAST_BG.r(),
                    TOAST_BG.g(),
                    TOAST_BG.b(),
                    a(246),
                );
                painter.rect_filled(card_rect, rounding, bg);

                // Subtle emerald border
                let border = Color32::from_rgba_unmultiplied(
                    ACCENT_GREEN.r(),
                    ACCENT_GREEN.g(),
                    ACCENT_GREEN.b(),
                    a(90),
                );
                painter.rect_stroke(
                    card_rect,
                    rounding,
                    Stroke::new(1.25, border),
                    StrokeKind::Inside,
                );

                // Icon on the left
                let icon_rect =
                    Rect::from_min_size(card_rect.min + Vec2::new(16.0, 19.0), Vec2::splat(56.0));
                if let Some(tex) = &self.logo {
                    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, a(255));
                    painter.image(
                        tex.id(),
                        icon_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }

                // Title
                let title_color = Color32::from_rgba_unmultiplied(
                    ACCENT_GREEN.r(),
                    ACCENT_GREEN.g(),
                    ACCENT_GREEN.b(),
                    a(255),
                );
                painter.text(
                    card_rect.min + Vec2::new(86.0, 26.0),
                    Align2::LEFT_CENTER,
                    "Copiado al portapapeles",
                    FontId::proportional(14.5),
                    title_color,
                );

                // Email address in monospace
                let email_color = Color32::from_rgba_unmultiplied(244, 246, 250, a(255));
                painter.text(
                    card_rect.min + Vec2::new(86.0, 56.0),
                    Align2::LEFT_CENTER,
                    &self.email,
                    FontId::monospace(12.5),
                    email_color,
                );

                // Subtle progress indicator at bottom of card
                let progress = match self.phase {
                    ToastPhase::FadingIn => 1.0,
                    ToastPhase::Visible => {
                        if is_hovered {
                            1.0
                        } else {
                            let elapsed = now.saturating_duration_since(self.hold_started).as_secs_f32();
                            let total = self.hold_duration.as_secs_f32().max(0.01);
                            (1.0 - elapsed / total).clamp(0.0, 1.0)
                        }
                    }
                    ToastPhase::FadingOut | ToastPhase::Hidden => 0.0,
                };
                if progress > 0.0 {
                    let bar_margin = 18.0;
                    let full_w = (card_rect.width() - bar_margin * 2.0).max(0.0);
                    let bar_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + bar_margin, card_rect.max.y - 5.0),
                        Vec2::new(full_w * progress, 2.0),
                    );
                    let bar_color = Color32::from_rgba_unmultiplied(
                        ACCENT_GREEN.r(),
                        ACCENT_GREEN.g(),
                        ACCENT_GREEN.b(),
                        a(150),
                    );
                    painter.rect_filled(bar_rect, CornerRadius::same(1), bar_color);
                }

                // Make entire toast interactive so hover/click feel responsive
                let resp = ui.interact(card_rect, ui.scope_id().with("toast_area"), Sense::click());
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            });
    }
}

fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    let handle = cc.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

fn configure_toast_hwnd(hwnd_val: isize) {
    unsafe {
        let hwnd = hwnd_val as *mut core::ffi::c_void;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style =
            ex_style | (WS_EX_TOOLWINDOW as isize) | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOPMOST as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        // Disable DWM rectangular rounding/border artifact on transparent frameless toast
        let pref: i32 = 1; // DWMWCP_DONOTROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn show_hwnd_no_activate(hwnd_val: isize, ppp: f32) {
    let scale = ppp.max(1.0);
    let (_, _, work_right, work_bottom) = primary_work_area();
    let phys_w = (TOAST_WIDTH * scale).round() as i32;
    let phys_h = (TOAST_HEIGHT * scale).round() as i32;
    let margin = (TOAST_MARGIN * scale).round() as i32;
    let x = (work_right - phys_w - margin).max(0);
    let y = (work_bottom - phys_h - margin).max(0);

    unsafe {
        let hwnd = hwnd_val as *mut core::ffi::c_void;
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
    }
}

pub fn run_toast_daemon(initial_email: Option<String>) {
    let (tx, rx) = mpsc::channel::<String>();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop_flag);

    let (_, _, work_right, work_bottom) = primary_work_area();
    let init_x = (work_right as f32 - TOAST_WIDTH - TOAST_MARGIN).max(0.0);
    let init_y = (work_bottom as f32 - TOAST_HEIGHT - TOAST_MARGIN).max(0.0);

    let mut viewport = ViewportBuilder::default()
        .with_title("MailCopier")
        .with_inner_size([TOAST_WIDTH, TOAST_HEIGHT])
        .with_position([init_x, init_y])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_visible(false)
        .with_window_level(WindowLevel::AlwaysOnTop);

    if let Some(icon) = window_icon_data() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _ = eframe::run_native(
        "MailCopier",
        options,
        Box::new(move |cc| {
            let egui_ctx = cc.egui_ctx.clone();
            spawn_pipe_server(stop_clone, move |email| {
                let _ = tx.send(email);
                egui_ctx.request_repaint();
            });

            Ok(Box::new(ToastApp::new(cc, rx, stop_flag, initial_email)))
        }),
    );
}
