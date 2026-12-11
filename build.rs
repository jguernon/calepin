//! Windows only (the target, not the machine compiling): the icon and the
//! version inside calepin.exe (assets/windows/calepin.rc, compiled with
//! llvm-rc or $CALEPIN_RC). Does nothing for Linux, macOS or Android.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let racine = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let dossier = Path::new(&racine).join("assets/windows");
    for f in ["calepin.rc", "calepin.ico"] {
        println!("cargo:rerun-if-changed={}", dossier.join(f).display());
    }
    println!("cargo:rerun-if-env-changed=CALEPIN_RC");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut v: Vec<u64> = version.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    v.resize(3, 0);
    let sortie = Path::new(&std::env::var("OUT_DIR").unwrap()).join("calepin.res");
    let rc = std::env::var("CALEPIN_RC").unwrap_or_else(|_| "llvm-rc".into());
    let statut = Command::new(&rc)
        .arg(format!("/DCALEPIN_V1={}", v[0]))
        .arg(format!("/DCALEPIN_V2={}", v[1]))
        .arg(format!("/DCALEPIN_V3={}", v[2]))
        .arg(format!("/DCALEPIN_VERSION=\"{version}\""))
        .arg("/C")
        .arg("65001")
        .arg("/FO")
        .arg(&sortie)
        .arg(dossier.join("calepin.rc"))
        .status();
    match statut {
        // Only calepin.exe: calepin-serveur stays on Linux.
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bin=calepin={}", sortie.display()),
        r => println!("cargo:warning={rc}: Windows resources not compiled ({r:?}): no icon"),
    }
}
