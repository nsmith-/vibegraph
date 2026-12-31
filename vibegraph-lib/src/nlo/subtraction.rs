//! The subtraction term of a real-emission subprocess: its dipoles and their
//! values at a phase-space point.
//!
//! A real subprocess is given by its ordered PDG legs. [`dipoles`] lists the
//! dipoles its flavours allow; [`Subprocesses::real`] keeps those whose reduced
//! Born has a diagram, compiles every amplitude and returns a
//! [`RealSubprocess`]; [`RealSubprocess::bind`] fixes the couplings; and
//! [`BoundSubtraction`] evaluates the real matrix element `R` and each dipole
//! `D`, the latter with the Born momenta it is mapped to:
//!
//! ```text
//! D = − n_c(a)/n_c(ãi) · 8π αs / (2 p·p' · x · T²_emitter) · (A B_ik + C B_ik(q))
//! ```
//!
//! (equations `dipff`, `dipfi`, `dipif`, `dipiif`), with `A` and `C` the diagonal
//! part and the spin correlation of the splitting [kernel](super::dipole::kernels),
//! and `x = 1` for the final–final configuration.
//!
//! # Normalisation
//!
//! `R` and every `D` are normalised alike and need the same factors outside:
//!
//! * They are **summed** over the colours and helicities of every leg. The caller
//!   averages once, over the incoming legs of the **real** subprocess; the
//!   `n_c(a)/n_c(ãi)` above is the difference from an average over the Born's.
//! * They carry **no identical-particle factor**. The caller applies that of the
//!   **real** final state to `R` and to every `D`; a reduced Born's own factor is
//!   never wanted. The dipoles run over all unordered pairs of partons, so the
//!   singularities of `R` are matched one for one.
//! * They carry **all their powers of `αs`**, at the coupling of the
//!   [`EvaluatedModel`] given to [`RealSubprocess::bind`]: the `8π αs` above is
//!   read from the same place as the matrix elements' couplings.
//!
//! # What the sum is good for
//!
//! `R − ΣD` is integrable only together with the observable: `R` with its value on
//! the real momenta, each `D` with its value on that dipole's
//! [`MappedDipole::momenta`]. Where a reduced Born has an outgoing parton that can
//! itself be soft or collinear, its dipoles diverge there and nothing cancels them;
//! the observable has to vanish at such Born points (equation `fjLO`).
//!
//! Equation labels are those of the paper's LaTeX source (hep-ph/9605323).

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;
use std::fmt;
use std::sync::Arc;

use thiserror::Error;

use super::dipole::cut::{Configuration, DipoleCut};
use super::dipole::kernels::{FinalSplitting, InitialSplitting, Kernel, SpinCorrelation, C_A, C_F};
use super::dipole::kinematics::{FinalFinal, FinalInitial, InitialFinal, InitialInitial};
use super::insertion::kernels::{color_average_ratio, emitter};
use crate::diagrams::resolve::particle_by_pdg;
use crate::diagrams::{
    generate_from_proc_card_in, parse_proc_card, DiagramError, DiagramSet, EnumerationPool,
    ParsingOptions,
};
use crate::helas::color::{BoundColorCorrelations, ColorCorrelationError};
use crate::helas::eval::{
    AmplitudeEvaluator, BoundAmplitude, ScratchSpace, SpinCorrelatedLeg, SpinCorrelationError,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::ufo::particles::Particle;
use crate::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

pub(super) const GLUON: i64 = 21;

/// The perturbed coupling order.
const QCD: &str = "QCD";

/// The external legs of a subprocess: PDG codes, incoming legs first.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Legs {
    pdg: Vec<i64>,
    n_in: usize,
}

impl Legs {
    pub fn new(incoming: &[i64], outgoing: &[i64]) -> Self {
        Self {
            pdg: [incoming, outgoing].concat(),
            n_in: incoming.len(),
        }
    }

    /// Every leg's PDG code, incoming first.
    pub fn pdg(&self) -> &[i64] {
        &self.pdg
    }

    /// The number of incoming legs.
    pub fn n_in(&self) -> usize {
        self.n_in
    }

