use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/lib.rs");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let status = Command::new(env::var_os("RUSTC").expect("Cargo sets RUSTC"))
        .args([
            "--edition=2024",
            "--crate-type=cdylib",
            "--target=wasm32-unknown-unknown",
            "-C",
            "opt-level=s",
            "-C",
            "strip=symbols",
            "-C",
            "panic=abort",
            "src/lib.rs",
            "-o",
        ])
        .arg(output.join("hollow_crown.wasm"))
        .status()
        .expect("could not run rustc");
    assert!(
        status.success(),
        "WebAssembly build failed. Run rustup target add wasm32-unknown-unknown"
    );
}
