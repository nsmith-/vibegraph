//! The version of how the UFO reader turns a model directory and its restrict
//! card into a [`ParsedModel`](super::ParsedModel).
//!
//! Diagram and integrate artifacts embed the restricted model as the writing
//! build read it, and their model digest is taken over those embedded bytes, so
//! nothing re-reads the UFO on load. A reader change, including a fix, leaves an
//! old artifact agreeing with itself on every digest and its amplitude probe.
//! The artifacts therefore record [`MODEL_READER_VERSION`] and refuse any other.

/// The version of what [`ParsedModel::load_restricted`](super::ParsedModel)
/// makes of a UFO directory and restrict card: every field of the restricted
/// [`ParsedModel`](super::ParsedModel), as parsing the Python sources and
/// applying the restriction produce it. A change to any of them, including a
/// fix, must bump it: an artifact embeds the model its writer read, and only
/// this version tells a reader that the same directory now reads differently.
///
/// The exception is a change that leaves every affected embedded model
/// recognisable from its own fields, and a check where artifacts rebuild their
/// model that refuses those by name. The artifacts of every other model then stay
/// readable, and none of an affected one is read silently. There is one: the reader
/// adds the antiparticle a UFO names only through its particle's `antiname`, and
/// [`UfoError::NoAntiparticle`](super::UfoError::NoAntiparticle) refuses a model
/// without it. A change that turns a model from read to refused moves no reading and
/// needs no bump, but an artifact of such a model written before it still loads.
///
/// The known-answer test `model_reader_output_matches_the_pinned_version` pins
/// the restricted models of the repository's authored toy UFOs, an edited copy
/// of `vibegraph_toy_UFO` that adds the reader's spelling variants, another that
/// adds a particle with an undeclared antiparticle, and the vendored SMEFTsim under
/// two restrict cards to this version. A reader change that moves none of them is
/// not seen there.
///
/// The interned SM is not read through this path at run time: it is a committed
/// [`ParsedModel`](super::ParsedModel) blob, and the banked layer's
/// `check-sm-blob` task is what fails when a reader change would rewrite it.
///
/// `1`: the reader of v0.2.3, which takes a particle as a Goldstone when any
/// of `goldstoneboson`, `GoldstoneBoson` or `goldstone` is true. Artifacts
/// written before this version was recorded were all written by it: an earlier
/// reader's are refused by their enumeration version.
pub const MODEL_READER_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::ufo::identity::model_digest;
    use crate::ufo::ParsedModel;

    /// The particles the edited toy appends to `particles.py`: a scalar per
    /// Goldstone spelling the reader accepts, true, and one carrying every
    /// spelling false.
    const EDITED_PARTICLES: &str = "
gs1 = Particle(pdg_code=9000251, name='gs1', antiname='gs1', spin=1, color=1,
               mass=Param.ZERO, width=Param.ZERO, texname='gs1', antitexname='gs1',
               charge=0, GhostNumber=0, goldstoneboson=True)

gs2 = Particle(pdg_code=9000252, name='gs2', antiname='gs2', spin=1, color=1,
               mass=Param.ZERO, width=Param.ZERO, texname='gs2', antitexname='gs2',
               charge=0, GhostNumber=0, GoldstoneBoson=True)

gs3 = Particle(pdg_code=9000253, name='gs3', antiname='gs3', spin=1, color=1,
               mass=Param.ZERO, width=Param.ZERO, texname='gs3', antitexname='gs3',
               charge=0, GhostNumber=0, goldstone=True)

gs4 = Particle(pdg_code=9000254, name='gs4', antiname='gs4', spin=1, color=1,
               mass=Param.ZERO, width=Param.ZERO, texname='gs4', antitexname='gs4',
               charge=0, GhostNumber=0, goldstoneboson=False, GoldstoneBoson=False,
               goldstone=False)
";

    /// A complex scalar whose antiparticle only its `antiname` names.
    const UNDECLARED_ANTIPARTICLE: &str = "