    /// These legs with `leg` replaced by `pdg` and the outgoing leg `removed` gone.
    fn merged(&self, leg: usize, pdg: i64, removed: usize) -> Self {
        let mut legs = self.clone();
        legs.pdg[leg] = pdg;
        legs.pdg.remove(removed);
        legs
    }
}

/// As a process line with explicit PDG codes, `11 -11 > 2 -2 21`.
impl fmt::Display for Legs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (n, pdg) in self.pdg.iter().enumerate() {
            if n == self.n_in {
                write!(f, "> ")?;
            }
            write!(f, "{pdg}{}", if n + 1 < self.pdg.len() { " " } else { "" })?;
        }
        Ok(())
    }
}

/// Why a subprocess has no subtraction term here.
#[derive(Debug, Error)]
pub enum SubtractionError {
    #[error("no particle with PDG code {0} in the model")]
    UnknownParticle(i64),
    /// The kernels and maps are those of massless partons.
    #[error("'{legs}': coloured leg {} (PDG code {pdg}) has mass {mass} GeV; only massless partons are supported", .leg + 1)]
    MassiveParton {
        legs: Legs,
        leg: usize,
        pdg: i64,
        mass: f64,
    },
    #[error("'{legs}': coloured leg {} (PDG code {pdg}) is neither a quark nor a gluon", .leg + 1)]
    UnsupportedParton { legs: Legs, leg: usize, pdg: i64 },
    /// The real subprocess itself has no diagram at the requested orders.
    #[error("'{0}' has no diagram at the real emission's coupling orders")]
    NoRealAmplitude(Legs),
    /// The enumeration returned something other than the one subprocess asked for.
    #[error("'{0}' was not enumerated as a single subprocess with its legs in the given order")]
    UnexpectedEnumeration(Legs),
    #[error("the model has no strong coupling 'aS'")]
    NoStrongCoupling,
    #[error(transparent)]
    Diagrams(#[from] DiagramError),
    /// The amplitude compiler refused the subprocess.
    #[error("'{legs}': {reason}")]
    Compile { legs: Legs, reason: String },
    #[error(transparent)]
    ColorCorrelation(#[from] ColorCorrelationError),
    #[error(transparent)]
    SpinCorrelation(#[from] SpinCorrelationError),
}

/// What splits in a dipole, and into what.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Splitting {
    /// An outgoing emitter into the outgoing legs `i` and `j`.
    Final {
        kind: FinalSplitting,
        i: usize,
        j: usize,
    },
    /// The incoming leg `a` into the Born's incoming parton and the outgoing leg
    /// `i`.
    Initial {
        kind: InitialSplitting,
        a: usize,
        i: usize,
    },
}

impl Splitting {
    /// The leg whose place the emitter takes, and the one that disappears.
    fn pair(self) -> (usize, usize) {
        match self {
            Self::Final { i, j, .. } => (i.min(j), i.max(j)),
            Self::Initial { a, i, .. } => (a, i),
        }
    }
}

/// One dipole of a real subprocess. Leg numbers are positions in the real
/// subprocess's [`Legs`] unless they say Born.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dipole {
    pub splitting: Splitting,
    /// Any other coloured leg, incoming or outgoing.
    pub spectator: usize,
    /// The reduced Born: the real legs in their order, with the emitter in the
    /// place of the splitting pair's first leg and the pair's other leg gone.
    pub born: Legs,
}

impl Dipole {
    pub fn configuration(&self) -> Configuration {
        let outgoing_spectator = self.spectator >= self.born.n_in;
        match (self.splitting, outgoing_spectator) {
            (Splitting::Final { .. }, true) => Configuration::FinalFinal,
            (Splitting::Final { .. }, false) => Configuration::FinalInitial,
            (Splitting::Initial { .. }, true) => Configuration::InitialFinal,
            (Splitting::Initial { .. }, false) => Configuration::InitialInitial,
        }
    }

    /// The Born position of a real leg other than the one that disappears.
    fn born_leg(&self, leg: usize) -> usize {
        leg - usize::from(leg > self.splitting.pair().1)
    }

    /// The Born position of the emitter.
    fn born_emitter(&self) -> usize {
        self.born_leg(self.splitting.pair().0)
    }

    /// The Born position of the spectator.
    fn born_spectator(&self) -> usize {
        self.born_leg(self.spectator)
    }

