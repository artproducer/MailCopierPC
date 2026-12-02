use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, RECT, SYSTEMTIME};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Programs, SHCNE_ASSOCCHANGED, SHCNF_FLUSH, SHChangeNotify,
    SHGetKnownFolderPath,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};

use crate::{APP_NAME, APP_VERSION, MAILTO_PROG_ID, PUBLISHER, WEBSITE};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STARTUP_RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_VALUE_NAME: &str = "MailCopier";

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn path_to_wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

pub fn quote(value: &str) -> String {
    format!("\"{value}\"")
}

pub fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("MailCopier.exe"))
}

pub fn current_exe_dir() -> PathBuf {
    current_exe_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn known_folder(folder_id: &windows_sys::core::GUID) -> Option<PathBuf> {
    unsafe {
        let mut raw_ptr: *mut u16 = null_mut();
        let hr = SHGetKnownFolderPath(folder_id, 0, null_mut(), &mut raw_ptr);
        if hr == 0 && !raw_ptr.is_null() {
            let mut len = 0usize;
            while *raw_ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(raw_ptr, len);
            let s = String::from_utf16_lossy(slice);
            CoTaskMemFree(raw_ptr as *const _);
            return Some(PathBuf::from(s));
        }
    }
    None
}

pub fn get_install_dir() -> PathBuf {
    let base = known_folder(&FOLDERID_LocalAppData)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_NAME)
}

pub fn get_start_menu_programs_dir() -> PathBuf {
    known_folder(&FOLDERID_Programs).unwrap_or_else(|| {
        let appdata = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
    })
}

pub fn primary_work_area() -> (i32, i32, i32, i32) {
    unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut _ as *mut _, 0) != 0 {
            (rect.left, rect.top, rect.right, rect.bottom)
        } else {
            (0, 0, 1920, 1080)
        }
    }
}

pub fn reg_set_string(subkey: &str, value_name: &str, data: &str) -> io::Result<()> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value_name);
    let data_w = to_wide(data);

    unsafe {
        let mut hkey = null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut hkey,
            null_mut(),
        );
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }

        let name_ptr = if value_name.is_empty() {
            null()
        } else {
            value_w.as_ptr()
        };
        let byte_len = (data_w.len() * std::mem::size_of::<u16>()) as u32;
        let set_status = RegSetValueExW(
            hkey,
            name_ptr,
            0,
            REG_SZ,
            data_w.as_ptr() as *const u8,
            byte_len,
        );
        RegCloseKey(hkey);

        if set_status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(set_status as i32));
        }
    }
    Ok(())
}

pub fn reg_set_dword(subkey: &str, value_name: &str, data: u32) -> io::Result<()> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value_name);

    unsafe {
        let mut hkey = null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut hkey,
            null_mut(),
        );
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }

        let bytes = data.to_le_bytes();
        let set_status = RegSetValueExW(
            hkey,
            value_w.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        );
        RegCloseKey(hkey);

        if set_status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(set_status as i32));
        }
    }
    Ok(())
}

pub fn reg_get_string(subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value_name);

    unsafe {
        let mut hkey = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return None;
        }

        let name_ptr = if value_name.is_empty() {
            null()
        } else {
            value_w.as_ptr()
        };
        let mut data_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let query1 = RegQueryValueExW(
            hkey,
            name_ptr,
            null_mut(),
            &mut data_type,
            null_mut(),
            &mut byte_len,
        );
        if query1 != ERROR_SUCCESS || data_type != REG_SZ || byte_len == 0 {
            RegCloseKey(hkey);
            return None;
        }

        let mut buf: Vec<u16> = vec![0u16; (byte_len as usize).div_ceil(2)];
        let mut actual_len = (buf.len() * 2) as u32;
        let query2 = RegQueryValueExW(
            hkey,
            name_ptr,
            null_mut(),
            &mut data_type,
            buf.as_mut_ptr() as *mut u8,
            &mut actual_len,
        );
        RegCloseKey(hkey);

        if query2 != ERROR_SUCCESS {
            return None;
        }

        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

pub fn reg_delete_tree(subkey: &str) {
    let subkey_w = to_wide(subkey);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, subkey_w.as_ptr());
    }
}

pub fn reg_delete_value(subkey: &str, value_name: &str) {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value_name);
    unsafe {
        let mut hkey = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        ) == ERROR_SUCCESS
        {
            let _ = RegDeleteValueW(hkey, value_w.as_ptr());
            RegCloseKey(hkey);
        }
    }
}

