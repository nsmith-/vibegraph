//! Regenerate the interned Standard Model assets: `src/ufo/sm_assets/` from MadGraph's
//! `models/sm`, and `src/ufo/loop_sm_assets/` from `models/loop_sm`.
//!
//! Reads the UFO models from the `research/refs/mg5amcnlo` submodule, parses them
//! with the crate's own parser, and writes the compressed pre-restriction blobs plus
//! the restrict cards MadGraph ships into the committed source tree (a card vendored
//! from elsewhere, such as `restrict_ckm_no_b_mass.dat`, is left untouched). Normal
//! builds only `include_bytes!`/`include_str!` those files; this binary is the only
//! thing that reads the submodule.
//!
//! Run after the submodule's models change:
//!
//! ```text
//! cargo run -p vibegraph-lib --bin gen_sm_blob
//! # or with explicit paths, `models` holding sm/ and loop_sm/, `out` the two asset trees:
//! cargo run -p vibegraph-lib --bin gen_sm_blob -- <models> <out>
//! ```

use std::fmt::Display;
use std::path::{Path, PathBuf};

use vibegraph::ufo::{loop_sm, sm};

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let models = args
        .next()
        .unwrap_or_else(|| manifest.join("../research/refs/mg5amcnlo/models"));
    let out = args.next().unwrap_or_else(|| manifest.join("src/ufo"));

    if !models.join("sm").exists() {
        eprintln!(
            "no UFO models at {}\nRun: git submodule update --init --recursive",
            models.display()
        );
        std::process::exit(1);
    }
    let (dir, assets) = (models.join("sm"), out.join("sm_assets"));
    report(&assets, sm::regenerate(&dir, &assets));
    let (dir, assets) = (models.join(loop_sm::NAME), out.join("loop_sm_assets"));
    report(&assets, loop_sm::regenerate(&dir, &assets));
}

fn report(assets: &Path, result: Result<(), impl Display>) {
    match result {
        Ok(()) => println!("wrote {}", assets.display()),
        Err(e) => {
            eprintln!("gen_sm_blob failed: {e}");
            std::process::exit(1);
        }
    }
}