    /// `T²` of the emitter.
    fn emitter_casimir(&self) -> f64 {
        match self.splitting {
            Splitting::Final { kind, .. } => match kind {
                FinalSplitting::QuarkGluon => C_F,
                FinalSplitting::QuarkAntiquark | FinalSplitting::GluonGluon => C_A,
            },
            Splitting::Initial { kind, .. } => emitter(kind).casimir(),
        }
    }

    /// `n_c(a)/n_c(ãi)`: the paper's matrix elements are averaged over the
    /// colours of their own incoming partons (`ketin`), these are summed.
    fn color_average_ratio(&self) -> f64 {
        match self.splitting {
            Splitting::Final { .. } => 1.0,
            Splitting::Initial { kind, .. } => color_average_ratio(kind),
        }
    }

    /// Map the real point `real` onto the Born's, written to `born` in the Born's
    /// leg order.
    fn map(&self, real: &[Momentum], born: &mut Vec<Momentum>) -> MappedKernel {
        let n_in = self.born.n_in;
        let (_, removed) = self.splitting.pair();
        born.clear();
        born.extend_from_slice(real);
        let k = self.spectator;
        let p_k = &real[k];
        let configuration = self.configuration();
        let (emitter, spectator, kernel, denominator, variable) = match self.splitting {
            Splitting::Final { kind, i, j } if configuration == Configuration::FinalFinal => {
                let point = FinalFinal::map(&real[i], &real[j], p_k);
                (
                    point.emitter,
                    point.spectator,
                    kind.final_final(&point),
                    point.pair_invariant,
                    point.y,
                )
            }
            Splitting::Final { kind, i, j } => {
                let point = FinalInitial::map(&real[i], &real[j], p_k);
                (
                    point.emitter,
                    point.spectator,
                    kind.final_initial(&point),
                    point.pair_invariant * point.x,
                    point.one_minus_x,
                )
            }
            Splitting::Initial { kind, a, i } if configuration == Configuration::InitialFinal => {
                let point = InitialFinal::map(&real[a], &real[i], p_k);
                (
                    point.emitter,
                    point.spectator,
                    kind.initial_final(&point),
                    point.pair_invariant * point.x,
                    point.u_i,
                )
            }
            Splitting::Initial { kind, a, i } => {
                let point = InitialInitial::map(&real[a], &real[i], p_k);
                for p in &mut born[n_in..] {
                    *p = point.recoil.apply(p);
                }
                (
                    point.emitter,
                    point.spectator,
                    kind.initial_initial(&point),
                    point.pair_invariant * point.x,
                    point.v_i,
                )
            }
        };
        born[self.splitting.pair().0] = emitter;
        born[k] = spectator;
        born.remove(removed);
        MappedKernel {
            kernel,
            prefactor: -self.color_average_ratio() / (2.0 * denominator * self.emitter_casimir()),
            variable,
        }
    }
}

/// A dipole's kernel at one point, and the factor `D / (8π αs)` has in front of
/// the kernel contracted with the correlated Born.
struct MappedKernel {
    kernel: Kernel,
    prefactor: f64,
    /// What a [`DipoleCut`] restricts.
    variable: f64,
}

/// What a leg is to QCD.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Color {
    None,
    /// With its PDG code; an antiquark's is negative.
    Quark(i64),
    Gluon,
}

/// The particle with PDG code `pdg` and its mass.
pub(super) fn particle_and_mass(
    pdg: i64,
    evaluated: &EvaluatedModel,
) -> Result<(&Particle, f64), SubtractionError> {
    let model = evaluated.model();
    let unknown = || SubtractionError::UnknownParticle(pdg);
    let particle = particle_by_pdg(model, pdg).ok_or_else(unknown)?;
    let id = model.particle_id(&particle.name).ok_or_else(unknown)?;
    Ok((particle, evaluated.mass(id)))
}

/// Whether `pdg` carries colour.
pub(super) fn is_coloured(pdg: i64, model: &UFOModel) -> Result<bool, SubtractionError> {
    particle_by_pdg(model, pdg)
        .map(|particle| particle.color != 1)
        .ok_or(SubtractionError::UnknownParticle(pdg))
}

