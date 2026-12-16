fn main() {
    // B76. Use the same Cargo profile for the Windows executable and the Tauri window.
    println!("cargo:rustc-check-cfg=cfg(inn_debug_icon)");
    if std::env::var("PROFILE").as_deref() == Ok("debug") {
        println!("cargo:rustc-cfg=inn_debug_icon");
        println!("cargo:rerun-if-changed=icons/debug.ico");
        let windows = tauri_build::WindowsAttributes::new().window_icon_path("icons/debug.ico");
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
            .expect("build Tauri with the INN debug icon");
    } else {
        tauri_build::build();
    }
}
