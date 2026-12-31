//! `σ_NLO` at two proton beams.
//!
//! Every part is sampled from the same draw of a Born point: the partonic energy and
//! rapidity `(τ, y)` of the Born process, then its final state through its own
//! diagrams' maps. Two parts add coordinates to it.
//!
//! * **The collinear part** needs the momentum fraction `x` the Born's parton keeps of
//!   its beam parton's. The Born point stays fixed under the `x` integral: a Born parton
//!   of momentum fraction `ξ` comes from beam partons at `ξ/x`, so with `D` the operator
//!   `K + P` of its leg,
//!
//!   ```text
//!   ξ f_b(ξ)  →  Σ_a ∫_ξ¹ dx { above(x) F_a(ξ/x) − plus(x) F_a(ξ) } + endpoint(ξ) F_a(ξ),
//!   F_a(η) = η f_a(η).
//!   ```
//!
//!   The `1/x` of `dξ/x f(ξ/x)` is absorbed in `F_a`. One matrix element serves every
//!   term, and no cut differs between them.
//! * **The real part** emits a parton from the Born point through the inverse of an
//!   initial–initial dipole's map, at `x`, `ṽ` and an azimuth. The real beam parton is
//!   at `η = ξ/x`, so `dη/η = dξ/ξ` and the densities enter as `F(η)` again. The mass of
//!   the final state's colour singlets is the Born's: a resonance the Born sampling
//!   follows is followed here too.
//!
//! Both beam orderings of a subprocess that has two are summed on each point. The
//! exchange is a rotation by `π` about the `x` axis, which the matrix elements do not
//! notice, while the densities and the laboratory momenta the observable reads do.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::sync::Arc;

use thiserror::Error;
use thread_local::ThreadLocal;

use super::super::dipole::cut::DipoleCut;
use super::super::dipole::kinematics::InitialInitialEmission;
use super::super::insertion::distribution::PlusDistribution;
use super::super::insertion::restriction::KRestriction;
use super::super::subtraction::{particle_and_mass, Legs, Splitting};
use super::observable::{FinalState, Observable, ObservableError, RunCardCuts};
use super::process::{BoundProcess, NloError, NloProcess, PointScratch, Renormalisation};
use super::{
    born_maps, integrate_labelled, split_by_sign, two_pi_powers, NloCrossSection, ObservableOf,
    Part, SIGN_SHARES,
};
use crate::budget::{Budget, StopSignal};
use crate::diagrams::resolve::particle_by_pdg;
use crate::diagrams::DiagramSet;
use crate::hadronic::{boost_z, channel_diagrams};
use crate::helas::repr::lorentz::LorentzVector;
use crate::pdf::PdfMember;
use crate::phasespace::channel::{ScaledChannel, ScaledMultiChannel};
use crate::phasespace::diagram_channel::DiagramChannel;
use crate::phasespace::maps::pole_in_tau;
use crate::proton::{log_tau, outer_point, ProtonBeams, TauMixture, OUTER_NDIM};
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

type Momentum = LorentzVector<f64>;

