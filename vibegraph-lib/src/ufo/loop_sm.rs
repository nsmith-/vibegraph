//! Interned `loop_sm`: MadGraph's Standard Model UFO with its one-loop counterterms.
//!
//! The counterparts of [`super::sm`] for the model the one-loop engine reads. A single
//! compressed blob holds the pre-restriction tree-level model and the counterterm files
//! ([`ParsedLoopContent`]); the restriction cards are baked in as text.
//!
//! The tree-level part is `loop_sm`'s own and not the interned `sm`'s: it has the parameters
//! `MU_R` and `lhv` that the counterterms read, other variable names for the particles, and
//! the ghosts of its gluon vertex in the opposite order. At equal
//! parameters the two have the same tree amplitudes.
//!
//! The dev binary `gen_sm_blob` writes the assets (see [`regenerate`]).

use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::loaded::LoadedModel;
use super::loop_model::{LoopModel, LoopModelError, ParsedLoopContent};
use super::names::ParticleNaming;
use super::sm::{pack, unpack, write_assets, SMRestrict};
use super::ParsedModel;

/// The model's name in `import model`.
pub const NAME: &str = "loop_sm";

static BLOB: &[u8] = include_bytes!("loop_sm_assets/loop_sm_parsed.bin.zst");

/// What the blob holds.
#[derive(Serialize, Deserialize)]
struct Interned {
    tree: ParsedModel,
    loops: ParsedLoopContent,
}

fn interned() -> &'static Interned {
    static INTERNED: OnceLock<Interned> = OnceLock::new();
    INTERNED.get_or_init(|| unpack(BLOB))
}

/// The pre-restriction tree-level part.
pub fn parsed_model() -> &'static ParsedModel {
    &interned().tree
}

/// The counterterms.
pub fn parsed_content() -> &'static ParsedLoopContent {
    &interned().loops
}

/// The raw SLHA text of the restriction card `restrict_<variant>.dat`, or `None` for a
/// variant `loop_sm` has no card for; every variant there is now has one.
///
/// MadGraph has no `restrict_ckm_no_b_mass.dat`. CMS's gridpacks import `loop_sm` with it, and
/// the card here is the tree-level model's of that name with the `loop` block that each of
/// MadGraph's `loop_sm` cards adds to its tree-level counterpart. It is not a copy of a CMS
/// file.
pub fn restrict_card_text(restrict: SMRestrict) -> Option<&'static str> {
    Some(match restrict {
        SMRestrict::Default => include_str!("loop_sm_assets/restrict_default.dat"),
        SMRestrict::CMass => include_str!("loop_sm_assets/restrict_c_mass.dat"),
        SMRestrict::Ckm => include_str!("loop_sm_assets/restrict_ckm.dat"),
        SMRestrict::LeptonMasses => include_str!("loop_sm_assets/restrict_lepton_masses.dat"),
        SMRestrict::NoBMass => include_str!("loop_sm_assets/restrict_no_b_mass.dat"),
        SMRestrict::NoMasses => include_str!("loop_sm_assets/restrict_no_masses.dat"),
        SMRestrict::NoTauMass => include_str!("loop_sm_assets/restrict_no_tau_mass.dat"),
        SMRestrict::NoWidths => include_str!("loop_sm_assets/restrict_no_widths.dat"),
        SMRestrict::ZeromassCkm => include_str!("loop_sm_assets/restrict_zeromass_ckm.dat"),
        SMRestrict::CkmNoBMass => include_str!("loop_sm_assets/restrict_ckm_no_b_mass.dat"),
    })
}

/// The interned model with its counterterms, under a restriction it comes with
/// ([`restrict_card_text`]). Built afresh on each call.
pub fn loop_sm(restrict: SMRestrict) -> Option<LoopModel> {
    let tree = LoadedModel::interned_loop_sm(restrict, ParticleNaming::default())?;
    Some(over(&tree))
}

/// The interned counterterms over `tree`, which is the interned tree-level part.
pub(crate) fn over(tree: &LoadedModel) -> LoopModel {
    LoopModel::over(tree.model.clone(), parsed_content())
        .expect("the interned counterterms name what their own tree-level model defines")
}

/// Regenerate the interned assets from a UFO `loop_sm` directory into `out_dir` (the
/// committed `src/ufo/loop_sm_assets/`). A card MadGraph does not ship is left as it is.
pub fn regenerate(dir: &Path, out_dir: &Path) -> Result<(), LoopModelError> {
    let interned = Interned {
        tree: ParsedModel::parse(dir)?,
        loops: ParsedLoopContent::parse(dir)?,
    };
    let cards = (SMRestrict::ALL.into_iter()).filter(|v| v.ships_with_madgraph());
    write_assets(
        dir,
        out_dir,
        "loop_sm_parsed.bin.zst",
        &pack(&interned),
        cards,
    )?;
    Ok(())
}
