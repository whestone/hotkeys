// Die mit Rust (x86_64-pc-windows-gnu) mitgelieferte MinGW-Toolchain enthält keine
// libshlwapi.a, die von egui (über das Crate `webbrowser`) benötigt wird.
// GNU ld kann aber direkt gegen eine DLL linken – daher legen wir shlwapi.dll in
// einen eigenen Suchordner. Mit der MSVC-Toolchain ist das nicht nötig.
fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.ends_with("windows-gnu") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("implib");
    std::fs::create_dir_all(&out).unwrap();
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let src = std::path::Path::new(&sysroot).join("System32").join("shlwapi.dll");
    if std::fs::copy(&src, out.join("shlwapi.dll")).is_ok() {
        println!("cargo:rustc-link-search=native={}", out.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}
