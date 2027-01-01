//! How FxFx merging changes the contributions of a next-to-leading-order point
//! (`Template/NLO/SubProcesses/fks_singular.f`, `set_FxFx_scale` and
//! `compute_nbody_noborn`; the order of the calls is `sigintF`'s in `driver_mintMC.f`).
//!
//! A point has two configurations, the Born's (**S**) and the real event's (**H**).
//! Each is clustered on its own, which gives it scales, a Sudakov factor and a verdict
//! of the [cut](super::cut). [`Role`] says which of the two a contribution takes each
//! from:
//!
//! | contribution | scales, `α_s` | Sudakov factor | cut |
//! |---|---|---|---|
//! | Born, virtual, integrated terms, counter-events, remnants | S | `Δ_S` | S |
//! | the FKS limits that replace the Monte Carlo term, in S and in H events | S | `Δ_S` | S |
//! | the real matrix element, in H events and its share of S events | H | `Δ_H` | H |
//! | the Monte Carlo term in S events | H | `Δ_S` | S |
//! | the Monte Carlo term in H events | H | `Δ_H` | S |
//!
//! Every factor is `min(Δ, 1)`. The first order of `Δ_S` that the Born has been
//! multiplied by is taken out again by adding `−α_s(μR) min(E₁, 0) B Δ_S`
//! ([`subtract_first_order`]), so that the sum keeps its next-to-leading-order accuracy.
//! The first order of the other terms is beyond it.
//!
//! The Ellis–Sexton scale is no scale of the merging: it stays
//! [half the summed transverse masses](HalfTransverseMass) of the Born.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;

use thiserror::Error;

#[cfg(test)]
use super::cluster::Clustering;
use super::cluster::{FxfxError, Species, Topologies};
use super::cut::{CutRecord, MergingCut};
use super::scales::{FxfxScales, Kinematics, SCALE_FLOOR};
use super::sudakov::{event_exponent, SplittingFlavours, SudakovError, SudakovExponent};
use crate::coupling::cluster::configs::{derive_channels, ConfigError};
use crate::diagrams::DiagramSet;
use crate::helas::eval::AmplitudeEvaluator;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::fks::integrand::{Coupling, ScaleChoice, Scales};
use crate::nlo::fks::point::{Contribution, FksProcess, Term};
use crate::nlo::integrand::observable::{FinalState, JetCardError};
use crate::nlo::integrand::process::massless_quarks;
use crate::nlo::mcatnlo::point::{MatchedContribution, Part};
use crate::nlo::mcatnlo::scale::{EventKind, ShowerScales};
use crate::nlo::mcatnlo::start::{ShowerStart, StartPoint, StartingScales};
use crate::nlo::subtraction::{is_coloured, particle_and_mass, SubtractionError};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// The number of quark flavours the gluon line's factor counts, light and heavy
/// (`Gamma` in `cluster.f`).
const QUARK_FLAVOURS: i64 = 6;

/// Why a process cannot be merged.
#[derive(Debug, Error)]
pub enum MergingError {
    #[error("FxFx merging needs a positive ptj, got {0}")]
    NoCut(f64),
    #[error("the topologies of '{legs}': {source}")]
    Topologies { legs: String, source: ConfigError },
    #[error("the clustering of '{legs}': {source}")]
    Clustering { legs: String, source: FxfxError },
    #[error(transparent)]
    Jets(#[from] JetCardError),
    #[error(transparent)]
    Legs(#[from] SubtractionError),
}

/// What a run card says about the merging.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergingSettings {
    /// The merging cut of the matrix elements, GeV.
    pub ptj: f64,
    /// The quark flavours that are light partons.
    pub maxjetflavor: i64,
    /// See [`Topologies::new`].
    pub bwcutoff: f64,
    /// Whether the Sudakov factors and their first-order term are applied. Without them
    /// the scales and the cut stay as they are, which is for measuring what the factors
    /// do.
    pub sudakov: bool,
}

/// What a contribution is to the merging; the [module](self) has the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Everything that lives on the Born: the terms on its kinematics, the FKS
    /// counter-events and remnants, and the FKS limits in the place of the Monte Carlo
    /// term, whichever kind of event these belong to.
    Projected,
    /// The real matrix element, whichever kind of event a share of it belongs to.
    Real,
    /// The Monte Carlo term in S events.
    MonteCarloS,
    /// Minus the Monte Carlo term, in H events.
    MonteCarloH,
}

impl Role {
    /// Whose renormalisation and factorisation scale, and coupling.
    pub fn scales(self) -> Kinematics {
        match self {
            Self::Projected => Kinematics::S,
            Self::Real | Self::MonteCarloS | Self::MonteCarloH => Kinematics::H,
        }
    }

