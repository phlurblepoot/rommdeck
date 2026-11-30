//! Compiles the bundled emulator catalog (`data/catalog/{platforms,emulators}/*.yaml`)
//! into one JSON bundle in `OUT_DIR`, which `rd_emu::catalog` embeds. YAML syntax
//! errors fail the build; the schema is validated by `Catalog::bundled()` (and its tests).

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let catalog = manifest.join("../../../data/catalog");
    println!("cargo:rerun-if-changed={}", catalog.display());
    let mut bundle = Vec::new();
    for kind in ["platforms", "emulators"] {
        let dir = catalog.join(kind);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
            .map(|entry| entry.expect("catalog directory entry").path())
            .filter(|p| is_yaml(p))
            .collect();
        files.sort();
        for path in files {
            println!("cargo:rerun-if-changed={}", path.display());
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
            let doc: serde_json::Value = serde_yaml_ng::from_str(&text)
                .unwrap_or_else(|e| panic!("{} is not valid YAML: {e}", path.display()));
            let name = path.file_name().expect("file name").to_string_lossy();
            bundle.push(serde_json::json!({ "path": format!("{kind}/{name}"), "doc": doc }));
        }
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("catalog.json");
    fs::write(
        &out,
        serde_json::to_string(&bundle).expect("serialise the catalog"),
    )
    .unwrap_or_else(|e| panic!("cannot write {}: {e}", out.display()));
}

fn is_yaml(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e == "yaml" || e == "yml")
}
