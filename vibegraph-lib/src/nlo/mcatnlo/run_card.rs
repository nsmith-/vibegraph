//! The matched cross section of a run card.
//!
//! With `ickkw = 3` the Born processes of several jet multiplicities are merged: each is
//! a [`FksProcess`] and an integrand of its own, put [side by side](Multiplicities).

use std::collections::BTreeMap;
use std::sync::Arc;

use thiserror::Error;

use super::integrand::{Folding, MatchedIntegrand, MatchedSettings, TrainedEvents};
use super::start::{BornLevel, FromKinematics, StartingScales};
use crate::coupling::alphas::AlphaSSource;
use crate::diagrams::DiagramSet;
use crate::lhef::LhefError;
use crate::nlo::events::artifact::Merging as MergedSample;
use crate::nlo::fks::integrand::{
    Beams, ConstantScales, FksIntegrand, FksIntegrandError, OtherBorns, ScaleChoice, Scales,
    Settings, Survey,
};
use crate::nlo::fks::point::{FksError, FksProcess};
use crate::nlo::fxfx::sample::{Multiplicities, MultiplicitiesError};
use crate::nlo::fxfx::weights::{HalfTransverseMass, Merging, MergingError, MergingSettings};
use crate::nlo::integrand::run_card::{
    fixed_scales, merging_settings, FixedScales, UnsupportedRunCard,
};
use crate::nlo::virtuals::VirtualProvider;
use crate::pdf::PdfMember;
use crate::proton::ProtonBeams;
use crate::runcard::{BeamMode, RunCard};
use crate::ufo::EvaluatedModel;

/// Why a run card has no matched cross section.
#[derive(Debug, Error)]
pub enum MatchedRunError {
    #[error(transparent)]
    Card(#[from] UnsupportedRunCard),
    #[error("events matched to a shower are generated at proton beams only; set lpp1 = lpp2 = 1")]
    Beams,
    #[error(
        "the beams have different factorisation scales, dsqrt_q2fact1 = {0} and dsqrt_q2fact2 = \
         {1} GeV; a matched cross section has one"
    )]
    FactorisationScales(f64, f64),
    #[error(transparent)]
    Integrand(#[from] FksIntegrandError),
    #[error(transparent)]
    Events(#[from] LhefError),
    #[error(transparent)]
    Process(#[from] FksError),
    #[error("the merging: {0}")]
    Merging(#[from] MergingError),
    #[error(transparent)]
    Multiplicities(#[from] MultiplicitiesError),
    /// Their sum counts the radiation they share twice.
    #[error(
        "the process card has Born processes with {0:?} outgoing partons, which only a merged \
         run adds up; set ickkw = 3 and ptj, or keep the lines of one multiplicity"
    )]
    Unmerged(Vec<usize>),
    #[error(
        "the process card has Born processes with {0:?} outgoing partons; merging takes one \
         colourless final state with consecutive numbers of partons"
    )]
    NotConsecutive(Vec<usize>),
}

/// Where the scales of a matched run come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MatchedScales {
    /// From the run card.
    Fixed(Scales),
    /// From the clustering of each point (`ickkw = 3`).
    Clustered(MergingSettings),
}

/// The settings of `rc` that a matched run reads before its densities, or why it cannot
/// honour them.
pub fn matched_scales(rc: &RunCard) -> Result<MatchedScales, MatchedRunError> {
    let scales = if rc.merges_next_to_leading() {
        MatchedScales::Clustered(merging_settings(rc)?)
    } else {
        let FixedScales { mu_r, mu_f } = fixed_scales(rc)?;
        if rc.beam_mode() == BeamMode::Proton && mu_f[0] != mu_f[1] {
            return Err(MatchedRunError::FactorisationScales(mu_f[0], mu_f[1]));
        }
        MatchedScales::Fixed(Scales {
            mu_r,
            mu_f: mu_f[0],
        })
    };
    if rc.beam_mode() != BeamMode::Proton {
        return Err(MatchedRunError::Beams);
    }
    Ok(scales)
}

