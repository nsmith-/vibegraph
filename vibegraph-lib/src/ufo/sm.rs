//! Interned Standard Model UFO model.
//!
//! The SM model data is baked into the binary so that normal `cargo build`/`test`
//! never touch the `research/refs/mg5amcnlo` submodule. A single compressed blob
//! holds the pre-restriction parsed model ([`ParsedModel`]); the SM restrict cards
//! are baked in as raw SLHA text. [`sm_model`] deserializes the blob, applies
//! a variant's restrict card, and caches the resulting [`UFOModel`] per variant.
//!
//! To regenerate the blob after the submodule model changes, run the committed dev
//! binary `gen_sm_blob` (see [`regenerate`]).

use std::path::Path;
use std::sync::{Arc, OnceLock};

use serde::de::DeserializeOwned;
use serde::Serialize;

use super::identity::model_digest;
use super::loaded::{build_restricted, ModelNaming};
use super::slha::ParamCard;
use super::{ParsedModel, UFOModel, UfoError};

/// The SM restrict-card variants: the nine MadGraph ships with its SM UFO model,
/// and [`SMRestrict::CkmNoBMass`], which CMS genproductions adds to it.
///
/// Each selects one `restrict_*.dat` card (`import model sm-<variant>`), which
/// zeroes a set of parameters and prunes the corresponding zero-coupling vertices.
/// [`SMRestrict::Default`] is the plain `restrict_default.dat` (`import model sm`).
/// [`ships_with_madgraph`](SMRestrict::ships_with_madgraph) says which source a
/// card's bytes come from.
///
/// The `snake_case` variant name is the MadGraph restrict-suffix and card stem
/// (`restrict_<suffix>.dat`); the suffix ↔ variant round-trip
/// ([`suffix`](SMRestrict::suffix)/[`from_suffix`](SMRestrict::from_suffix)) is
/// derived by `strum` from the enum itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum SMRestrict {
    Default,
    CMass,
    Ckm,
    LeptonMasses,
    NoBMass,
    NoMasses,
    NoTauMass,
    NoWidths,
    ZeromassCkm,
    /// `restrict_ckm_no_b_mass.dat` as bundled in CMS genproductions' copy of
    /// `models/sm`: MadGraph's `restrict_ckm.dat` with `MB = ymb = 0` and the tau
    /// width `WTau` at 2.27e-12 (its `parameters.py` default; MadGraph's card has
    /// 0), so the four-flavour CKM model of `restrict_ckm` becomes five-flavour
    /// with a non-zero, unlocked tau width. MadGraph itself does not ship it.
    CkmNoBMass,
}

impl SMRestrict {
    /// All variants, in declaration order (parallel to the per-variant cache).
    pub const ALL: [SMRestrict; 10] = [
        SMRestrict::Default,
        SMRestrict::CMass,
        SMRestrict::Ckm,
        SMRestrict::LeptonMasses,
        SMRestrict::NoBMass,
        SMRestrict::NoMasses,
        SMRestrict::NoTauMass,
        SMRestrict::NoWidths,
        SMRestrict::ZeromassCkm,
        SMRestrict::CkmNoBMass,
    ];

    fn index(self) -> usize {
        SMRestrict::ALL.iter().position(|&v| v == self).unwrap()
    }

