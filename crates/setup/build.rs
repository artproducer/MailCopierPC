use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;

fn compress_file(src: &Path, dst: &Path) -> io::Result<()> {
    let raw = fs::read(src)?;
    let out_file = File::create(dst)?;
    let mut encoder = GzEncoder::new(out_file, Compression::best());
    encoder.write_all(&raw)?;
    encoder.finish()?;
    Ok(())
}

fn find_payload_dir(manifest_dir: &Path) -> PathBuf {
    if let Ok(dir) = env::var("MAILCOPIER_PAYLOAD_DIR") {
        return PathBuf::from(dir);
    }

    let profile = env::var("PROFILE").unwrap_or_else(|_| "release".to_owned());
    let workspace_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("Failed to locate workspace root");

    let target_dir = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| workspace_root.join("target"));

    target_dir.join(profile)
}

fn main() {
    println!("cargo:rerun-if-env-changed=MAILCOPIER_PAYLOAD_DIR");
    println!("cargo:rerun-if-changed=../../icon.ico");
    println!("cargo:rerun-if-changed=../../icon.png");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let payload_dir = find_payload_dir(&manifest_dir);

    for exe_name in ["MailCopier.exe", "Uninstaller.exe"] {
        let src = payload_dir.join(exe_name);
        println!("cargo:rerun-if-changed={}", src.display());
        if !src.exists() {
            panic!(
                "No se encontro {} en {}. Compila primero mailcopier y mailcopier-uninstaller (o ejecuta build-setup.ps1).",
                exe_name,
                payload_dir.display()
            );
        }

        let dst = out_dir.join(format!("{exe_name}.gz"));
        compress_file(&src, &dst)
            .unwrap_or_else(|e| panic!("Error comprimiendo {}: {e}", src.display()));
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../icon.ico");
    res.set("FileDescription", "Instalador de MailCopier");
    res.set("ProductName", "MailCopier Setup");
    res.set("CompanyName", "@artistaproducer");
    res.set("LegalCopyright", "2026 @artistaproducer");
    res.set("OriginalFilename", "MailCopier-Setup.exe");
    res.set("InternalName", "MailCopier-Setup");
    res.compile().expect("Failed to compile Windows resources for Setup");
}