pub fn ensure_autostart(exe_path: &Path) {
    let Some(exe_str) = exe_path.to_str() else {
        return;
    };
    let command = quote(exe_str);
    let current = reg_get_string(STARTUP_RUN_KEY, STARTUP_VALUE_NAME);
    if current.as_deref() != Some(command.as_str()) {
        let _ = reg_set_string(STARTUP_RUN_KEY, STARTUP_VALUE_NAME, &command);
    }
}

pub fn register_app_paths(exe_path: &Path, install_dir: &Path) -> io::Result<()> {
    let key = r"Software\Microsoft\Windows\CurrentVersion\App Paths\MailCopier.exe";
    reg_set_string(key, "", &exe_path.to_string_lossy())?;
    reg_set_string(key, "Path", &install_dir.to_string_lossy())?;
    Ok(())
}

pub fn register_mailto_candidate(exe_path: &Path) -> io::Result<()> {
    let exe_str = exe_path.to_string_lossy();
    let command = format!("{} \"%1\"", quote(&exe_str));
    let icon_value = format!("{exe_str},0");

    let prog_id_key = format!(r"Software\Classes\{MAILTO_PROG_ID}");
    reg_set_string(&prog_id_key, "", "URL:MailCopier Mail Handler")?;
    reg_set_string(&prog_id_key, "URL Protocol", "")?;
    reg_set_string(&prog_id_key, "FriendlyTypeName", APP_NAME)?;
    reg_set_string(&format!(r"{prog_id_key}\DefaultIcon"), "", &icon_value)?;
    reg_set_string(&format!(r"{prog_id_key}\shell\open\command"), "", &command)?;

    let app_root = r"Software\Classes\Applications\MailCopier.exe";
    reg_set_string(app_root, "FriendlyAppName", APP_NAME)?;
    reg_set_string(&format!(r"{app_root}\DefaultIcon"), "", &icon_value)?;
    reg_set_string(&format!(r"{app_root}\shell\open\command"), "", &command)?;

    reg_set_string(r"Software\Classes\mailto\OpenWithProgids", MAILTO_PROG_ID, "")?;

    let capabilities = r"Software\MailCopier\Capabilities";
    reg_set_string(capabilities, "ApplicationName", APP_NAME)?;
    reg_set_string(
        capabilities,
        "ApplicationDescription",
        "Copia el email al portapapeles al hacer clic en un enlace mailto:",
    )?;
    reg_set_string(capabilities, "ApplicationIcon", &icon_value)?;
    reg_set_string(
        &format!(r"{capabilities}\UrlAssociations"),
        "mailto",
        MAILTO_PROG_ID,
    )?;

    reg_set_string(
        r"Software\RegisteredApplications",
        APP_NAME,
        r"Software\MailCopier\Capabilities",
    )?;

    Ok(())
}