    /// This variant's MadGraph restrict-suffix (the `snake_case` variant name);
    /// `Default` → `"default"`. Inverse of [`from_suffix`](SMRestrict::from_suffix).
    pub fn suffix(self) -> &'static str {
        self.into()
    }

    /// Maps `import model sm-<suffix>` to a variant.
    ///
    /// A missing or empty suffix (`import model sm`) selects `Default`, as does the
    /// explicit `"default"`; an unrecognized suffix returns `None`.
    pub fn from_suffix(suffix: Option<&str>) -> Option<SMRestrict> {
        match suffix {
            None | Some("") => Some(SMRestrict::Default),
            Some(s) => s.parse().ok(),
        }
    }

    /// Whether this variant's card is a byte-for-byte copy of a `models/sm` card
    /// in MadGraph's own distribution, and so regenerated from and checked
    /// against the pinned `mg5amcnlo` submodule. A card that is not (only
    /// [`SMRestrict::CkmNoBMass`]) is vendored from its own source and pinned by
    /// its SHA-256 instead.
    pub fn ships_with_madgraph(self) -> bool {
        !matches!(self, SMRestrict::CkmNoBMass)
    }

    /// The raw SLHA text of this variant's restrict card (baked into the binary).
    pub fn restrict_card_text(self) -> &'static str {
        match self {
            SMRestrict::Default => include_str!("sm_assets/restrict_default.dat"),
            SMRestrict::CMass => include_str!("sm_assets/restrict_c_mass.dat"),
            SMRestrict::Ckm => include_str!("sm_assets/restrict_ckm.dat"),
            SMRestrict::LeptonMasses => include_str!("sm_assets/restrict_lepton_masses.dat"),
            SMRestrict::NoBMass => include_str!("sm_assets/restrict_no_b_mass.dat"),
            SMRestrict::NoMasses => include_str!("sm_assets/restrict_no_masses.dat"),
            SMRestrict::NoTauMass => include_str!("sm_assets/restrict_no_tau_mass.dat"),
            SMRestrict::NoWidths => include_str!("sm_assets/restrict_no_widths.dat"),
            SMRestrict::ZeromassCkm => include_str!("sm_assets/restrict_zeromass_ckm.dat"),
            SMRestrict::CkmNoBMass => include_str!("sm_assets/restrict_ckm_no_b_mass.dat"),
        }
    }
}

/// The compressed, serialized pre-restriction SM [`ParsedModel`] blob.
static SM_PARSED_BLOB: &[u8] = include_bytes!("sm_assets/sm_parsed.bin.zst");

/// An interned SM variant's restricted parsed model and its digest, computed
/// once per variant. [`sm_digest`] and [`sm_model`] both read this one value, so
/// the digest always describes the model that is built.
fn sm_restricted(restrict: SMRestrict) -> &'static (Arc<ParsedModel>, String) {
    static CACHE: [OnceLock<(Arc<ParsedModel>, String)>; SMRestrict::ALL.len()] =
        [const { OnceLock::new() }; SMRestrict::ALL.len()];

    CACHE[restrict.index()].get_or_init(|| {
        let card: ParamCard = restrict
            .restrict_card_text()
            .parse()
            .expect("parse interned SM restrict card");
        let mut parsed = sm_parsed().clone();
        parsed
            .apply_restriction(&card)
            .expect("apply interned SM restrict card");
        let digest = model_digest(&parsed);
        (Arc::new(parsed), digest)
    })
}

/// The digest identifying an interned SM variant.
///
/// Over the variant's *restricted* parsed model, so it separates two builds whose
/// restrict cards were regenerated with different contents under the same name —
/// while ignoring anything that does not survive parsing.
pub(crate) fn sm_digest(restrict: SMRestrict) -> &'static str {
    &sm_restricted(restrict).1
}

/// An interned SM variant's parsed model with its restrict card applied: what
/// [`sm_model`] is built from and [`sm_digest`] hashes.
pub(crate) fn sm_restricted_parsed(restrict: SMRestrict) -> Arc<ParsedModel> {
    sm_restricted(restrict).0.clone()
}

/// zstd + bincode serialization of interned model data.
///
/// Shared by the runtime loader and the `gen_sm_blob` dev binary so both agree
/// on the on-disk format.
pub(super) fn pack(data: &impl Serialize) -> Vec<u8> {
    let raw = bincode::serialize(data).expect("serialize interned model data");
    zstd::encode_all(raw.as_slice(), 19).expect("zstd-compress interned model data")
}

/// The inverse of [`pack`].
pub(super) fn unpack<T: DeserializeOwned>(blob: &[u8]) -> T {
    let raw = zstd::decode_all(blob).expect("zstd-decompress an interned model blob");
    bincode::deserialize(&raw).expect("deserialize an interned model blob")
}

/// The shared pre-restriction parsed model, deserialized once.
fn sm_parsed() -> &'static ParsedModel {
    static PARSED: OnceLock<ParsedModel> = OnceLock::new();
    PARSED.get_or_init(|| unpack(SM_PARSED_BLOB))
}

