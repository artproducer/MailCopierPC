fn main() {
    println!("cargo:rerun-if-changed=../../icon.ico");
    println!("cargo:rerun-if-changed=../../icon.png");

    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../icon.ico");
    res.set("FileDescription", "Desinstalador de MailCopier");
    res.set("ProductName", "MailCopier Uninstaller");
    res.set("CompanyName", "@artistaproducer");
    res.set("LegalCopyright", "2026 @artistaproducer");
    res.set("OriginalFilename", "Uninstaller.exe");
    res.set("InternalName", "Uninstaller");
    res.compile().expect("Failed to compile Windows resources for Uninstaller");
}
