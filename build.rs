//! Recursos Windows del ejecutable: icono y propiedades de versión.
//! Sólo actúa al compilar para Windows; en otros sistemas no hace nada.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    // Windows 8+ compatibility enables layered child windows on the taskbar.
    res.set_manifest(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
    </application>
  </compatibility>
</assembly>"#,
    );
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
