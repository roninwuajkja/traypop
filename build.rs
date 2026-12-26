//! Recursos Windows del ejecutable: icono y propiedades de versión.
//! Sólo actúa al compilar para Windows; en otros sistemas no hace nada.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set("ProductName", "traypop")
        .set(
            "FileDescription",
            "traypop: panel desplegable para los bordes de Windows 11",
        )
        .set(
            "LegalCopyright",
            "Copyright (c) 2026 roninwuajkja. Licencia MIT.",
        );
    if let Err(err) = res.compile() {
        panic!("no se pudieron compilar los recursos Windows (rc.exe): {err}");
    }
}