/// A copy of the interned pre-restriction SM, for callers that need a model the baked
/// restrict variants do not cover — deriving a deliberately altered model to test how
/// the rest of the pipeline reacts to it, for instance. Restricting it with
/// [`ParsedModel::into_model`] reproduces exactly what [`sm_model`] caches.
pub fn sm_parsed_model() -> ParsedModel {
    sm_parsed().clone()
}

/// The interned Standard Model, restricted per `restrict` and cached per variant.
///
/// Deserializes the baked blob and applies the variant's restrict card (parameter
/// zeroing + zero-coupling vertex pruning + topology rebuild), matching
/// `UFOModel::load(sm_dir, Some(restrict_card))` bit-for-bit. Each variant is a
/// distinct pruned model, cached behind its own `OnceLock` and shared cheaply via
/// `Arc`.
pub fn sm_model(restrict: SMRestrict) -> Arc<UFOModel> {
    static CACHE: [OnceLock<Arc<UFOModel>>; SMRestrict::ALL.len()] =
        [const { OnceLock::new() }; SMRestrict::ALL.len()];

    CACHE[restrict.index()]
        .get_or_init(|| {
            let model = build_restricted(&sm_restricted(restrict).0, &ModelNaming::interned_sm())
                .expect("build interned SM model");
            Arc::new(model)
        })
        .clone()
}

/// Regenerate the interned SM assets from a UFO `sm` model directory.
///
/// Used by the `gen_sm_blob` dev binary: parses `sm_dir` with the crate's own
/// [`ParsedModel::parse`], writes the compressed blob and the restrict cards MadGraph
/// ships ([`SMRestrict::ships_with_madgraph`]) into `out_dir` (the committed
/// `src/ufo/sm_assets/` tree). A vendored card is not in `sm_dir` and is left as it
/// is. Normal builds only read these via `include_bytes!`/`include_str!`; the
/// submodule is needed only here.
pub fn regenerate(sm_dir: &Path, out_dir: &Path) -> Result<(), UfoError> {
    let blob = pack(&ParsedModel::parse(sm_dir)?);
    let cards = (SMRestrict::ALL.into_iter()).filter(|v| v.ships_with_madgraph());
    write_assets(sm_dir, out_dir, "sm_parsed.bin.zst", &blob, cards)
}

/// Write `blob` under `blob_name` into `out_dir`, and beside it a byte-for-byte copy of the
/// restriction card of each of `cards` in `model_dir`.
pub(super) fn write_assets(
    model_dir: &Path,
    out_dir: &Path,
    blob_name: &str,
    blob: &[u8],
    cards: impl Iterator<Item = SMRestrict>,
) -> Result<(), UfoError> {
    let io = |path: &Path| {
        let file = path.display().to_string();
        move |cause| UfoError::Io { file, cause }
    };
    std::fs::create_dir_all(out_dir).map_err(io(out_dir))?;
    let blob_path = out_dir.join(blob_name);
    std::fs::write(&blob_path, blob).map_err(io(&blob_path))?;
    for variant in cards {
        let card = format!("restrict_{}.dat", variant.suffix());
        let source = model_dir.join(&card);
        std::fs::copy(&source, out_dir.join(&card)).map_err(io(&source))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_variants_load_and_cache() {
        for v in SMRestrict::ALL {
            let a = sm_model(v);
            let b = sm_model(v);
            assert!(Arc::ptr_eq(&a, &b), "{v:?} should be cached (same Arc)");
            assert!(!a.particles.is_empty());
            assert!(!a.vertices.is_empty());
        }
    }

    #[test]
    fn suffix_mapping_round_trips() {
        // Every variant round-trips through its `snake_case` suffix, and suffixes are
        // distinct (so the mapping is a bijection).
        let mut seen = std::collections::HashSet::new();
        for v in SMRestrict::ALL {
            let s = v.suffix();
            assert!(seen.insert(s), "duplicate suffix {s:?}");
            assert_eq!(SMRestrict::from_suffix(Some(s)), Some(v));
        }

        // The default card has no suffix in `import model sm`, and `default` is explicit.
        assert_eq!(SMRestrict::from_suffix(None), Some(SMRestrict::Default));
        assert_eq!(SMRestrict::from_suffix(Some("")), Some(SMRestrict::Default));
        assert_eq!(SMRestrict::Default.suffix(), "default");

        assert_eq!(SMRestrict::from_suffix(Some("bogus")), None);
    }
}
