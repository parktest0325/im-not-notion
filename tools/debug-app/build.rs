// B198. Use the same resource on the shortcut and on the embedded debug app.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        const ICON: &str = "../../src-tauri/icons/debug.ico";
        println!("cargo:rerun-if-changed={ICON}");
        tauri_winres::WindowsResource::new()
            .set_icon(ICON)
            .set("ProductName", "INN Debug")
            .set("FileDescription", "INN Debug Launcher")
            .compile_for(&["inn-debug-launcher"])
            .expect("embed the INN debug icon");
    }
}