/// Why a proton-beam calculation cannot be set up.
#[derive(Debug, Error)]
pub enum ProtonNloError {
    #[error("'{0}' has a colourless beam, which is no parton of a proton")]
    ColourlessBeam(Legs),
    /// Its dipoles with an outgoing emitter or spectator have no sampling map here.
    #[error(
        "'{0}' has a coloured final state; at proton beams only the production of colour \
         singlets is supported at next-to-leading order"
    )]
    ColouredFinalState(Legs),
    #[error(
        "nothing bounds the invariant mass of the final state of '{0}' from below; a cut on a \
         transverse momentum does not, because the final state can recoil against a jet. Set a \
         minimum invariant mass (mmll, or mmnl with a neutrino)"
    )]
    NoMassFloor(Legs),
    #[error("'{legs}' needs at least {mass} GeV, and the beams have {sqrt_s} GeV")]
    OutOfReach { legs: Legs, mass: f64, sqrt_s: f64 },
    #[error(transparent)]
    Process(#[from] NloError),
    #[error(transparent)]
    Observable(#[from] ObservableError),
}

/// The map from two uniforms to the partonic energy and rapidity of a Born process, and
/// from the rest to its final state.
struct BornMap {
    energy: EnergyMap,
    final_state: ScaledMultiChannel<f64>,
    /// The hadronic invariant.
    s: f64,
}

/// How `τ = ŝ/s` is drawn.
enum EnergyMap {
    /// One outgoing particle on its mass shell.
    Fixed(f64),
    /// Flat in `ln τ` over a range.
    Log([f64; 2]),
    /// With a Breit–Wigner at each resonance of the whole final state.
    Resonant(TauMixture),
}

/// A Born point: momentum fractions and energies refer to the Born's incoming legs, not
/// to the beams.
struct Drawn {
    xi: [f64; 2],
    sqrt_shat: f64,
    /// Incoming first, in the partonic centre of mass with leg 0 along `+z`.
    momenta: Vec<Momentum>,
    /// `dξ₀/ξ₀ dξ₁/ξ₁ dR_n` per unit of the uniforms, `R_n` without powers of `2π`.
    weight: f64,
}

impl BornMap {
    fn new(
        set: &DiagramSet,
        legs: &Legs,
        evaluated: &EvaluatedModel,
        sqrt_s: f64,
        [low, high]: [f64; 2],
    ) -> Result<Self, ProtonNloError> {
        let s = sqrt_s * sqrt_s;
        let outgoing = &legs.pdg()[legs.n_in()..];
        let energy = if let [pdg] = outgoing {
            let mass = mass_of(*pdg, evaluated);
            if mass == 0.0 {
                return Err(ProtonNloError::NoMassFloor(legs.clone()));
            }
            if mass >= sqrt_s {
                return Err(ProtonNloError::OutOfReach {
                    legs: legs.clone(),
                    mass,
                    sqrt_s,
                });
            }
            EnergyMap::Fixed(mass * mass / s)
        } else {
            if !(low > 0.0) {
                return Err(ProtonNloError::NoMassFloor(legs.clone()));
            }
            if low >= sqrt_s {
                return Err(ProtonNloError::OutOfReach {
                    legs: legs.clone(),
                    mass: low,
                    sqrt_s,
                });
            }
            let range = [low * low / s, (high * high / s).min(1.0)];
            let [tau_min, tau_max] = range;
            let mut flat = 0;
            let mut poles: Vec<((f64, f64), usize)> = Vec::new();
            for diagram in channel_diagrams(&set.diagrams, evaluated) {
                let pole = DiagramChannel::<f64>::whole_state_resonance(diagram, evaluated)
                    .filter(|&(mass, _)| pole_in_tau(mass, s, tau_min, tau_max));
                match pole {
                    None => flat += 1,
                    Some(pole) => match poles.iter_mut().find(|(known, _)| *known == pole) {
                        Some((_, n)) => *n += 1,
                        None => poles.push((pole, 1)),
                    },
                }
            }
            match TauMixture::from_counts(flat, poles, s, tau_min, tau_max) {
                Some(mixture) => EnergyMap::Resonant(mixture),
                None => EnergyMap::Log(range),
            }
        };
        let maps = born_maps(set, evaluated, sqrt_s);
        Ok(Self {
            energy,
            final_state: ScaledMultiChannel::uniform(
                maps.into_iter()
                    .map(|map| Box::new(map) as Box<dyn ScaledChannel<f64>>)
                    .collect(),
            ),
            s,
        })
    }

    fn ndim(&self) -> usize {
        OUTER_NDIM + self.final_state.channel_ndim()
    }

    fn roles(&self, draw: usize) -> Vec<CoordRole> {
        let mut roles = vec![CoordRole::Tau, CoordRole::Rapidity];
        roles.extend(self.final_state.channel_roles(draw));
        roles
    }

    fn draw(&self, draw: usize, u: &[f64]) -> Drawn {
        let (tau, jacobian) = match &self.energy {
            EnergyMap::Fixed(tau) => (*tau, None),
            EnergyMap::Log([low, high]) => (log_tau(*low, *high, u[0]), Some((high / low).ln())),
            EnergyMap::Resonant(mixture) => {
                let (tau, jacobian) = mixture.draw(u[0]);
                (tau, Some(jacobian))
            }
        };
        let outer = outer_point(tau, jacobian, u[1], self.s);
        let sqrt_shat = outer.sqrt_shat;
        let drawn = self
            .final_state
            .draw_in_channel_at(draw, sqrt_shat, &u[OUTER_NDIM..])
            .momenta;
        let weight = outer.jac * self.final_state.channel_weight_at(draw, sqrt_shat, &drawn);
        let half = 0.5 * sqrt_shat;
        let mut momenta = Vec::with_capacity(3 + drawn.len());
        momenta.push(Momentum::new(half, 0.0, 0.0, half));
        momenta.push(Momentum::new(half, 0.0, 0.0, -half));
        momenta.extend(drawn);
        Drawn {
            xi: [outer.x1, outer.x2],
            sqrt_shat,
            momenta,
            weight,
        }
    }
}

fn mass_of(pdg: i64, evaluated: &EvaluatedModel) -> f64 {
    particle_and_mass(pdg, evaluated).map_or(0.0, |(_, mass)| mass)
}

/// What a channel evaluates at its Born point.
#[derive(Clone, Copy)]
enum Term {
    Born,
    OneLoop,
    /// Index into [`BornSubprocess::collinear`](super::process::BornSubprocess::collinear).
    Collinear(usize),
    /// Index into [`BoundProcess::real`]; the emission is off the incoming leg
    /// `emitter` and takes the position `radiated` among the real legs.
    Real {
        real: usize,
        emitter: usize,
        radiated: usize,
    },
}

/// One integration channel: a map of a Born phase space, for one term of one
/// subprocess.
struct NloChannel {
    term: Term,
    /// Index into [`BoundProcess::born`] of the Born `map` samples; for a real term, the
    /// one its dipoles reduce to.
    born: usize,
    /// The subprocess the value belongs to; its incoming legs are the beams' partons.
    legs: Legs,
    map: Arc<BornMap>,
    /// Which of the final-state maps draws the points.
    draw: usize,
    /// Average and `(2π)^{4−3n}` of the Born's final state.
    factor: f64,
    observable: Arc<dyn Observable>,
    mirrored: bool,
}

impl NloChannel {
    fn part(&self) -> Part {
        match self.term {
            Term::Born => Part::Born,
            Term::OneLoop => Part::OneLoop,
            Term::Collinear(_) => Part::Collinear,
            Term::Real { .. } => Part::Real,
        }
    }

    /// The beam that each incoming leg comes from, for each ordering.
    fn orderings(&self) -> &'static [[usize; 2]] {
        if self.mirrored {
            &[[0, 1], [1, 0]]
        } else {
            &[[0, 1]]
        }
    }
}

