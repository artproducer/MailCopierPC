fn main() {
    println!("cargo:rerun-if-changed=../../icon.ico");
    println!("cargo:rerun-if-changed=../../icon.png");

    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../icon.ico");
    res.set("FileDescription", "Copia emails al portapapeles al hacer clic en cualquier enlace mailto:");
    res.set("ProductName", "MailCopier");
    res.set("CompanyName", "@artistaproducer");
    res.set("LegalCopyright", "2026 @artistaproducer");
    res.set("OriginalFilename", "MailCopier.exe");
    res.set("InternalName", "MailCopier");
    res.compile().expect("Failed to compile Windows resources for MailCopier");
}
