//! Gives the Windows executable its icon. Nothing to do anywhere else.
fn main() {
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("../../build/icon.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../build/icon.ico").set("ProductName", "Gem Dungeon").set("FileDescription", "Gem Dungeon");
        if let Err(e) = r.compile() { println!("cargo:warning=no icon: {e}"); }
    }
}
