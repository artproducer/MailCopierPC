pub mod theme;
pub mod win;

pub const APP_NAME: &str = "MailCopier";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PUBLISHER: &str = "@artistaproducer";
pub const WEBSITE: &str = "https://dsorak.com";
pub const MAILTO_PROG_ID: &str = "MailCopier.mailto";
pub const MUTEX_NAME: &str = "MailCopier_SingleInstance_Mutex";
pub const PIPE_NAME: &str = "MailCopier_IPC_Pipe";
