// SPDX-License-Identifier: GPL-3.0-only
//! Compresses the embedded fonts (FR-PLT-03, NFR-15, ADR 0021): `tests/fonts/<name>.ttf` →
//! `$OUT_DIR/<name>.ttf.zz` (zlib), included by `src/embedded.rs`.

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
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fonts");
    let target = std::env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?;
    for name in FONTS {
        let font = source.join(format!("{name}.ttf"));
        println!("cargo:rerun-if-changed={}", font.display());
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&std::fs::read(&font)?)?;
        let compressed = encoder.finish()?;
        std::fs::write(
            Path::new(&target).join(format!("{name}.ttf.zz")),
            compressed,
        )?;
    }
    Ok(())
}