/// The Born and real processes of `sets`, one entry per number of outgoing legs from the
/// fewest up.
///
/// # Errors
///
/// What [`FksProcess::folded`] refuses; more than one multiplicity without merging, or
/// multiplicities that are not consecutive.
pub fn matched_processes(
    sets: &[DiagramSet],
    evaluated: &EvaluatedModel,
    provider: &dyn VirtualProvider,
    rc: &RunCard,
) -> Result<Vec<FksProcess>, MatchedRunError> {
    let mut by_legs: BTreeMap<usize, Vec<DiagramSet>> = BTreeMap::new();
    for set in sets.iter().filter(|set| !set.diagrams.is_empty()) {
        let legs = set.particles_out.len();
        by_legs.entry(legs).or_default().push(set.clone());
    }
    let model = evaluated.model();
    let coloured = |name: &String| {
        let id = model.particle_id(name);
        id.is_some_and(|id| model.particle(id).color != 1)
    };
    let partons: Vec<usize> = by_legs
        .values()
        .map(|sets| sets[0].particles_out.iter().filter(|p| coloured(p)).count())
        .collect();
    if partons.len() > 1 && !rc.merges_next_to_leading() {
        return Err(MatchedRunError::Unmerged(partons));
    }
    if partons.windows(2).any(|n| n[1] != n[0] + 1) {
        return Err(MatchedRunError::NotConsecutive(partons));
    }
    let processes = by_legs
        .values()
        .map(|sets| FksProcess::folded(sets, evaluated, provider));
    Ok(processes.collect::<Result<_, _>>()?)
}

/// Outgoing in the Borns of `process`, which all have as many.
fn partons(process: &FksProcess) -> usize {
    (process.borns().iter())
        .map(|born| born.outgoing_partons())
        .max()
        .unwrap_or_default()
}

/// What the events of a run record of its merging; `None` without one.
pub fn merged_sample(processes: &[FksProcess], rc: &RunCard) -> Option<MergedSample> {
    rc.merges_next_to_leading().then(|| MergedSample {
        ptj: rc.float("ptj"),
        max_multiplicity: processes.iter().map(partons).max().unwrap_or_default() as u32,
    })
}

/// What a matched integrand learns before it is integrated.
const SURVEY: Survey = Survey {
    points: 1000,
    rounds: 4,
    one_loop_points: 200,
};

/// The share of the S points of an integration that evaluate the one-loop amplitude: near
/// where time times variance is least, which is broad. The amplitude takes about 1 ms with
/// one parton in the Born and 10 to 60 ms with two, against 0.1 and 0.3 ms for the rest of
/// a point, and its fitted stand-in is off by some 0.07 and 0.2 of the Born.
pub(in crate::nlo) fn virtual_share(partons: usize) -> f64 {
    if partons < 2 {
        0.02
    } else {
        0.01
    }
}

impl<'a> Multiplicities<MatchedIntegrand<'a>> {
    /// [Train](MatchedIntegrand::train) the integrand of every multiplicity.
    pub fn train(&mut self, seed: u64) {
        for member in self.members_mut() {
            member.train(SURVEY, seed);
        }
    }

    /// What it found, by multiplicity.
    pub fn trained(&self) -> Vec<TrainedEvents> {
        let of_each = self.members().iter();
        of_each.map(MatchedIntegrand::trained).collect()
    }

    /// The integrand as it was when it was trained to `trained`.
    pub fn restore(&mut self, trained: &[TrainedEvents]) -> Result<(), OtherBorns> {
        let members = self.members_mut();
        if trained.len() != members.len() {
            return Err(OtherBorns);
        }
        (members.iter_mut().zip(trained)).try_for_each(|(member, trained)| member.restore(trained))
    }

    /// [`MatchedIntegrand::from_run_card`] for each of the
    /// [processes](matched_processes) of `rc`.
    pub fn from_run_card(
        processes: &'a [FksProcess],
        densities: &'a PdfMember,
        alpha_s: AlphaSSource,
        rc: &RunCard,
    ) -> Result<Self, MatchedRunError> {
        let members = processes
            .iter()
            .map(|of| MatchedIntegrand::from_run_card(of, densities, alpha_s.clone(), rc))
            .collect::<Result<_, _>>()?;
        Ok(Self::new(members)?)
    }
}