/// `σ_NLO` of the production of colour singlets at two proton beams, sampled per
/// channel.
pub struct ProtonNlo<'a> {
    process: BoundProcess<'a>,
    pdf: &'a PdfMember,
    beams: ProtonBeams,
    /// The factorisation scale of each beam, GeV.
    mu_f: [f64; 2],
    channels: Vec<NloChannel>,
    scratch: ThreadLocal<RefCell<PointScratch>>,
}

impl<'a> ProtonNlo<'a> {
    /// `rc` supplies the cuts, which may act on colourless legs and on jets
    /// ([`RunCardCuts`]) and have to bound the final state's mass from below. Its
    /// energies and scales are not read: they are `beams`, `renormalisation` and `mu_f`,
    /// one factorisation scale per beam.
    pub fn new(
        process: &'a NloProcess,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        renormalisation: Renormalisation,
        mu_f: [f64; 2],
        rc: &RunCard,
    ) -> Result<Self, ProtonNloError> {
        let evaluated = process.evaluated();
        Self::with_observables(process, pdf, beams, renormalisation, mu_f, &|legs| {
            let partons = process.born_partons(legs);
            Ok(Arc::new(RunCardCuts::compile(
                rc, legs, partons, evaluated,
            )?))
        })
    }

    /// With any observable in place of a card's cuts. Its
    /// [`mass_range`](Observable::mass_range) is where the Born is sampled, for the real
    /// part the one of the Born it radiates from.
    pub fn with_observables(
        process: &'a NloProcess,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        renormalisation: Renormalisation,
        mu_f: [f64; 2],
        observable: &ObservableOf,
    ) -> Result<Self, ProtonNloError> {
        let evaluated = process.evaluated();
        let bound = process.bind(renormalisation)?;
        let mut channels: Vec<NloChannel> = Vec::new();
        let mut maps: Vec<(Legs, Arc<BornMap>)> = Vec::new();
        for (index, born) in process.born().iter().enumerate() {
            refuse_unsupported(born.legs(), evaluated)?;
            let observable = observable(born.legs())?;
            let map = Arc::new(BornMap::new(
                born.correlated().diagrams(),
                born.legs(),
                evaluated,
                beams.sqrt_s(),
                observable.mass_range(),
            )?);
            maps.push((born.legs().clone(), map.clone()));
            let terms = [
                (Term::Born, born.legs(), born.average()),
                (Term::OneLoop, born.legs(), born.average()),
            ]
            .into_iter()
            .chain(
                (born.collinear().iter().enumerate())
                    .map(|(n, term)| (Term::Collinear(n), term.legs(), term.average())),
            );
            for (term, legs, average) in terms {
                push_channels(
                    &mut channels,
                    NloChannel {
                        term,
                        born: index,
                        legs: legs.clone(),
                        map: map.clone(),
                        draw: 0,
                        factor: average * two_pi_powers(born.legs()),
                        observable: observable.clone(),
                        mirrored: born.mirrored(),
                    },
                );
            }
        }
        for (index, term) in process.real().iter().enumerate() {
            let legs = term.legs();
            let coloured = || ProtonNloError::ColouredFinalState(legs.clone());
            let dipole = term.subprocess().dipoles().first().ok_or_else(coloured)?;
            let Splitting::Initial { a, i, .. } = dipole.splitting else {
                return Err(coloured());
            };
            let born = maps
                .iter()
                .position(|(born, _)| *born == dipole.born)
                .ok_or_else(coloured)?;
            push_channels(
                &mut channels,
                NloChannel {
                    term: Term::Real {
                        real: index,
                        emitter: a,
                        radiated: i,
                    },
                    born,
                    legs: legs.clone(),
                    map: maps[born].1.clone(),
                    draw: 0,
                    factor: term.average() * two_pi_powers(&dipole.born),
                    observable: observable(legs)?,
                    mirrored: term.mirrored(),
                },
            );
        }
        Ok(Self {
            process: bound,
            pdf,
            beams,
            mu_f,
            channels,
            scratch: ThreadLocal::new(),
        })
    }