    /// Whose Sudakov factor.
    pub fn factor(self) -> Kinematics {
        match self {
            Self::Projected | Self::MonteCarloS => Kinematics::S,
            Self::Real | Self::MonteCarloH => Kinematics::H,
        }
    }

    /// Whose cut decides whether the contribution counts.
    pub fn cut(self) -> Kinematics {
        match self {
            Self::Real => Kinematics::H,
            Self::Projected | Self::MonteCarloS | Self::MonteCarloH => Kinematics::S,
        }
    }
}

impl From<Term> for Role {
    fn from(term: Term) -> Self {
        match term {
            Term::Event => Self::Real,
            Term::Born
            | Term::Virtual
            | Term::Integrated
            | Term::Soft
            | Term::Collinear
            | Term::SoftCollinear
            | Term::CollinearRemnant
            | Term::SoftCollinearRemnant => Self::Projected,
        }
    }
}

impl From<&MatchedContribution> for Role {
    fn from(c: &MatchedContribution) -> Self {
        match (c.part, c.event) {
            (Part::FixedOrder, _) => c.contribution.term.into(),
            (Part::Limit, _) => Self::Projected,
            (Part::MonteCarlo { .. }, EventKind::S) => Self::MonteCarloS,
            (Part::MonteCarlo { .. }, EventKind::H) => Self::MonteCarloH,
        }
    }
}

/// One configuration of a point, clustered.
#[derive(Clone, Debug, PartialEq)]
pub struct Clustered {
    /// Of an event's legs, [`matching`](FxfxScales::matching) is what its record tells
    /// the shower.
    pub fxfx: FxfxScales,
    /// `μR` and `μF`.
    pub scales: Scales,
    pub cut: CutRecord,
}

/// What a configuration multiplies its contributions by, and the scales it gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reweighting {
    pub scales: Scales,
    pub sudakov: SudakovExponent,
}

/// The two configurations of a point. One that no contribution at hand takes anything
/// from may be absent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointReweighting {
    pub s: Option<Reweighting>,
    pub h: Option<Reweighting>,
}

impl PointReweighting {
    /// The scales of a contribution, and the factor on its coefficients.
    ///
    /// # Panics
    /// If the configuration it takes them from is absent.
    pub fn of(&self, role: Role) -> (Scales, f64) {
        let from = |kinematics| {
            let found = match kinematics {
                Kinematics::S => &self.s,
                Kinematics::H => &self.h,
            };
            found.unwrap_or_else(|| panic!("{role:?} needs the {kinematics:?} configuration"))
        };
        (
            from(role.scales()).scales,
            from(role.factor()).sudakov.factor(),
        )
    }
}

/// A process of one Born multiplicity, prepared for merging.
///
/// It reads no coupling and no density, and holds no state between points.
#[derive(Clone, Debug)]
pub struct Merging {
    cut: MergingCut,
    sudakov: bool,
    flavours: SplittingFlavours,
    born_power: u32,
    /// In the order of [`FksProcess::borns`].
    borns: Vec<Topologies>,
    /// Per Born and sector an index into `reals`.
    sectors: Vec<Vec<usize>>,
    reals: Vec<Topologies>,
    /// The entries of `borns` and `reals` by the PDG codes of their legs.
    borns_by_legs: HashMap<Vec<i64>, usize>,
    reals_by_legs: HashMap<Vec<i64>, usize>,
}

fn topologies(
    diagrams: &DiagramSet,
    evaluator: &AmplitudeEvaluator,
    legs: &dyn std::fmt::Display,
    species: &Species,
    evaluated: &EvaluatedModel,
    bwcutoff: f64,
) -> Result<Topologies, MergingError> {
    let externals = evaluator.external_particles();
    let model = evaluated.model();
    let channels =
        derive_channels(&diagrams.diagrams, externals, 2, model, evaluated).map_err(|source| {
            MergingError::Topologies {
                legs: legs.to_string(),
                source,
            }
        })?;
    Topologies::new(&channels.set, species.clone(), bwcutoff).map_err(|source| {
        MergingError::Clustering {
            legs: legs.to_string(),
            source,
        }
    })
}

fn components(momenta: &[Momentum]) -> Vec<[f64; 4]> {
    let of = |p: &Momentum| [p.e(), p.px(), p.py(), p.pz()];
    momenta.iter().map(of).collect()
}

