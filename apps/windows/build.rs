fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/sado.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/sado.ico");
        res.set("ProductName", "Sado");
        res.set("FileDescription", "Sado — offline Uzbek speech to text");
        res.set("CompanyName", "Sado");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Abdulaziz Dusmuxamedov",
        );
        res.set("OriginalFilename", "sado.exe");
        if let Err(e) = res.compile() {
            println!(
                "cargo:warning=winres resource compile failed (icon resource may be absent): {e}"
            );
        }
    }
}