    /// Replace the [technical cut](super::process::TECHNICAL_CUT) of the real part.
    pub fn set_technical_cut(&mut self, fraction: f64) {
        for real in &mut self.process.real {
            real.set_technical_cut(fraction);
        }
    }

    /// Restrict the dipoles' phase space, and their integrals with it. `σ_NLO` does
    /// not depend on it; how it is shared between the collinear and real parts does.
    pub fn set_dipole_cut(&mut self, cut: DipoleCut) {
        self.process.set_dipole_cut(cut);
    }

    /// Integrate every part in one run. The result is in pb. The incoming legs of each
    /// of its terms are the partons drawn from the beams, so that
    /// [`NloCrossSection::correction_of`] separates the initial states.
    pub fn integrate(&self, budget: Budget, seed: u64, stop: &StopSignal) -> NloCrossSection {
        let labels: Vec<(Part, Legs)> = self
            .channels
            .iter()
            .map(|c| (c.part(), c.legs.clone()))
            .collect();
        integrate_labelled(self, &self.process, &labels, budget, seed, stop)
    }

    /// `x f(x)` of parton `pdg` in `beam`, at that beam's factorisation scale.
    fn density(&self, beam: usize, pdg: i64, x: f64) -> f64 {
        // `ξ/x` at the lower limit can round to just above one.
        let mu_f = self.mu_f[beam];
        self.pdf.xfx_q2(pdg as i32, x.min(1.0), mu_f * mu_f)
    }

    /// Both densities at the momentum fractions `x` of the channel's incoming legs, with
    /// leg `n` from beam `beams[n]`.
    fn luminosity(&self, channel: &NloChannel, beams: [usize; 2], x: [f64; 2]) -> f64 {
        let pdg = channel.legs.pdg();
        self.density(beams[0], pdg[0], x[0]) * self.density(beams[1], pdg[1], x[1])
    }

    /// The laboratory momenta of `momenta`, given in the frame of a Born point with
    /// fractions `xi`, when leg `n` comes from beam `beams[n]`.
    fn laboratory(&self, xi: [f64; 2], beams: [usize; 2], momenta: &[Momentum]) -> Vec<Momentum> {
        let energies = self.beams.energies();
        let [along, against] = [0, 1].map(|n| xi[n] * energies[beams[n]]);
        let beta = (along - against) / (along + against);
        momenta
            .iter()
            .map(|p| {
                let p = boost_z(*p, beta);
                if beams[0] == 0 {
                    p
                } else {
                    Momentum::new(p.e(), p.px(), -p.py(), -p.pz())
                }
            })
            .collect()
    }