impl Merging {
    /// # Errors
    ///
    /// A `ptj` that is not positive; a massless quark of the process that `maxjetflavor`
    /// keeps out of the jets; a process whose diagrams have no clustering.
    pub fn new(process: &FksProcess, settings: MergingSettings) -> Result<Self, MergingError> {
        let MergingSettings {
            ptj,
            maxjetflavor,
            bwcutoff,
            sudakov,
        } = settings;
        if !(ptj > 0.0) {
            return Err(MergingError::NoCut(ptj));
        }
        let evaluated = process.evaluated();
        let light = massless_quarks(evaluated);
        for real in process.reals() {
            for &pdg in &real.legs().pdg()[2..] {
                let outside = pdg.abs() > maxjetflavor && light.contains(&pdg.abs());
                if outside && is_coloured(pdg, evaluated.model())? {
                    return Err(JetCardError::MasslessQuarkOutsideJets { pdg, maxjetflavor }.into());
                }
            }
        }
        let heavy = (maxjetflavor + 1..=QUARK_FLAVOURS)
            .map(|pdg| Ok(particle_and_mass(pdg, evaluated)?.1))
            .collect::<Result<_, SubtractionError>>()?;
        let species = Species::new(evaluated, maxjetflavor);
        let borns = (process.borns().iter())
            .map(|born| {
                let (set, evaluator) =
                    (born.correlated().diagrams(), born.correlated().evaluator());
                topologies(set, evaluator, born.legs(), &species, evaluated, bwcutoff)
            })
            .collect::<Result<_, _>>()?;
        let reals = (process.reals().iter())
            .map(|real| {
                topologies(
                    real.diagrams(),
                    real.evaluator(),
                    real.legs(),
                    &species,
                    evaluated,
                    bwcutoff,
                )
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            cut: MergingCut::new(ptj),
            sudakov,
            flavours: SplittingFlavours {
                light: maxjetflavor as u32,
                heavy,
            },
            born_power: process.born_power(),
            borns,
            sectors: (process.borns().iter())
                .map(|born| born.sectors().iter().map(|s| s.real()).collect())
                .collect(),
            reals,
            borns_by_legs: (process.borns().iter().enumerate())
                .map(|(n, born)| (born.legs().pdg().to_vec(), n))
                .collect(),
            reals_by_legs: (process.reals().iter().enumerate())
                .map(|(n, real)| (real.legs().pdg().to_vec(), n))
                .collect(),
        })
    }

    pub fn cut(&self) -> &MergingCut {
        &self.cut
    }

    /// The Born configuration of S events. `momenta` are those of the
    /// [Born](crate::nlo::fks::point::BornDrawn).
    pub fn born(&self, born: usize, momenta: &[Momentum]) -> Result<Clustered, FxfxError> {
        self.clustered(&self.borns[born], Kinematics::S, momenta)
    }

    /// The real configuration of H events, in the frame of its Born, which is the one
    /// the [kinematics](crate::nlo::fks::point::FksPoint::kinematics) of a point are in.
    pub fn event(
        &self,
        born: usize,
        sector: usize,
        momenta: &[Momentum],
    ) -> Result<Clustered, FxfxError> {
        let real = &self.reals[self.sectors[born][sector]];
        self.clustered(real, Kinematics::H, momenta)
    }

    fn clustered(
        &self,
        topologies: &Topologies,
        kinematics: Kinematics,
        momenta: &[Momentum],
    ) -> Result<Clustered, FxfxError> {
        let clustering = topologies.cluster(&components(momenta), None)?;
        let fxfx = FxfxScales::new(topologies, &clustering, kinematics)?;
        Ok(Clustered {
            scales: Scales {
                mu_r: fxfx.renormalisation_scale(self.born_power),
                mu_f: fxfx.factorisation_scale(),
            },
            cut: self.cut.apply(kinematics, &momenta[2..], &fxfx),
            fxfx,
        })
    }

    /// The merges [`born`](Self::born) reads its scales from.
    #[cfg(test)]
    pub(super) fn history_of_born(&self, born: usize, momenta: &[Momentum]) -> Clustering {
        let clustering = self.borns[born].cluster(&components(momenta), None);
        clustering.expect("a Born clusters")
    }

    /// The scales and the Sudakov factor of a configuration. `alpha_s` is the coupling
    /// the matrix elements and densities run with.
    ///
    /// The factor costs more than the clustering and is not needed at every point: that
    /// of S where S passes the cut, that of H where H passes, or where S does and the
    /// Monte Carlo term is wanted.
    pub fn reweighting(
        &self,
        at: &Clustered,
        alpha_s: &Coupling,
    ) -> Result<Reweighting, SudakovError> {
        let sudakov = if self.sudakov {
            event_exponent(&at.fxfx.sudakov, &self.flavours, &alpha_s)?
        } else {
            SudakovExponent::default()
        };
        Ok(Reweighting {
            scales: at.scales,
            sudakov,
        })
    }
}

