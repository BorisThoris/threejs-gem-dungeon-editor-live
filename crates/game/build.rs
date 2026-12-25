//! Tells the title page which version this is, gives the Windows executable its icon, and tells the others that Steam's library lies beside
//! them: only Windows looks there by itself.
fn main() {
    // package.json holds the one number that goes up with every version put online: Cargo.toml's would have every crate built anew.
    println!("cargo:rerun-if-changed=../../package.json");
    let text = std::fs::read_to_string("../../package.json").expect("package.json holds the version");
    let version = text.split("\"version\":").nth(1).and_then(|t| t.split('"').nth(1)).expect("package.json names a version");
    println!("cargo:rustc-env=GEM_VERSION={version}");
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
    #[cfg(not(windows))]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && let Err(e) = icon_from_elsewhere() { println!("cargo:warning=no icon: {e}"); }
}

/// Microsoft's own tool for it does not run here. The other one makes something the linker takes as well.
#[cfg(not(windows))]
fn icon_from_elsewhere() -> std::io::Result<()> {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let icon = std::fs::canonicalize("../../build/icon.ico")?;
    std::fs::write(out.join("icon.rc"), format!("1 ICON \"{}\"\n", icon.display()))?;
    let done = std::process::Command::new("x86_64-w64-mingw32-windres").arg(out.join("icon.rc")).args(["-O", "coff", "-o"]).arg(out.join("icon.o")).status()?;
    if !done.success() { return Err(std::io::Error::other("windres will not")); }
    println!("cargo:rustc-link-arg-bins={}", out.join("icon.o").display());
    Ok(())
}