uscl = Particle(pdg_code=9000255, name='uscl', antiname='uscl~', spin=1, color=1,
                mass=Param.ZERO, width=Param.ZERO, texname='uscl', antitexname='uscl~',
                charge=0, GhostNumber=0)
";

    /// The models the known answers are read from.
    #[derive(Clone, Copy, Debug)]
    enum Source {
        /// An authored toy UFO under `validation/ufo`, with its default
        /// restriction (none for a toy with no `restrict_default.dat`), or the
        /// named restrict card in its directory.
        Toy(&'static str, Option<&'static str>),
        /// `vibegraph_toy_UFO` copied to a scratch directory with
        /// this text appended to its `particles.py`, under `restrict_all.dat`.
        EditedToy(&'static str),
        /// The vendored SMEFTsim under a restrict card, given relative to the
        /// repository root.
        Smeft(&'static str),
    }

    /// Each source and the [`model_digest`] of its restricted model at
    /// [`PINNED_MODEL_READER_VERSION`].
    const KNOWN_ANSWERS: &[(Source, &str)] = &[
        (
            Source::Toy("vibegraph_toy_UFO", Some("restrict_all.dat")),
            "5b9913328f01b4726d16610b7166231d6404811ef9c1a7a3c4a64d28e32a0b61",
        ),
        (
            Source::Toy("vibegraph_toy_UFO", Some("restrict_dcolor.dat")),
            "43c0a7e27e7d05cc1520d49255a8ab6e7116831571a60b6825a1e71f40140e92",
        ),
        (
            Source::Toy("vibegraph_toy_color_UFO", Some("restrict_all.dat")),
            "f9dce3e42a31a689ad71d81ae13d7ec66cfb33592a8e8513acc582dfc6c32f2c",
        ),
        (
            Source::Toy("vibegraph_toy_cpodd_UFO", None),
            "d27081248f9f13c87ce6274b07db0773a4001bd83a6ca548ed39a28dbf519781",
        ),
        (
            Source::Toy("vibegraph_toy_fnv_UFO", None),
            "8b2f3366b17fa7863caa8e6ecf4d0d282792fc260f0d36664db11a1a256884b1",
        ),
        (
            Source::Toy("vibegraph_toy_majorana_UFO", None),
            "494c1c67a19193d911b3928dbf442ee67820187611b962814fd6ec05f7fc4f53",
        ),
        (
            Source::Toy("vibegraph_toy_names_UFO", None),
            "e2ac5f469f1dd705fdaafb04a9fa140f34f796926f544d7e2e2243893908f8e1",
        ),
        (
            Source::Toy("vibegraph_toy_negorder_UFO", None),
            "7006e7eac6dd03759681c9ba71dad32fe6763001289774a3edfc6a84dba991fb",
        ),
        (
            Source::Toy("vibegraph_toy_weighted_UFO", None),
            "fe8fe5609c045e0b191479c0f830f59d2ccf25b3e1377378850015b2ca94e734",
        ),
        (
            Source::EditedToy(EDITED_PARTICLES),
            "8c7dc0856b41a6c499fde5e08cd0e9cc55925178a7d14e2a2d9b98f3536d4283",
        ),
        (
            Source::EditedToy(UNDECLARED_ANTIPARTICLE),
            "8443fb6e97dcf5cb2161990bd4d597c98eb326cc9ea9209773f79a5ba2c31b89",
        ),
        (
            Source::Smeft("validation/madgraph/cards/smeft/restrict_vg_c4l.dat"),
            "64f15c353164e5193e901439246b37eda09a9d784a39751d554b9bfe9752b31c",
        ),
        (
            Source::Smeft(
                "validation/ufo/SMEFTsim_topU3l_MwScheme_UFO/restrict_SMlimit_massless.dat",
            ),
            "d2699795f9cd0c2760352fe89d241b2b5d08be81d63bc96bd8af0267cf988466",
        ),
    ];

    /// The [`MODEL_READER_VERSION`] the digests of [`KNOWN_ANSWERS`] were
    /// recorded at.
    const PINNED_MODEL_READER_VERSION: u32 = 1;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// `vibegraph_toy_UFO` copied into `dir` with `appended` at the end of its
    /// `particles.py`.
    fn edited_toy(dir: &Path, appended: &str) -> PathBuf {
        let source = repo_root().join("validation/ufo/vibegraph_toy_UFO");
        let model = dir.join("vibegraph_toy_edited_UFO");
        std::fs::create_dir_all(&model).unwrap();
        for entry in std::fs::read_dir(&source).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                std::fs::copy(entry.path(), model.join(entry.file_name())).unwrap();
            }
        }
        let particles = model.join("particles.py");
        let mut text = std::fs::read_to_string(&particles).unwrap();
        text.push_str(appended);
        std::fs::write(&particles, text).unwrap();
        model
    }

    fn read(source: Source, scratch: &Path) -> ParsedModel {
        let root = repo_root();
        match source {
            Source::Toy(name, card) => {
                let dir = root.join("validation/ufo").join(name);
                let card = card.map(|c| dir.join(c));
                ParsedModel::load_restricted(&dir, card.as_deref())
            }
            Source::EditedToy(appended) => {
                let dir = edited_toy(scratch, appended);
                ParsedModel::load_restricted(&dir, Some(&dir.join("restrict_all.dat")))
            }
            Source::Smeft(card) => ParsedModel::load_restricted(
                &root.join("validation/ufo/SMEFTsim_topU3l_MwScheme_UFO"),
                Some(&root.join(card)),
            ),
        }
        .unwrap_or_else(|e| panic!("read {source:?}: {e}"))
    }

    /// What the reader makes of a fixed set of model directories is what it
    /// made at [`MODEL_READER_VERSION`]: an artifact's reader version says
    /// which reading its embedded model is only while every change to that
    /// reading bumps it.
    ///
    /// Cannot detect a reader change that moves no model in the set, nor a
    /// change to the interned SM blob (see [`MODEL_READER_VERSION`]).
    #[test]
    fn model_reader_output_matches_the_pinned_version() {
        let scratch = tempfile::tempdir().unwrap();
        let mut mismatches = Vec::new();
        let mut edited_goldstones = None;
        for &(source, pinned) in KNOWN_ANSWERS {
            let model = read(source, scratch.path());
            let digest = model_digest(&model);
            if digest != pinned {
                mismatches.push(format!("{source:?}: {digest} (pinned {pinned:?})"));
            }
            if let Source::EditedToy(EDITED_PARTICLES) = source {
                edited_goldstones = Some(["gs1", "gs2", "gs3", "gs4"].map(|name| {
                    model
                        .particles
                        .values()
                        .find(|p| p.name == name)
                        .unwrap_or_else(|| panic!("the edited toy keeps {name}"))
                        .is_goldstone
                }));
            }
        }
        assert!(
            mismatches.is_empty(),
            "the UFO reader's output changed at MODEL_READER_VERSION {MODEL_READER_VERSION}:\n{}\n\
             If the change is intended, bump MODEL_READER_VERSION and record every digest \
             printed here in KNOWN_ANSWERS, with PINNED_MODEL_READER_VERSION set to the new \
             version, in the same change: artifacts written before it embed a model this \
             build would read differently, and the version is what refuses them.",
            mismatches.join("\n")
        );
        assert_eq!(
            PINNED_MODEL_READER_VERSION, MODEL_READER_VERSION,
            "MODEL_READER_VERSION was bumped with the known answers unchanged: a bump records \
             a change to the reader's output, so re-pin KNOWN_ANSWERS with \
             PINNED_MODEL_READER_VERSION in the same change"
        );
        assert_eq!(
            edited_goldstones,
            Some([true, true, true, false]),
            "the edited toy reaches each Goldstone spelling, true and false"
        );
    }
}
