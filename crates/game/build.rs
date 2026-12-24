//! Gives the Windows executable its icon, and tells the others that Steam's library lies beside them: only Windows looks there by itself.
fn main() {
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    if std::env::var_os("CARGO_FEATURE_STEAM").is_some() {
        match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
            Ok("linux") => println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN"),
            Ok("macos") => println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path"),
            _ => {}
        }
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("../../build/icon.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../build/icon.ico").set("ProductName", "Gem Dungeon").set("FileDescription", "Gem Dungeon");
        if let Err(e) = r.compile() { println!("cargo:warning=no icon: {e}"); }
    }
}
