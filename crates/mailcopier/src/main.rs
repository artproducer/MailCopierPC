#![windows_subsystem = "windows"]

mod clipboard;
mod ipc;
mod mailto;
mod toast;

use mailcopier_common::win::{current_exe_path, ensure_autostart};

use crate::ipc::{SingleInstanceGuard, send_to_primary};
use crate::mailto::parse_email;

fn main() {
    let initial_email = std::env::args()
        .nth(1)
        .map(|arg| parse_email(&arg))
        .filter(|e| !e.is_empty());

    let Some(_guard) = SingleInstanceGuard::try_acquire() else {
        if let Some(email) = initial_email {
            let _ = send_to_primary(&email);
        }
        return;
    };

    ensure_autostart(&current_exe_path());
    toast::run_toast_daemon(initial_email);
}