impl<'a> MatchedIntegrand<'a> {
    /// With the beams, scales, cuts, foldings and `bwcutoff` of `rc`, and the starting
    /// scales of aMC@NLO at a `shower_scale_factor` of one, those of S events at the
    /// [Born level](BornLevel) if its `s_event_start` says so; with the merging of an
    /// `ickkw = 3` card.
    ///
    /// What an artifact records determines all of it, with what the integrand was
    /// [trained](MatchedIntegrand::train) to, so that `generate` has the one that was
    /// integrated.
    pub fn from_run_card(
        process: &'a FksProcess,
        densities: &'a PdfMember,
        alpha_s: AlphaSSource,
        rc: &RunCard,
    ) -> Result<Self, MatchedRunError> {
        let scales = matched_scales(rc)?;
        let beams = ProtonBeams::from_run_card(rc);
        let start = FromKinematics::new(beams.sqrt_s());
        let start: Arc<dyn StartingScales> = if rc.starts_at_the_born() {
            Arc::new(BornLevel(start))
        } else {
            Arc::new(start)
        };
        let (scales, merging): (Arc<dyn ScaleChoice>, _) = match scales {
            MatchedScales::Fixed(scales) => (Arc::new(ConstantScales::new(scales)), None),
            MatchedScales::Clustered(settings) => (
                Arc::new(HalfTransverseMass),
                Some(Arc::new(Merging::new(process, settings)?)),
            ),
        };
        let mut fks = FksIntegrand::new(
            process,
            Beams::Protons { beams, densities },
            scales,
            Arc::new(move |mu_r| alpha_s.eval(mu_r)),
            Settings {
                virtual_share: virtual_share(partons(process)),
                ..Settings::default()
            },
            rc,
        )?;
        if let Some(merging) = merging {
            fks = fks.merged(merging);
        }
        let settings = MatchedSettings {
            bwcutoff: rc.float("bwcutoff"),
            folding: Folding {
                every_mother: rc.folds_over_legs(),
                ..Folding::from(rc.folding())
            },
            ..MatchedSettings::new(start)
        };
        Ok(Self::new(fks, settings)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n\
                        True = fixed_ren_scale\nTrue = fixed_fac_scale\n80 = scale\n\
                        90 = dsqrt_q2fact1\n90 = dsqrt_q2fact2\n";

    /// Catches a setting that would be read as another one: a second factorisation scale
    /// dropped, or leptons given to a hadronic starting scale.
    #[test]
    fn a_card_it_cannot_honour_is_refused_by_its_field() {
        let read = |more: &str| {
            let rc = RunCard::parse(&format!("{CARD}{more}")).unwrap();
            matched_scales(&rc).map_err(|e| e.to_string())
        };
        let scales = Scales {
            mu_r: 80.0,
            mu_f: 90.0,
        };
        let protons = read("1 = lpp1\n1 = lpp2\n").unwrap();
        assert_eq!(protons, MatchedScales::Fixed(scales));
        let said = read("0 = lpp1\n0 = lpp2\n").unwrap_err();
        assert!(said.contains("lpp1"), "{said}");
        let two = CARD.replace("90 = dsqrt_q2fact2", "95 = dsqrt_q2fact2");
        let said = matched_scales(&RunCard::parse(&two).unwrap())
            .unwrap_err()
            .to_string();
        assert!(said.contains("dsqrt_q2fact2 = 95"), "{said}");
    }

    /// The committed card of the comparison with aMC@NLO is one that a matched run takes,
    /// at the reference's scales and densities. The comparison itself needs the densities.
    #[test]
    fn the_card_of_the_reference_setup_is_read() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/nlo/dy13_4f_matched_run_card.dat");
        let rc = RunCard::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let scales = Scales {
            mu_r: 91.188,
            mu_f: 91.188,
        };
        assert_eq!(matched_scales(&rc).unwrap(), MatchedScales::Fixed(scales));
        assert_eq!(rc.lhaid, 260400);
    }
}