fn colors(legs: &Legs, evaluated: &EvaluatedModel) -> Result<Vec<Color>, SubtractionError> {
    legs.pdg
        .iter()
        .enumerate()
        .map(|(leg, &pdg)| {
            let (particle, mass) = particle_and_mass(pdg, evaluated)?;
            if particle.color == 1 {
                return Ok(Color::None);
            }
            let legs = || legs.clone();
            if mass != 0.0 {
                return Err(SubtractionError::MassiveParton {
                    legs: legs(),
                    leg,
                    pdg,
                    mass,
                });
            }
            match (particle.color, particle.spin) {
                (3 | -3, 2) => Ok(Color::Quark(pdg)),
                (8, 3) if pdg == GLUON => Ok(Color::Gluon),
                _ => Err(SubtractionError::UnsupportedParton {
                    legs: legs(),
                    leg,
                    pdg,
                }),
            }
        })
        .collect()
}

/// Every dipole that the flavours of `real` allow: one per unordered pair of
/// partons that a QCD vertex merges into one, and per other coloured leg.
///
/// Whether the reduced Born exists at the Born's coupling orders is not looked
/// at: `e+ e- > u u~ u u~` has the pair `u u~`, `g g > e+ e- u u~` has it too, but
/// only the first has a Born, `e+ e- > g u u~`, to go with it.
/// [`Subprocesses::real`] drops the others.
///
/// # Errors
///
/// A coloured leg that is massive, or is neither a quark nor a gluon.
pub(crate) fn dipoles(
    real: &Legs,
    evaluated: &EvaluatedModel,
) -> Result<Vec<Dipole>, SubtractionError> {
    let colors = colors(real, evaluated)?;
    let n = colors.len();
    let mut splittings: Vec<(Splitting, i64)> = Vec::new();
    for a in 0..real.n_in {
        for i in real.n_in..n {
            let (kind, emitter) = match (colors[a], colors[i]) {
                (Color::Quark(q), Color::Gluon) => (InitialSplitting::QuarkToQuark, q),
                (Color::Gluon, Color::Quark(q)) => (InitialSplitting::GluonToQuark, -q),
                (Color::Quark(q), Color::Quark(r)) if q == r => {
                    (InitialSplitting::QuarkToGluon, GLUON)
                }
                (Color::Gluon, Color::Gluon) => (InitialSplitting::GluonToGluon, GLUON),
                _ => continue,
            };
            splittings.push((Splitting::Initial { kind, a, i }, emitter));
        }
    }
    for i in real.n_in..n {
        for j in i + 1..n {
            let (kind, i, j, emitter) = match (colors[i], colors[j]) {
                (Color::Quark(q), Color::Gluon) => (FinalSplitting::QuarkGluon, i, j, q),
                (Color::Gluon, Color::Quark(q)) => (FinalSplitting::QuarkGluon, j, i, q),
                (Color::Quark(q), Color::Quark(r)) if q == -r => {
                    (FinalSplitting::QuarkAntiquark, i, j, GLUON)
                }
                (Color::Gluon, Color::Gluon) => (FinalSplitting::GluonGluon, i, j, GLUON),
                _ => continue,
            };
            splittings.push((Splitting::Final { kind, i, j }, emitter));
        }
    }
    let mut dipoles = Vec::new();
    for (splitting, emitter) in splittings {
        let (kept, removed) = splitting.pair();
        let born = real.merged(kept, emitter, removed);
        for (spectator, &color) in colors.iter().enumerate() {
            if color != Color::None && spectator != kept && spectator != removed {
                dipoles.push(Dipole {
                    splitting,
                    spectator,
                    born: born.clone(),
                });
            }
        }
    }
    Ok(dipoles)
}

/// A Born subprocess with what its correlated squared amplitudes need.
#[derive(Debug)]
pub struct CorrelatedBorn {
    diagrams: DiagramSet,
    evaluator: AmplitudeEvaluator,
    correlations: BoundColorCorrelations<f64>,
    /// Per leg; present on the gluons.
    gluons: Vec<Option<SpinCorrelatedLeg>>,
}

impl CorrelatedBorn {
    /// The diagrams the evaluator was compiled from, at the Born's coupling orders.
    pub fn diagrams(&self) -> &DiagramSet {
        &self.diagrams
    }