    /// The channel's beam orderings in which the observable accepts the outgoing
    /// momenta, given in the frame of a Born point with fractions `xi`.
    fn accepted<'c>(
        &'c self,
        channel: &'c NloChannel,
        xi: [f64; 2],
        outgoing: FinalState<'c>,
    ) -> impl Iterator<Item = [usize; 2]> + 'c {
        channel.orderings().iter().copied().filter(move |&beams| {
            channel.observable.accepts(&FinalState {
                colourless: &self.laboratory(xi, beams, outgoing.colourless),
                partons: &self.laboratory(xi, beams, outgoing.partons),
            })
        })
    }

    /// The terms at Born kinematics.
    fn born_value(
        &self,
        channel: &NloChannel,
        point: &Drawn,
        emission: &[f64],
        scratch: &mut PointScratch,
    ) -> f64 {
        let born = &self.process.born[channel.born];
        let xi = point.xi;
        let outgoing = born.final_state(&point.momenta, scratch);
        let orderings: Vec<[usize; 2]> = self.accepted(channel, xi, outgoing).collect();
        if orderings.is_empty() || point.weight == 0.0 {
            return 0.0;
        }
        let at = born.point(&point.momenta, scratch);
        let sum = |fold: &dyn Fn([usize; 2]) -> f64| -> f64 {
            orderings.iter().map(|&beams| fold(beams)).sum()
        };
        let luminosity = |beams| self.luminosity(channel, beams, xi);
        let folded = match channel.term {
            Term::Born => at.born * sum(&luminosity),
            Term::OneLoop => born.one_loop(&at).unwrap_or(0.0) * sum(&luminosity),
            Term::Collinear(n) => {
                let splittings = born.subprocess().collinear()[n].splittings();
                let pdg = channel.legs.pdg();
                sum(&|beams| {
                    let leg_term = |&(leg, splitting)| {
                        let other = 1 - leg;
                        let mu_f = self.mu_f[beams[leg]];
                        let operator = born.collinear(&at, leg, splitting, mu_f);
                        let density = |x: f64| self.density(beams[leg], pdg[leg], xi[leg] / x);
                        let restriction = born.collinear_restriction(&at, leg, splitting);
                        (convolved(&operator, xi[leg], emission[0], density)
                            + restricted(&restriction, xi[leg], emission[0], density))
                            * self.density(beams[other], pdg[other], xi[other])
                    };
                    splittings.iter().map(leg_term).sum()
                })
            }
            Term::Real { .. } => unreachable!("not at Born kinematics"),
        };
        folded * channel.factor * point.weight / (2.0 * point.sqrt_shat * point.sqrt_shat)
    }

    /// The real part.
    fn real_value(
        &self,
        channel: &NloChannel,
        point: Drawn,
        emission: &[f64],
        scratch: &mut PointScratch,
    ) -> f64 {
        let Term::Real {
            real,
            emitter,
            radiated,
        } = channel.term
        else {
            unreachable!("a term at Born kinematics")
        };
        let other = 1 - emitter;
        // 1 − x = (1 − ξ)t² and ṽ = (1 − x) sin²(πr/2): what the subtraction leaves is
        // singular as the inverse square root at both ends of ṽ and milder at x = 1.
        let [t, r, azimuth] = [emission[0], emission[1], emission[2]];
        let open = 1.0 - point.xi[emitter];
        let one_minus_x = open * t * t;
        let (sin, cos) = (0.5 * PI * r).sin_cos();
        let volume = (2.0 * open * t) * (one_minus_x * PI * sin * cos) * (2.0 * PI);
        let emitted = InitialInitialEmission {
            one_minus_x,
            v_i: one_minus_x * sin * sin,
            phi: 2.0 * PI * azimuth,
        }
        .emit(&point.momenta[emitter], &point.momenta[other]);
        if volume == 0.0 || point.weight == 0.0 {
            return 0.0;
        }
        let mut momenta = point.momenta;
        for p in &mut momenta[2..] {
            *p = emitted.recoil.apply(p);
        }
        momenta[emitter] = emitted.p_a;
        momenta.insert(radiated, emitted.p_i);
        let mut eta = point.xi;
        eta[emitter] /= 1.0 - one_minus_x;
        // Indexed by the beam of leg 0; the densities do not depend on the dipole.
        let luminosity: Vec<f64> = (channel.orderings().iter())
            .map(|&beams| self.luminosity(channel, beams, eta))
            .collect();
        let weight = |outgoing: &FinalState| {
            self.accepted(channel, point.xi, *outgoing)
                .map(|beams| luminosity[beams[0]])
                .sum()
        };
        let value = self.process.real[real].eval_weighted(&momenta, &weight, scratch);
        let s_real = point.sqrt_shat * point.sqrt_shat / (1.0 - one_minus_x);
        value * channel.factor * point.weight * emitted.weight * volume / (2.0 * s_real)
    }
}