/// Add `−α_s(μR) min(E₁, 0) B Δ_S` to the terms on Born kinematics, as part of the
/// integrated ones, where MadGraph has it too.
///
/// It is made from the Born among `contributions`, so it has the factor `Δ_S` if they
/// have been multiplied by it, and lacks it like them if not. `sudakov` is the exponent
/// of the S configuration. Nothing is added where the capped `E₁` is zero.
pub fn subtract_first_order<'c>(
    contributions: impl IntoIterator<Item = &'c mut Contribution>,
    sudakov: &SudakovExponent,
) {
    let mut born = 0.0;
    let mut integrated = None;
    for c in contributions {
        match c.term {
            Term::Born => born += c.coefficients.constant,
            Term::Integrated => integrated = Some(&mut c.coefficients.constant),
            _ => {}
        }
    }
    if let Some(integrated) = integrated {
        // The two powers of g_s that the integrated terms have more are 4π α_s.
        *integrated -= sudakov.subtracted_first_order() * born / (4.0 * PI);
    }
}

/// The shower scales of a merged point, for the matching (`set_FxFx_scale`).
///
/// An S event starts at the lowest scale its Sudakov factor reaches, and nothing harder
/// is in the counterterm; an H event at the lowest scale of its own. `unmerged` are the
/// point's scales without merging, of which the radiation's hardness and the distance
/// of the H event's reference from its scale are kept. `event` is `None` where the
/// draw has no real configuration.
pub fn shower_scales(
    unmerged: &ShowerScales,
    born: &Clustered,
    event: Option<&Clustered>,
) -> ShowerScales {
    let h_event = event.map_or(unmerged.h_event, |event| event.fxfx.lowest());
    ShowerScales {
        s_event: born.fxfx.lowest(),
        h_event,
        h_reference: h_event + (unmerged.h_reference - unmerged.h_event),
        radiation: unmerged.radiation,
    }
}

/// The [shower scales](shower_scales) of a merged sample, for the matching.
#[derive(Clone)]
pub struct MergedStart {
    pub merging: Arc<Merging>,
    /// The starting scales without merging. The range the starting scale is drawn from
    /// stays theirs.
    pub unmerged: Arc<dyn StartingScales>,
}

impl StartingScales for MergedStart {
    /// # Panics
    /// At a point of another process than the merging's, or one that has no clustering,
    /// which finite momenta always have.
    fn start(&self, point: &StartPoint) -> ShowerStart {
        let ShowerStart { range, scales } = self.unmerged.start(point);
        let Merging {
            borns,
            reals,
            borns_by_legs,
            reals_by_legs,
            ..
        } = &*self.merging;
        let of = |topologies: &Topologies, kinematics, momenta: &[Momentum]| {
            (self.merging.clustered(topologies, kinematics, momenta))
                .unwrap_or_else(|e| panic!("the clustering of a point: {e}"))
        };
        let born = &borns[borns_by_legs[point.born.legs().pdg()]];
        let born = of(born, Kinematics::S, point.momenta);
        let event = point.event.map(|event| {
            let real = &reals[reals_by_legs[point.sector.real.pdg()]];
            of(real, Kinematics::H, &event.momenta)
        });
        ShowerStart {
            range,
            scales: shower_scales(&scales, &born, event.as_ref()),
        }
    }
}

/// aMC@NLO's default for every scale the merging does not set: half the summed
/// transverse masses of a configuration's outgoing legs, at least 2 GeV
/// (`setscales.f`, `scale_global_reference` at `dynamical_scale_choice = -1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HalfTransverseMass;

impl HalfTransverseMass {
    fn of(momenta: &FinalState) -> f64 {
        let transverse_mass = |p: &Momentum| ((p.e() + p.pz()) * (p.e() - p.pz())).max(0.0).sqrt();
        let legs = momenta.colourless.iter().chain(momenta.partons);
        (0.5 * legs.map(transverse_mass).sum::<f64>()).max(SCALE_FLOOR)
    }
}

impl ScaleChoice for HalfTransverseMass {
    fn scales(&self, _: Term, momenta: &FinalState) -> Scales {
        let scale = Self::of(momenta);
        Scales {
            mu_r: scale,
            mu_f: scale,
        }
    }

    fn ellis_sexton(&self, born: &FinalState) -> f64 {
        Self::of(born)
    }
}