    /// The unpruned evaluator, valid in any frame.
    pub fn evaluator(&self) -> &AmplitudeEvaluator {
        &self.evaluator
    }

    /// The matrices of `B_ik` over the evaluator's colour flows.
    pub fn correlations(&self) -> &BoundColorCorrelations<f64> {
        &self.correlations
    }
}

/// The compiled amplitudes of one calculation, shared between its subprocesses.
///
/// Every amplitude is enumerated from a process line with explicit PDG legs and
/// exact coupling orders, once per ordered leg list.
pub struct Subprocesses {
    evaluated: EvaluatedModel,
    born_orders: String,
    real_orders: String,
    /// `None` for a subprocess without diagrams.
    born: HashMap<Legs, Option<Arc<CorrelatedBorn>>>,
    real: HashMap<Legs, Arc<RealSubprocess>>,
}

impl Subprocesses {
    /// `born_orders` are the exact amplitude-level coupling orders of the Born;
    /// the real emission has one more power of `QCD`. An order of the model left
    /// out is not constrained, so every order the process can use belongs here.
    ///
    /// `evaluated` supplies the masses that decide which partons are massless; its
    /// couplings are not used.
    pub fn new(evaluated: &EvaluatedModel, born_orders: &BTreeMap<String, u32>) -> Self {
        let line = |orders: &BTreeMap<String, u32>| {
            let terms: Vec<String> = orders.iter().map(|(o, n)| format!("{o}=={n}")).collect();
            terms.join(" ")
        };
        let mut real_orders = born_orders.clone();
        *real_orders.entry(QCD.to_owned()).or_insert(0) += 1;
        let mut born_orders = born_orders.clone();
        born_orders.entry(QCD.to_owned()).or_insert(0);
        Self {
            evaluated: evaluated.clone(),
            born_orders: line(&born_orders),
            real_orders: line(&real_orders),
            born: HashMap::new(),
            real: HashMap::new(),
        }
    }

    /// The Born subprocess with exactly these legs, or `None` if it has no diagram
    /// at the Born orders.
    pub fn born(&mut self, legs: &Legs) -> Result<Option<Arc<CorrelatedBorn>>, SubtractionError> {
        if let Some(known) = self.born.get(legs) {
            return Ok(known.clone());
        }
        let colors = colors(legs, &self.evaluated)?;
        let born = match compile(legs, &self.born_orders, self.evaluated.model())? {
            None => None,
            Some((diagrams, evaluator)) => Some(Arc::new(CorrelatedBorn {
                correlations: evaluator.color_correlations()?.bind(),
                gluons: colors
                    .iter()
                    .enumerate()
                    .map(|(leg, &color)| {
                        (color == Color::Gluon)
                            .then(|| evaluator.spin_correlated_leg(leg))
                            .transpose()
                    })
                    .collect::<Result<_, _>>()?,
                diagrams,
                evaluator,
            })),
        };
        self.born.insert(legs.clone(), born.clone());
        Ok(born)
    }

    /// The real-emission subprocess with exactly these legs, its dipoles and their
    /// reduced Borns.
    pub(crate) fn real(&mut self, legs: &Legs) -> Result<Arc<RealSubprocess>, SubtractionError> {
        if let Some(known) = self.real.get(legs) {
            return Ok(known.clone());
        }
        let candidates = dipoles(legs, &self.evaluated)?;
        let (diagrams, evaluator) = compile(legs, &self.real_orders, self.evaluated.model())?
            .ok_or_else(|| SubtractionError::NoRealAmplitude(legs.clone()))?;
        let mut dipoles = Vec::new();
        let mut borns: Vec<(Legs, Arc<CorrelatedBorn>)> = Vec::new();
        for dipole in candidates {
            let Some(born) = self.born(&dipole.born)? else {
                continue;
            };
            let index = borns
                .iter()
                .position(|(legs, _)| *legs == dipole.born)
                .unwrap_or_else(|| {
                    borns.push((dipole.born.clone(), born));
                    borns.len() - 1
                });
            dipoles.push((dipole, index));
        }
        let real = Arc::new(RealSubprocess {
            legs: legs.clone(),
            diagrams,
            evaluator,
            borns: borns.into_iter().map(|(_, born)| born).collect(),
            born_of: dipoles.iter().map(|&(_, index)| index).collect(),
            dipoles: dipoles.into_iter().map(|(dipole, _)| dipole).collect(),
        });
        self.real.insert(legs.clone(), real.clone());
        Ok(real)
    }
}

