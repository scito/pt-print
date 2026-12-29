// SPDX-License-Identifier: GPL-3.0-only
//! Compresses the embedded files with zlib (NFR-15, ADR 0021): the fonts (FR-PLT-03)
//! `tests/fonts/<name>.ttf` → `$OUT_DIR/<name>.ttf.zz`, included by `src/embedded.rs`, and the
//! names of the symbols (FR-INF-03) `data/symbols.tsv` → `$OUT_DIR/symbols.tsv.zz`, included by
//! `src/symbols.rs`.

use std::error::Error;
use std::io::Write;
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;

const FONTS: [&str; 12] = [
    "Roboto-Regular",
    "Roboto-Bold",
    "Roboto-Italic",
    "Roboto-BoldItalic",
    "RobotoMono-Regular",
    "RobotoMono-Bold",
    "RobotoMono-Italic",
    "RobotoMono-BoldItalic",
    "NotoSansSymbols2-Regular",
    "NotoSansSymbols-Regular",
    "NotoSansMath-Regular",
    "NotoEmoji",
];

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?;
    let target = Path::new(&target);
    for name in FONTS {
        let file = format!("{name}.ttf");
        compress(&root.join("tests/fonts").join(&file), target, &file)?;
    }
    compress(&root.join("data/symbols.tsv"), target, "symbols.tsv")
}

/// Writes `source` compressed to `<target>/<name>.zz`.
fn compress(source: &Path, target: &Path, name: &str) -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={}", source.display());
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&std::fs::read(source)?)?;
    std::fs::write(target.join(format!("{name}.zz")), encoder.finish()?)?;
    Ok(())
}
