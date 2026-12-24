//! Tells the title page which version this is, and gives the Windows executable its icon.
fn main() {
    // package.json holds the one number that goes up with every version put online: Cargo.toml's would have every crate built anew.
    println!("cargo:rerun-if-changed=../../package.json");
    let text = std::fs::read_to_string("../../package.json").expect("package.json holds the version");
    let version = text.split("\"version\":").nth(1).and_then(|t| t.split('"').nth(1)).expect("package.json names a version");
    println!("cargo:rustc-env=GEM_VERSION={version}");
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("../../build/icon.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../build/icon.ico").set("ProductName", "Gem Dungeon").set("FileDescription", "Gem Dungeon");
        if let Err(e) = r.compile() { println!("cargo:warning=no icon: {e}"); }
    }
}