/// Enumerate and compile the subprocess `legs` at `orders`; `None` if it has no
/// diagram.
fn compile(
    legs: &Legs,
    orders: &str,
    model: &UFOModel,
) -> Result<Option<(DiagramSet, AmplitudeEvaluator)>, SubtractionError> {
    let card = parse_proc_card(
        &format!("generate {legs} {orders}"),
        &ParsingOptions::default(),
    )?;
    let mut sets = match generate_from_proc_card_in(&card, model, EnumerationPool::Auto) {
        Ok(sets) => sets,
        Err(DiagramError::NoDiagrams { .. }) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let (Some(set), true) = (sets.pop(), sets.is_empty()) else {
        return Err(SubtractionError::UnexpectedEnumeration(legs.clone()));
    };
    let evaluator =
        AmplitudeEvaluator::compile(&set, model).map_err(|error| SubtractionError::Compile {
            legs: legs.clone(),
            reason: error.to_string(),
        })?;
    let enumerated = evaluator
        .external_particles()
        .iter()
        .map(|&id| model.particle(id).pdg_code);
    if evaluator.n_in() != legs.n_in || !enumerated.eq(legs.pdg.iter().copied()) {
        return Err(SubtractionError::UnexpectedEnumeration(legs.clone()));
    }
    Ok(Some((set, evaluator)))
}

/// A real-emission subprocess with its compiled matrix element and dipoles.
#[derive(Debug)]
pub(crate) struct RealSubprocess {
    legs: Legs,
    diagrams: DiagramSet,
    evaluator: AmplitudeEvaluator,
    dipoles: Vec<Dipole>,
    /// The distinct reduced Borns, and each dipole's index into them.
    borns: Vec<Arc<CorrelatedBorn>>,
    born_of: Vec<usize>,
}

impl RealSubprocess {
    pub fn legs(&self) -> &Legs {
        &self.legs
    }

    /// The diagrams the evaluator was compiled from.
    pub fn diagrams(&self) -> &DiagramSet {
        &self.diagrams
    }

    /// The unpruned evaluator of the real matrix element.
    pub fn evaluator(&self) -> &AmplitudeEvaluator {
        &self.evaluator
    }

    /// The dipoles, in the order [`BoundSubtraction::eval_dipoles`] returns them.
    pub fn dipoles(&self) -> &[Dipole] {
        &self.dipoles
    }

    /// The reduced Born of a dipole of [`dipoles`](Self::dipoles).
    pub fn born_of(&self, dipole: usize) -> &CorrelatedBorn {
        &self.borns[self.born_of[dipole]]
    }

    /// Fix the couplings, `αs` included, to those of `evaluated`, which must hold
    /// the masses the subprocess was built with.
    pub fn bind(
        &self,
        evaluated: &EvaluatedModel,
    ) -> Result<BoundSubtraction<'_>, SubtractionError> {
        let alpha_s = evaluated
            .alpha_s()
            .ok_or(SubtractionError::NoStrongCoupling)?;
        Ok(BoundSubtraction {
            subprocess: self,
            emission_coupling: 8.0 * PI * alpha_s,
            cut: DipoleCut::default(),
            real: BoundAmplitude::bind(&self.evaluator, evaluated),
            borns: self
                .borns
                .iter()
                .map(|born| BoundAmplitude::bind(&born.evaluator, evaluated))
                .collect(),
        })
    }
}

/// One dipole at a real point.
#[derive(Clone, Debug, Default)]
pub(crate) struct MappedDipole {
    /// `D`, to be subtracted from the real matrix element; zero outside the
    /// [`DipoleCut`].
    pub value: f64,
    /// The Born point the dipole belongs to, in the order of its
    /// [`Dipole::born`]: where the observable is evaluated for this dipole. Its
    /// incoming momenta are in general not those of the real point.
    pub momenta: Vec<Momentum>,
}