/// `∫_ξ¹ dx { above(x) F(x) − plus(x) F(1) } + endpoint(ξ) F(1)` as the integrand of
/// `u ∈ (0, 1)`, with `F(x)` the `density` at `ξ/x` and `1 − x = (1 − ξ)u²`, which
/// removes the logarithm at `x = 1`.
fn convolved(operator: &PlusDistribution, xi: f64, u: f64, density: impl Fn(f64) -> f64) -> f64 {
    let at_one = density(1.0);
    let boundary = operator.endpoint(xi) * at_one;
    let one_minus_x = (1.0 - xi) * u * u;
    // Below this the two terms agree to rounding, and their difference has no weight.
    if one_minus_x < 1e-13 {
        return boundary;
    }
    let x = 1.0 - one_minus_x;
    let subtracted = operator.above(x) * density(x) - operator.plus(x) * at_one;
    subtracted * 2.0 * (1.0 - xi) * u + boundary
}

/// `∫_ξ¹ dx r(x) F(x)` in the variable of [`convolved`], for the regular function `r`
/// that a dipole cut adds to its operator.
fn restricted(added: &KRestriction, xi: f64, u: f64, density: impl Fn(f64) -> f64) -> f64 {
    let x = 1.0 - (1.0 - xi) * u * u;
    match added.at(x) {
        0.0 => 0.0,
        value => value * density(x) * 2.0 * (1.0 - xi) * u,
    }
}

/// One channel for each final-state map of `template`'s Born.
fn push_channels(channels: &mut Vec<NloChannel>, template: NloChannel) {
    for draw in 0..template.map.final_state.channels().len() {
        channels.push(NloChannel {
            draw,
            legs: template.legs.clone(),
            map: template.map.clone(),
            observable: template.observable.clone(),
            ..template
        });
    }
}

/// Only colour singlets from two coloured beams: every dipole is then initial–initial.
fn refuse_unsupported(legs: &Legs, evaluated: &EvaluatedModel) -> Result<(), ProtonNloError> {
    let coloured =
        |pdg: &i64| particle_by_pdg(evaluated.model(), *pdg).is_some_and(|p| p.color != 1);
    let (incoming, outgoing) = legs.pdg().split_at(legs.n_in());
    if incoming.len() != 2 || !incoming.iter().all(coloured) {
        return Err(ProtonNloError::ColourlessBeam(legs.clone()));
    }
    if outgoing.iter().any(coloured) {
        return Err(ProtonNloError::ColouredFinalState(legs.clone()));
    }
    Ok(())
}

impl ChannelIntegrand for ProtonNlo<'_> {
    fn channel_count(&self) -> usize {
        self.channels.len()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.coordinate_roles(channel).len()
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let channel = &self.channels[channel];
        let mut roles = channel.map.roles(channel.draw);
        match channel.term {
            Term::Born | Term::OneLoop => {}
            Term::Collinear(_) => roles.push(CoordRole::Invariant),
            Term::Real { .. } => {
                roles.extend([CoordRole::Invariant, CoordRole::Polar, CoordRole::Azimuth]);
            }
        }
        roles
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let channel = &self.channels[channel];
        let (born, emission) = u.split_at(channel.map.ndim());
        let point = channel.map.draw(channel.draw, born);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        match channel.term {
            Term::Real { .. } => self.real_value(channel, point, emission, scratch),
            _ => self.born_value(channel, &point, emission, scratch),
        }
    }

    fn share_count(&self) -> usize {
        SIGN_SHARES
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let value = self.value_in_channel(channel, u);
        split_by_sign(self.channels[channel].part(), value, shares);
        value
    }
}

#[cfg(test)]
pub(in crate::nlo) mod tests;
