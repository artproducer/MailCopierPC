use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use mailcopier_common::win::to_wide;
use mailcopier_common::{MUTEX_NAME, PIPE_NAME};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_WRITE,
    GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    ReadFile, WriteFile,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex};

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    pub fn try_acquire() -> Option<Self> {
        let name = to_wide(MUTEX_NAME);
        unsafe {
            let handle = CreateMutexW(null(), 1, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.handle);
            let _ = CloseHandle(self.handle);
        }
    }
}

fn pipe_full_name() -> Vec<u16> {
    to_wide(&format!(r"\\.\pipe\{PIPE_NAME}"))
}

pub fn send_to_primary(email: &str) -> bool {
    let pipe_name = pipe_full_name();
    let deadline = Instant::now() + Duration::from_millis(1500);

    unsafe {
        loop {
            let handle = CreateFileW(
                pipe_name.as_ptr(),
                GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );

            if handle != INVALID_HANDLE_VALUE {
                let payload = format!("{email}\n");
                let bytes = payload.as_bytes();
                let mut written: u32 = 0;
                let ok = WriteFile(
                    handle,
                    bytes.as_ptr(),
                    bytes.len() as u32,
                    &mut written,
                    null_mut(),
                ) != 0;
                let _ = FlushFileBuffers(handle);
                let _ = CloseHandle(handle);
                return ok;
            }

            let err = GetLastError();
            let now = Instant::now();
            if now >= deadline {
                return false;
            }

            let remaining = (deadline - now).as_millis().min(200) as u32;
            if err == ERROR_PIPE_BUSY {
                let _ = WaitNamedPipeW(pipe_name.as_ptr(), remaining.max(50));
            } else {
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
}

pub fn spawn_pipe_server<F>(stop: Arc<AtomicBool>, on_email: F)
where
    F: Fn(String) + Send + 'static,
{
    thread::spawn(move || {
        let pipe_name = pipe_full_name();

        while !stop.load(Ordering::Relaxed) {
            unsafe {
                let server = CreateNamedPipeW(
                    pipe_name.as_ptr(),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    4096,
                    4096,
                    0,
                    null(),
                );

                if server == INVALID_HANDLE_VALUE {
                    thread::sleep(Duration::from_millis(200));
                    continue;
                }

                let connected =
                    ConnectNamedPipe(server, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED;

                if connected && !stop.load(Ordering::Relaxed) {
                    let mut buf = Vec::with_capacity(256);
                    let mut chunk = [0u8; 256];
                    loop {
                        let mut read_bytes: u32 = 0;
                        let ok = ReadFile(
                            server,
                            chunk.as_mut_ptr(),
                            chunk.len() as u32,
                            &mut read_bytes,
                            null_mut(),
                        );
                        if ok == 0 || read_bytes == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..read_bytes as usize]);
                        if buf.contains(&b'\n') || buf.len() > 8192 {
                            break;
                        }
                    }

                    let line = String::from_utf8_lossy(&buf);
                    let email = line
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_owned();
                    if !email.is_empty() {
                        on_email(email);
                    }
                }

                let _ = DisconnectNamedPipe(server);
                let _ = CloseHandle(server);
            }
        }
    });
}
