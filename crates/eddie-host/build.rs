use std::{env, fs, path::PathBuf};
fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("adapter.mjs");
    let file = root.join(".otto/adapter.mjs");
    println!("cargo:rerun-if-changed={}", root.join(".otto").display());
    for name in [
        "otto.lock.json",
        "apps/otto-host/bun.lock",
        "apps/otto-host/host.mjs",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(name).display());
    }
    if !file.exists() {
        fs::write(output, []).unwrap();
        return;
    }
    use sha2::{Digest, Sha256};
    let mut checksum = Sha256::new();
    for name in [
        "otto.lock.json",
        "apps/otto-host/bun.lock",
        "apps/otto-host/host.mjs",
    ] {
        checksum.update(fs::read(root.join(name)).unwrap());
    }
    let data = fs::read(&file).unwrap();
    checksum.update(&data);
    assert_eq!(
        format!("{:x}", checksum.finalize()),
        fs::read_to_string(file.with_extension("sha256")).unwrap(),
        "Run python3 apps/otto-host/prepare.py again"
    );
    fs::write(output, data).unwrap();
}