/// Reusable workspace of a [`BoundSubtraction`].
#[derive(Debug, Default)]
pub(crate) struct SubtractionScratch {
    real: ScratchSpace<f64>,
    born: ScratchSpace<f64>,
    correlated: Vec<f64>,
    contracted: Vec<f64>,
    dipoles: Vec<MappedDipole>,
}

/// The real matrix element and the dipoles of one subprocess at fixed couplings.
///
/// See the [module](self) for the normalisation. Momenta are incoming first,
/// physical (positive energy), in any frame.
pub(crate) struct BoundSubtraction<'a> {
    subprocess: &'a RealSubprocess,
    /// `8π αs`.
    emission_coupling: f64,
    cut: DipoleCut,
    real: BoundAmplitude<'a, f64>,
    borns: Vec<BoundAmplitude<'a, f64>>,
}

impl<'a> BoundSubtraction<'a> {
    /// Restrict the dipoles' phase space. Their integrals have to be given the same
    /// cut; see [`cut`](super::dipole::cut).
    pub fn set_cut(&mut self, cut: DipoleCut) {
        self.cut = cut;
    }

    /// The real matrix element `R`.
    pub fn eval_real(&self, momenta: &[Momentum], scratch: &mut SubtractionScratch) -> f64 {
        self.real.eval_m2(momenta, &mut scratch.real)
    }

    /// Every dipole, in the order of [`RealSubprocess::dipoles`]. One that the
    /// [cut](Self::set_cut) removes has its mapped momenta and the value zero.
    ///
    /// On an exactly singular point (a vanishing invariant) the affected values
    /// are not finite.
    ///
    /// # Panics
    /// On a wrong number of momenta.
    pub fn eval_dipoles<'s>(
        &self,
        momenta: &[Momentum],
        scratch: &'s mut SubtractionScratch,
    ) -> &'s [MappedDipole] {
        let Self { subprocess, .. } = self;
        assert_eq!(
            momenta.len(),
            subprocess.legs.pdg.len(),
            "one momentum per leg of the real subprocess"
        );
        let mut mapped = std::mem::take(&mut scratch.dipoles);
        mapped.resize_with(subprocess.dipoles.len(), MappedDipole::default);
        for (n, (dipole, out)) in subprocess.dipoles.iter().zip(&mut mapped).enumerate() {
            let point = dipole.map(momenta, &mut out.momenta);
            if !self.cut.keeps(dipole.configuration(), point.variable) {
                out.value = 0.0;
                continue;
            }
            let contracted = self.contract(n, &point.kernel, &out.momenta, scratch);
            out.value = self.emission_coupling * point.prefactor * contracted;
        }
        scratch.dipoles = mapped;
        &scratch.dipoles
    }

    /// `⟨B| T_emitter·T_spectator V |B⟩` for the kernel `V` of dipole `n` at the
    /// Born point `momenta`.
    fn contract(
        &self,
        n: usize,
        kernel: &Kernel,
        momenta: &[Momentum],
        scratch: &mut SubtractionScratch,
    ) -> f64 {
        let dipole = &self.subprocess.dipoles[n];
        let index = self.subprocess.born_of[n];
        let (born, bound) = (&self.subprocess.borns[index], &self.borns[index]);
        let pairs = born.correlations.pairs();
        let emitter = dipole.born_emitter();
        let pair = pairs
            .index(emitter, dipole.born_spectator())
            .expect("a dipole's emitter and spectator are coloured legs of its Born");
        let SubtractionScratch {
            born: workspace,
            correlated,
            contracted,
            ..
        } = scratch;
        correlated.resize(pairs.len(), 0.0);
        bound.eval_color_correlated_m2(&born.correlations, momenta, workspace, correlated);
        let mut value = kernel.diagonal * correlated[pair];
        if let Some(SpinCorrelation { coefficient, q }) = &kernel.correlation {
            let gluon = born.gluons[emitter]
                .as_ref()
                .expect("a spin-correlated kernel has a gluon emitter");
            contracted.resize(pairs.len(), 0.0);
            bound.eval_spin_correlated_m2(
                &born.correlations,
                gluon,
                q,
                momenta,
                workspace,
                contracted,
            );
            value += coefficient * contracted[pair];
        }
        value
    }
}

#[cfg(test)]
mod tests;