fn today_yyyymmdd() -> String {
    unsafe {
        let mut st = SYSTEMTIME {
            wYear: 2026,
            wMonth: 1,
            wDayOfWeek: 0,
            wDay: 1,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        GetLocalTime(&mut st);
        format!("{:04}{:02}{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

pub fn estimate_directory_size_kb(path: &Path) -> u32 {
    fn dir_bytes(dir: &Path) -> u64 {
        let mut total = 0u64;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    total = total.saturating_add(dir_bytes(&p));
                } else if let Ok(meta) = entry.metadata() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total
    }

    let kb = dir_bytes(path) / 1024;
    kb.clamp(1, u32::MAX as u64) as u32
}

pub fn register_uninstaller(
    uninstall_path: &Path,
    exe_path: &Path,
    install_dir: &Path,
) -> io::Result<()> {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MailCopier";
    let exe_str = exe_path.to_string_lossy();
    let uninstall_cmd = quote(&uninstall_path.to_string_lossy());

    reg_set_string(key, "DisplayName", APP_NAME)?;
    reg_set_string(key, "DisplayVersion", APP_VERSION)?;
    reg_set_string(key, "Publisher", PUBLISHER)?;
    reg_set_string(key, "DisplayIcon", &format!("{exe_str},0"))?;
    reg_set_string(key, "InstallLocation", &install_dir.to_string_lossy())?;
    reg_set_string(key, "InstallDate", &today_yyyymmdd())?;
    reg_set_string(key, "UninstallString", &uninstall_cmd)?;
    reg_set_string(key, "QuietUninstallString", &uninstall_cmd)?;
    reg_set_string(key, "URLInfoAbout", WEBSITE)?;
    reg_set_dword(key, "NoModify", 1)?;
    reg_set_dword(key, "NoRepair", 1)?;
    reg_set_dword(key, "EstimatedSize", estimate_directory_size_kb(install_dir))?;

    Ok(())
}

pub fn delete_registry_entries() {
    reg_delete_tree(r"Software\MailCopier");
    reg_delete_tree(r"Software\Classes\MailCopier.mailto");
    reg_delete_tree(r"Software\Classes\mailcopier");
    reg_delete_tree(r"Software\Classes\Applications\MailCopier.exe");
    reg_delete_tree(r"Software\Microsoft\Windows\CurrentVersion\App Paths\MailCopier.exe");
    reg_delete_tree(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MailCopier");

    reg_delete_value(r"Software\RegisteredApplications", APP_NAME);
    reg_delete_value(r"Software\Classes\mailto\OpenWithProgids", MAILTO_PROG_ID);
    reg_delete_value(STARTUP_RUN_KEY, STARTUP_VALUE_NAME);
}

pub fn create_shortcuts(exe_path: &Path, uninstall_path: &Path) -> io::Result<()> {
    let programs_dir = get_start_menu_programs_dir();
    fs::create_dir_all(&programs_dir)?;

    create_shortcut(
        &programs_dir.join("MailCopier.lnk"),
        exe_path,
        "",
        "Abrir MailCopier",
    )?;
    create_shortcut(
        &programs_dir.join("Desinstalar MailCopier.lnk"),
        uninstall_path,
        "",
        "Desinstalar MailCopier",
    )?;

    Ok(())
}

pub fn create_shortcut(
    shortcut_path: &Path,
    target_path: &Path,
    arguments: &str,
    description: &str,
) -> io::Result<()> {
    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = init_hr.is_ok();

        let result = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;

            let target_w = path_to_wide(target_path);
            link.SetPath(PCWSTR(target_w.as_ptr()))?;

            let args_w = to_wide(arguments);
            link.SetArguments(PCWSTR(args_w.as_ptr()))?;

            if let Some(parent) = target_path.parent() {
                let dir_w = path_to_wide(parent);
                link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))?;
            }

            let desc_w = to_wide(description);
            link.SetDescription(PCWSTR(desc_w.as_ptr()))?;

            link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)?;

            let persist: IPersistFile = link.cast()?;
            let shortcut_w = path_to_wide(shortcut_path);
            persist.Save(PCWSTR(shortcut_w.as_ptr()), true)?;
            Ok(())
        })();

        if should_uninit {
            CoUninitialize();
        }

        result.map_err(|e| io::Error::other(e.to_string()))
    }
}

pub fn delete_shortcuts() {
    let programs_dir = get_start_menu_programs_dir();
    let _ = fs::remove_file(programs_dir.join("MailCopier.lnk"));
    let _ = fs::remove_file(programs_dir.join("Desinstalar MailCopier.lnk"));
}

pub fn notify_shell() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_FLUSH, null(), null());
    }
    thread::sleep(Duration::from_millis(1000));
}

pub fn stop_running_mailcopier() {
    let current_pid = unsafe { GetCurrentProcessId() };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);

                if exe_name.eq_ignore_ascii_case("MailCopier.exe")
                    && entry.th32ProcessID != current_pid
                {
                    let proc_handle = OpenProcess(
                        PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                        0,
                        entry.th32ProcessID,
                    );
                    if !proc_handle.is_null() {
                        let _ = TerminateProcess(proc_handle, 0);
                        let _ = WaitForSingleObject(proc_handle, 4000);
                        CloseHandle(proc_handle);
                    }
                }

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
    }
}

pub fn start_installed_app(exe_path: &Path, install_dir: &Path) -> io::Result<()> {
    Command::new(exe_path)
        .current_dir(install_dir)
        .spawn()?;
    Ok(())
}

pub fn schedule_folder_cleanup(install_dir: &Path) {
    let script_path = std::env::temp_dir().join("mailcopier_uninstall_cleanup.bat");
    let install_quoted = quote(&install_dir.to_string_lossy());
    let script_quoted = quote(&script_path.to_string_lossy());

    let script = format!(
        "@echo off\r\n\
         :retry\r\n\
         rmdir /s /q {install_quoted}\r\n\
         if exist {install_quoted} (\r\n\
           timeout /t 2 /nobreak > nul\r\n\
           goto retry\r\n\
         )\r\n\
         del /f /q {script_quoted}\r\n"
    );

    if fs::write(&script_path, script).is_ok() {
        let _ = Command::new("cmd.exe")
            .args(["/c", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}
