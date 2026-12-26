//! Gives Warlords.exe its icon. Does nothing for other systems.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=windows/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let (rc, obj) = (format!("{out}/icon.rc"), format!("{out}/icon.o"));
    std::fs::write(&rc, "1 ICON \"windows/icon.ico\"\n").unwrap();
    let windres = std::env::var("WINDRES").unwrap_or("x86_64-w64-mingw32-windres".into());
    match Command::new(&windres).args(["--use-temp-file", &rc, "-O", "coff", "-o", &obj]).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={obj}"),
        e => println!("cargo:warning=no icon: {windres} did not work ({e:?})"),
    }
}
