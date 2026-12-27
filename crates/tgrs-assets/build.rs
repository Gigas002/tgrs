//! Finds the shared assets, which `assets` links to (docs/DECISIONS.md).

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=assets");
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    let mut dir = root.join("assets");
    // Git for Windows checks a symbolic link out as a file with its target
    if dir.is_file() {
        let target = fs::read_to_string(&dir).expect("`assets` names its target");
        dir = root.join(target.trim());
    }
    println!("cargo::rustc-env=TGRS_ASSETS={}", dir.display());
}
