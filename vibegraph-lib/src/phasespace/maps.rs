//! The choices a phase-space map leaves open, and how a run settles them.
//!
//! Every choice here is a different parametrisation of the same phase space:
//! the estimator is unbiased under any of them, and what moves is the variance
//! of the weight — the evaluations a run needs to reach an accuracy. Each is a
//! map MadEvent applies, or one this code applies that MadEvent leaves to its
//! adaptive grid. [`MapOptions`] is what a caller
//! asks for, each choice either named or left to the rule that reads the
//! process; [`MapChoices`] is what a run actually integrated under, banked in
//! the artifact so an event sample is drawn from the maps its grids were
//! trained on rather than from whatever the current default happens to be.
//!
//! The rules in [`MapOptions::resolve`] are measurements, not opinions: each
//! `Auto` picks the option that measured best on the process class the rule
//! recognises, and keeps the [`MapChoices::LEGACY`] option where no measurement
//! favours another. A rule with no measurement behind it is not
//! written down as a rule.

use crate::helas::repr::Real;
use serde::{Deserialize, Serialize};

use crate::cuts::{forced_lines, Cuts};
use crate::diagrams::diagram::Diagram;
use crate::ufo::EvaluatedModel;

use super::diagram_channel::{AngleShape, DiagramChannel};

/// How a 2-body split of the decay tree draws its decay angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAngle {
    /// Flat in `cos θ` and `φ` against the collision-CM axes: MadEvent's map, and
    /// that of every artifact written before the choices were banked.
    Isotropic,
    /// Flat in `cos θ*` from the parent's direction of flight, confined to the
    /// angles at which both daughters clear their cut-implied energy floors, on
    /// every split whose parent moves ([`AngleShape::Windowed`]).
    Windowed,
    /// The soft-shaped map `∝ 1/(E₁E₂)` ([`AngleShape::Soft`]) on the splits with a
    /// single massless vector daughter — a gluon or photon emission, where a
    /// splitting kernel is soft-singular — and isotropic elsewhere.
    SoftEmission,
    /// The soft-shaped map on every split whose parent moves.
    SoftAll,
}

/// How a hadronic run draws `τ = ŝ/s` over `[τ_min, τ_max]`: from the
/// cut-implied floor up to one, or to the ceiling a decay-chain window on the
/// whole final state sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TauMap {
    /// `τ = τ_min^(1−u) τ_max^u`, density `∝ 1/τ`: the rule's choice on three
    /// final-state legs or more and where a resonance spans the whole final state
    /// ([`MapOptions::resolve`]), and the map of an artifact that records no choice.
    Log,
    /// Density `∝ 1/τ²`, MadEvent's `transpole(pole = −2)` for a hadronic run with
    /// no resonance spanning the whole final state. The rule's choice on two
    /// final-state legs without one.
    InverseSquare,
    /// The channel-averaged density of MadEvent's per-channel `τ` maps: each
    /// `(group, diagram)` channel whose diagram carries a finite-width resonance
    /// spanning the whole final state, with its pole inside `[τ_min, τ_max]`,
    /// contributes a Breit–Wigner in `τ` at that pole (MadEvent's
    /// `transpole(pole = M²/s, width = MΓ/s)`, at the model's own width), and
    /// every other channel contributes the [`TauMap::Log`] density. Each channel
    /// weighs `1/N`. With no pole in range it is [`TauMap::Log`] bit for bit.
    ///
    /// The rule's choice where such a resonance is narrow
    /// ([`ProcessShape::narrow_whole_state_resonance`]): a peak the log map gives
    /// almost none of its unit interval, which a VEGAS grid on that coordinate
    /// cannot find.
    BreitWigner,
}

/// The order a peripheral chain's rungs are drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RungOrder {
    /// Outward from beam 0, the nesting of the diagram's spacelike lines.
    Derived,
    /// The same rungs in reverse, so the chain draws its transfers against the
    /// running remainder from the other end.
    Reversed,
}

/// The order a split whose two daughters both carry a finite-width resonance
/// draws their invariants in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairOrder {
    /// The left daughter first, on its Breit–Wigner, and the right over the range
    /// the left leaves: the map of every artifact written before the choice was
    /// banked. Below the two poles' sum (`H → ZZ*`) it covers only the half of
    /// the parent's peak with the left daughter on shell.
    Ordered,
    /// Either daughter first with probability ½, the density the mean of the
    /// two orders' ([`DiagramChannel::with_symmetric_pairs`]).
    Symmetric,
}

/// What a caller asks of the maps: each choice named, or `None` for the rule in
/// [`MapOptions::resolve`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapOptions {
    pub split_angle: Option<SplitAngle>,
    pub tau: Option<TauMap>,
    pub rung_order: Option<RungOrder>,
    pub pair_order: Option<PairOrder>,
}

/// The maps a run integrates under, every choice settled. Banked in the
/// artifact; a generator rebuilds its channels from these and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapChoices {
    pub(crate) split_angle: SplitAngle,
    pub(crate) tau: TauMap,
    pub(crate) rung_order: RungOrder,
    pub(crate) pair_order: PairOrder,
}

/// What the rule needs to know about a process to settle the choices: read off
/// the channels a decomposition builds, not off the process string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessShape {
    /// Splits with a single massless vector daughter whose parent can move, summed
    /// over the channel set. Zero means [`SplitAngle::SoftEmission`] shapes nothing.
    pub(crate) soft_emission_splits: usize,
    /// The longest peripheral chain any channel draws.
    pub(crate) max_rungs: usize,
    /// Splits whose two daughters both carry a finite-width resonance, summed
    /// over the channel set: the splits [`PairOrder`] decides.
    pub(crate) resonant_pair_splits: usize,
    /// Whether any channel's diagram carries a finite-width s-channel resonance
    /// spanning the whole final state, whose peak then sits in the `τ` draw.
    pub(crate) whole_state_resonance: bool,
    /// Whether one of those resonances has its pole inside the `τ` range and a
    /// peak narrower than [`NARROW_TAU_SHARE`] of the log map's unit interval
    /// ([`narrow_in_tau`]).
    pub(crate) narrow_whole_state_resonance: bool,
    /// Whether the cuts bound the jets' scalar `pT` sum from above, below the
    /// collider energy, on a final state of at least two jets
    /// ([`Cuts::upper_multijet_ht_bound`]).
    pub(crate) bounded_multijet_ht: bool,
    /// Whether the cuts leave `ŝ` without a lower bound, so the `τ` range starts
    /// at a floor of the sampling's own ([`ShatDraw::open`]).
    pub(crate) open_shat: bool,
    /// The most final-state legs any channel's core process has, a particle a
    /// decay chain decays counting as one ([`core_legs`]).
    pub(crate) core_legs: usize,
}

/// The final-state legs of `diagram`'s core process: its outgoing legs, with the
/// products of each line a decay chain forces on shell counted as the one
/// particle that decays. A line among another's products is part of that one.
fn core_legs(diagram: &Diagram, model: &EvaluatedModel) -> usize {
    let decays = forced_lines(diagram, model);
    let merged: usize = decays
        .iter()
        .filter(|d| {
            !decays
                .iter()
                .any(|o| o.slots != d.slots && o.slots & d.slots == d.slots)
        })
        .map(|d| d.slots.count_ones() as usize - 1)
        .sum();
    diagram.n_ext() - diagram.n_in - merged
}

/// The `τ` range a hadronic integrand draws over, and where its lower end comes
/// from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShatDraw {
    pub(crate) tau_min: f64,
    pub(crate) tau_max: f64,
    /// The cuts give no lower bound: `tau_min` is chosen by the sampling, below
    /// what the cross section resolves.
    pub(crate) open: bool,
}

impl ShatDraw {
    /// The range `cuts` bound at hadronic invariant `s`, its lower end zero where
    /// they give none.
    pub(crate) fn of_cuts<B: ChannelBounds + ?Sized>(cuts: &B, s: f64) -> ShatDraw {
        let (tau_min, tau_max) = cuts.tau_range(s);
        ShatDraw {
            tau_min,
            tau_max,
            open: false,
        }
    }
}

/// The share of the logarithmic `τ` map's unit interval below which a
/// whole-state resonance's peak counts as narrow: there, fewer than one draw in a
/// thousand lands within a width of the pole.
///
/// The measured rows bracket it. The `Z` of Drell–Yan sits at about `5e-3`
/// (`2Γ/M = 0.055` over `ln(τ_max/τ_min) ≈ 11` at `m_ll > 50 GeV`, 13 TeV) and the
/// log map resolves it, as it does a 1 MeV `Vz` at 3.5 TeV confined to its decay
/// chain's `bwcutoff` window (about `1e-2` of the bounded range). The same `Vz`
/// without the window, in `p p > h z`, sits at `7e-8`: under the log map five
/// seeds at 100k × 8 scatter by 17% (147640 to 224658 pb), at in-run `χ²/dof` up
/// to 52.
pub(crate) const NARROW_TAU_SHARE: f64 = 1e-3;

/// Whether a whole-state resonance of `mass` and `width` is narrow in the `τ`
/// draw over `[tau_min, tau_max]` at hadronic invariant `s`: its pole `M²/s` lies
/// strictly inside the range, and its peak's share of the logarithmic map's unit
/// interval, `(2Γ/M)/ln(τ_max/τ_min)` to first order in `Γ/M`, is below
/// [`NARROW_TAU_SHARE`]. A range with no positive floor has no log map and
/// nothing is narrow in it.
pub(crate) fn narrow_in_tau(mass: f64, width: f64, s: f64, tau_min: f64, tau_max: f64) -> bool {
    tau_min > 0.0
        && tau_max > tau_min
        && pole_in_tau(mass, s, tau_min, tau_max)
        && 2.0 * width / mass / (tau_max / tau_min).ln() < NARROW_TAU_SHARE
}

/// Whether a pole of `mass` lies strictly inside the `τ` range at hadronic
/// invariant `s`: `τ_min < M²/s < τ_max`.
pub(crate) fn pole_in_tau(mass: f64, s: f64, tau_min: f64, tau_max: f64) -> bool {
    let pole = mass * mass / s;
    pole > tau_min && pole < tau_max
}

/// The `[τ_min, τ_max]` a hadronic run's `τ` map draws over at hadronic
/// invariant `s`: from the cut-implied `ŝ_min/s` up to one, or to `ŝ_max/s`
/// where a decay-chain window on the whole final state bounds `ŝ`
/// ([`Cuts::shat_max`]), and never below the floor. Cuts that need more than the
/// collision has leave the one point `τ = 1`, which they reject. At `τ_max = 1` the
/// bounded logarithmic and inverse-square maps are their unbounded forms bit for
/// bit (`1^u = 1`, `1/1 = 1`).
pub(crate) fn tau_range(cuts: &Cuts, s: f64) -> (f64, f64) {
    let tau_min = (cuts.shat_min() / s).min(1.0);
    (tau_min, (cuts.shat_max() / s).min(1.0).max(tau_min))
}

/// What a channel and the `τ` range read off the cuts they are built under: the
/// bounds that hold over the accepted region, which shape where a map puts its
/// density.
///
/// Below a timelike or energy floor a channel keeps a positive density rather
/// than an exact zero ([`DiagramChannel::with_timelike_floors`]), which is
/// consistent only where every configuration below the floor carries integrand
/// zero. A mixture whose terms are cut by different filters therefore builds
/// every channel under bounds that hold over the union of the filters' accepted
/// regions ([`UnionBounds`]), not under any one filter's.
pub(crate) trait ChannelBounds {
    /// [`Cuts::spacelike_floor`].
    fn spacelike_floor(&self) -> f64;
    /// [`Cuts::timelike_floor`].
    fn timelike_floor(&self, slots: u64) -> f64;
    /// [`Cuts::energy_floor`].
    fn energy_floor(&self, slots: u64) -> f64;
    /// [`Cuts::single_leg_transfer_bound`].
    fn single_leg_transfer_bound(&self, slots: u64, products: u64) -> Option<f64>;
    /// [`Cuts::bwcutoff`].
    fn bwcutoff(&self) -> f64;
    /// [`tau_range`] at hadronic invariant `s`.
    fn tau_range(&self, s: f64) -> (f64, f64);
    /// [`Cuts::upper_multijet_ht_bound`].
    fn upper_multijet_ht_bound(&self) -> Option<f64>;
}

impl ChannelBounds for Cuts {
    fn spacelike_floor(&self) -> f64 {
        Cuts::spacelike_floor(self)
    }
    fn timelike_floor(&self, slots: u64) -> f64 {
        Cuts::timelike_floor(self, slots)
    }
    fn energy_floor(&self, slots: u64) -> f64 {
        Cuts::energy_floor(self, slots)
    }
    fn single_leg_transfer_bound(&self, slots: u64, products: u64) -> Option<f64> {
        Cuts::single_leg_transfer_bound(self, slots, products)
    }
    fn bwcutoff(&self) -> f64 {
        Cuts::bwcutoff(self)
    }
    fn tau_range(&self, s: f64) -> (f64, f64) {
        tau_range(self, s)
    }
    fn upper_multijet_ht_bound(&self) -> Option<f64> {
        Cuts::upper_multijet_ht_bound(self)
    }
}

/// The bounds holding over the union of several filters' accepted regions: each
/// floor the weakest of the filters' and the `τ` range the hull of theirs. Over
/// one filter these are that filter's bounds bit for bit.
pub(crate) struct UnionBounds<'a>(pub(crate) &'a [&'a Cuts]);

impl UnionBounds<'_> {
    fn weakest(&self, bound: impl Fn(&Cuts) -> f64) -> f64 {
        self.0
            .iter()
            .map(|&c| bound(c))
            .reduce(f64::min)
            .expect("bounds over at least one filter")
    }
}

impl ChannelBounds for UnionBounds<'_> {
    fn spacelike_floor(&self) -> f64 {
        self.weakest(Cuts::spacelike_floor)
    }
    fn timelike_floor(&self, slots: u64) -> f64 {
        self.weakest(|c| c.timelike_floor(slots))
    }
    fn energy_floor(&self, slots: u64) -> f64 {
        self.weakest(|c| c.energy_floor(slots))
    }
    fn single_leg_transfer_bound(&self, slots: u64, products: u64) -> Option<f64> {
        self.0
            .iter()
            .map(|c| c.single_leg_transfer_bound(slots, products))
            .reduce(|a, b| Some(a?.min(b?)))
            .expect("bounds over at least one filter")
    }
    /// `bwcutoff` is the run card's, the same for every filter compiled from it.
    fn bwcutoff(&self) -> f64 {
        let bwcutoff = self.0[0].bwcutoff();
        debug_assert!(self.0.iter().all(|c| c.bwcutoff() == bwcutoff));
        bwcutoff
    }
    fn tau_range(&self, s: f64) -> (f64, f64) {
        self.0
            .iter()
            .map(|c| tau_range(c, s))
            .reduce(|(lo, hi), (l, h)| (lo.min(l), hi.max(h)))
            .expect("bounds over at least one filter")
    }
    /// The loosest of the filters' bounds, and none where any filter has none:
    /// the union's accepted region is bounded only where every filter's is.
    fn upper_multijet_ht_bound(&self) -> Option<f64> {
        self.0
            .iter()
            .map(|c| c.upper_multijet_ht_bound())
            .reduce(|a, b| Some(a?.max(b?)))
            .expect("bounds over at least one filter")
    }
}

impl ProcessShape {
    /// Read the shape off the channels `diagrams` decompose into, built as
    /// [`MapChoices::channel`] builds them but before any map option is applied.
    pub(crate) fn of<'d, B: ChannelBounds + ?Sized>(
        diagrams: impl IntoIterator<Item = &'d Diagram>,
        model: &EvaluatedModel,
        sqrt_s: f64,
        cuts: &B,
    ) -> Self {
        let range = ShatDraw::of_cuts(cuts, sqrt_s * sqrt_s);
        Self::over(diagrams, model, sqrt_s, cuts, range)
    }

    /// [`of`](Self::of), with the `τ` range drawn over given rather than read off
    /// the cuts.
    pub(crate) fn over<'d, B: ChannelBounds + ?Sized>(
        diagrams: impl IntoIterator<Item = &'d Diagram>,
        model: &EvaluatedModel,
        sqrt_s: f64,
        cuts: &B,
        range: ShatDraw,
    ) -> Self {
        let floor = cuts.spacelike_floor();
        let s = sqrt_s * sqrt_s;
        let ShatDraw {
            tau_min,
            tau_max,
            open,
        } = range;
        let mut shape = ProcessShape {
            open_shat: open,
            bounded_multijet_ht: cuts.upper_multijet_ht_bound().is_some_and(|ht| ht < sqrt_s),
            ..ProcessShape::default()
        };
        for d in diagrams {
            let channel = DiagramChannel::<f64>::from_diagram_regulated(d, model, sqrt_s, floor);
            let emitters = DiagramChannel::<f64>::massless_vector_slots(d, model);
            shape.soft_emission_splits +=
                channel.splits_selected(&DiagramChannel::<f64>::soft_emission_rule(emitters));
            shape.max_rungs = shape.max_rungs.max(channel.rung_count());
            shape.core_legs = shape.core_legs.max(core_legs(d, model));
            shape.resonant_pair_splits += channel.resonant_pair_splits();
            if let Some((mass, width)) = DiagramChannel::<f64>::whole_state_resonance(d, model) {
                shape.whole_state_resonance = true;
                shape.narrow_whole_state_resonance |=
                    narrow_in_tau(mass, width, s, tau_min, tau_max);
            }
        }
        shape
    }
}

impl MapChoices {
    /// The maps every artifact written before the choices were banked was
    /// integrated under.
    pub const LEGACY: MapChoices = MapChoices {
        split_angle: SplitAngle::Isotropic,
        tau: TauMap::Log,
        rung_order: RungOrder::Derived,
        pair_order: PairOrder::Ordered,
    };

    /// One diagram's phase-space channel under these choices: the regulated
    /// decomposition with the cut-implied timelike floors, each line a decay chain
    /// forces on shell confined to its `bwcutoff` window, the chosen angular map
    /// on the splits it selects, the chosen rung order and the chosen pair order,
    /// and each peripheral rung's transfer bound held to what the single-leg cuts
    /// on either side of its line prove. The one place a channel is built for
    /// integration, so an integrator and the generator replaying its grids cannot
    /// disagree about the map.
    ///
    /// The bounds are read at `f64` and carried into the scalar field `F` as
    /// they enter the builders, so the channel at `F = f64` is the one built from
    /// them directly.
    pub(crate) fn channel<F: Real, B: ChannelBounds + ?Sized>(
        &self,
        diagram: &Diagram,
        model: &EvaluatedModel,
        sqrt_s: F,
        cuts: &B,
    ) -> DiagramChannel<F> {
        let cast = |x: f64| F::from(x).expect("a cut bound fits the scalar field");
        let channel = DiagramChannel::<F>::from_diagram_regulated(
            diagram,
            model,
            sqrt_s,
            cast(cuts.spacelike_floor()),
        )
        .with_timelike_floors(&|slots| cast(cuts.timelike_floor(slots)));
        let forced = forced_lines(diagram, model);
        let channel = if forced.is_empty() {
            channel
        } else {
            let bwcutoff = cuts.bwcutoff();
            channel.with_forced_windows(&|slots| {
                let line = forced.iter().find(|l| l.slots == slots)?;
                let (lo, hi) = line.mass_window(bwcutoff)?;
                Some((cast(lo.max(0.0).powi(2)), cast(hi * hi)))
            })
        };
        let energy_floor = |slots: u64| cast(cuts.energy_floor(slots));
        let emitters = DiagramChannel::<F>::massless_vector_slots(diagram, model);
        let emission = DiagramChannel::<F>::soft_emission_rule(emitters);
        let channel = match self.split_angle {
            SplitAngle::Isotropic => channel,
            SplitAngle::Windowed => {
                channel.with_split_angles(&|_, _| Some(AngleShape::Windowed), &energy_floor)
            }
            SplitAngle::SoftEmission => channel.with_split_angles(
                &|l, r| emission(l, r).then_some(AngleShape::Soft),
                &energy_floor,
            ),
            SplitAngle::SoftAll => {
                channel.with_split_angles(&|_, _| Some(AngleShape::Soft), &energy_floor)
            }
        };
        let channel = match self.rung_order {
            RungOrder::Derived => channel,
            RungOrder::Reversed => {
                let order: Vec<usize> = (0..channel.rung_count()).rev().collect();
                channel.with_rung_order(&order)
            }
        };
        let channel = match self.pair_order {
            PairOrder::Ordered => channel,
            PairOrder::Symmetric => channel.with_symmetric_pairs(),
        };
        let products = forced.iter().fold(0u64, |m, l| m | l.slots);
        channel.with_side_transfer_bounds(&|slots| {
            cuts.single_leg_transfer_bound(slots, products).map(cast)
        })
    }

    /// One line naming each choice and whether the rule or the caller made it.
    pub(crate) fn describe(&self, asked: &MapOptions) -> String {
        let how = |named: bool| if named { "" } else { " (auto)" };
        format!(
            "split-angle {}{}, tau {}{}, rung-order {}{}, pair-order {}{}",
            self.split_angle.name(),
            how(asked.split_angle.is_some()),
            self.tau.name(),
            how(asked.tau.is_some()),
            self.rung_order.name(),
            how(asked.rung_order.is_some()),
            self.pair_order.name(),
            how(asked.pair_order.is_some()),
        )
    }
}

impl MapOptions {
    /// Every choice named: what a generator asks for, replaying an artifact.
    pub fn fixed(choices: MapChoices) -> Self {
        MapOptions {
            split_angle: Some(choices.split_angle),
            tau: Some(choices.tau),
            rung_order: Some(choices.rung_order),
            pair_order: Some(choices.pair_order),
        }
    }

    /// Settle every unnamed choice by the rule for `shape`.
    ///
    /// Measured as evaluations the convergence stop needs to reach a χ²-scaled
    /// 0.1%, twenty seeds or more per arm, as a ratio to the map it replaces:
    ///
    /// * `split_angle`: [`SplitAngle::SoftAll`], the soft-shaped map on every
    ///   split whose parent moves. `p p > l+ l- j` 0.50 ± 0.02 of isotropic,
    ///   `g u > e+ e- u` 0.85 ± 0.02 (160 seeds), `g g > g u u~` 1.02 ± 0.09 of
    ///   [`SplitAngle::SoftEmission`]; on `u u~ > g g g`, where every moving split
    ///   has a gluon daughter, it is the soft-emission map, 0.67 of isotropic. A
    ///   `2 → 2` process has no moving split, so every choice draws the same points.
    /// * `tau`: [`TauMap::Log`], and MadEvent's [`TauMap::InverseSquare`] on a
    ///   core process of two final-state legs ([`MAX_INVERSE_SQUARE_LEGS`]) that no
    ///   finite-width resonance spans ([`ProcessShape::whole_state_resonance`]).
    ///   There `1/τ²` reads `p p > j j` 0.77 ± 0.03 and `p p > b b~` 0.65 ± 0.05 of
    ///   the log map in error² × evaluations (the latter stops on the iteration
    ///   floor), and a contact operator that dominates `u u~ > t t~` costs it
    ///   nothing. Drell–Yan reads 1.06 ± 0.05 the other way: its peak sits in the
    ///   `τ` draw.
    ///
    ///   With three legs or more `1/τ²` gains little and can lose the cross
    ///   section. Effective points per point kept, log against `1/τ²`, medians of
    ///   five seeds on single subprocesses at 13.6 TeV: `g g > t t~ g` 0.29 and
    ///   0.28; `u d > u d z QCD=0` 0.41 and 0.31; `u u > z z u u QCD=0` 0.12 and
    ///   0.053, and 0.12 and 0.003 with a dominating quartic operator.
    ///   `u u > d d e+ mu+ ve vm` reads 17% low under `1/τ²`, 2.49 ± 0.11 fb against
    ///   3.01 ± 0.02, and with a quartic operator's interference alone it is refused
    ///   on four seeds of five; the log map is accepted on all. The cost is on
    ///   neutral processes with an expensive |M|², which `1/τ²` evaluates less
    ///   often: `g g > t t~ g g` takes about 1.5 times the time. MadEvent takes
    ///   `1/τ²` at any number of legs.
    ///
    ///   The rule reads the whole process, not each channel as MadEvent does: one
    ///   diagram with a whole-state resonance keeps every channel on the log map,
    ///   so `p p > b b~ QCD=2`, whose electroweak diagrams carry `Z` and `h`
    ///   propagators spanning the pair, stays on it. Where such a peak is too
    ///   narrow for the log map to find
    ///   ([`ProcessShape::narrow_whole_state_resonance`], [`NARROW_TAU_SHARE`]),
    ///   the rule takes [`TauMap::BreitWigner`]: `p p > h z` through a 1 MeV
    ///   `Vz` at 3.5 TeV, at 100k × 8, scatters by 17% over five seeds under the
    ///   log map; under the Breit–Wigner mixture 25 seeds read 185698 ± 23 pb at
    ///   seed `χ²/dof` 0.78, 3.2e-4 below MadEvent 3.7.1, inside the bound its
    ///   small-width treatment sets.
    ///
    ///   A run card that bounds the jets' scalar `pT` sum from above (`htjmax`
    ///   `> 0`) below the collider energy, on a final state of two jets or more
    ///   ([`ProcessShape::bounded_multijet_ht`]), also takes [`TauMap::Log`]. With
    ///   `HT` capped and `ŝ` free, a high-`ŝ` event has to put its jets forward
    ///   and backward, and `1/τ²` barely samples there. On CMS card 252 (γ + 0–3
    ///   jets, `HT` 40–70 GeV), the untrained mixture at MadGraph's own γ+4j
    ///   events puts the top 10% of the weight `shape/g` at median `√ŝ` 1228 GeV
    ///   against 294 for the rest, carrying 84% of `ΣW`. Under the log map that
    ///   share is 52%, and the largest weight is about 70× smaller. Over twenty
    ///   seeds at `--fixed-budget --neval 120000 --niter 3`, with the refinement
    ///   guard, card 252 reads 0.964 ± 0.016 of MadGraph under `1/τ²` (γ+4j median
    ///   0.62, 9 of 18 seeds off by more than three of their own errors) and
    ///   1.006 ± 0.016 under the log map (γ+4j 0.997 ± 0.055, seed `χ²/dof` 1.58).
    ///   The bound must bind: CMS writes an open-ended bin's maximum as `100000`,
    ///   above `√s`, and that keeps `1/τ²`, as does any card with no `htjmax`,
    ///   which includes the `p p > j j` and `p p > b b~` rows above.
    /// * `rung_order`: [`RungOrder::Derived`]. The reverse reads 1.01 ± 0.02 on
    ///   `u u~ > g g g`, the one row whose two-rung ladders it moves.
    /// * `pair_order`: [`PairOrder::Symmetric`]. The ordered draw leaves half of
    ///   an `H → ZZ*` peak in a Breit–Wigner tail. On `b b~ > c c~ e+ e- mu+ mu-`
    ///   (20 paired seeds, 600k and 1.2M evaluations, 8 iterations) points there
    ///   carried most of the largest single-point weights, and the per-seed
    ///   spread rose with budget, ×1.23. Under the symmetric order it falls,
    ///   ×0.78 (1.888e-9 pb at 1.2M against 3.330e-9), with no point on that half
    ///   above 1e-3 of its iteration. Where both daughters can sit on their poles
    ///   the two orders' densities nearly coincide and the choice moves little.
    ///
    /// The ratios are evaluations measured on the M3 Max host off the 2026-09-23
    /// code, twenty seeds per arm at the banked rows' own cards, with the map
    /// asked for by name. The gate cells were re-read under these rules on
    /// 2026-10-17: `pp_to_jj`'s event sample at minimum `p` 5.6e-2 against its
    /// 1e-4 floor, and the five-seed scatter guards of `pp_to_llj_dyn` and
    /// `pp_to_llj_fixed` at `χ²/dof` 1.03 and 1.39 against their 4.0, the latter
    /// at 0.92 over eighty seeds under either map.
    pub fn resolve(&self, shape: &ProcessShape) -> MapChoices {
        MapChoices {
            split_angle: self.split_angle.unwrap_or(SplitAngle::SoftAll),
            tau: self.tau.unwrap_or_else(|| {
                let (tau, why) = auto_tau(shape);
                tracing::info!("τ map: {} ({why})", tau.name());
                tau
            }),
            rung_order: self.rung_order.unwrap_or(RungOrder::Derived),
            pair_order: self.pair_order.unwrap_or(PairOrder::Symmetric),
        }
    }
}

/// The most final-state legs of the core process for which the rule takes
/// [`TauMap::InverseSquare`].
///
/// A `1/τ²` draw crowds the lower end of the `τ` range. Two legs have most of their
/// cross section there; with more, a process can have it at high `ŝ`, as
/// electroweak boson scattering and an operator that grows with energy do. A
/// channel then collects too few points to refine its grid, and keeps missing the
/// region. See [`MapOptions::resolve`] for the measurements.
const MAX_INVERSE_SQUARE_LEGS: usize = 2;

/// The `τ` map the rule settles for `shape`, and why, as the run logs it.
fn auto_tau(shape: &ProcessShape) -> (TauMap, &'static str) {
    if shape.narrow_whole_state_resonance {
        (
            TauMap::BreitWigner,
            "a resonance spanning the whole final state is too narrow for the log map",
        )
    } else if shape.whole_state_resonance {
        (
            TauMap::Log,
            "a resonance spans the whole final state, and its peak sits in the τ draw",
        )
    } else if shape.bounded_multijet_ht {
        (
            TauMap::Log,
            "the run card bounds the jets' HT from above, below the collider energy, \
             on two jets or more, which forces high-ŝ events into forward jets",
        )
    } else if shape.open_shat {
        (
            TauMap::Log,
            "no cut bounds ŝ from below, and the 1/τ² map would draw every point at the floor",
        )
    } else if shape.core_legs > MAX_INVERSE_SQUARE_LEGS {
        (TauMap::Log, "three or more final-state legs")
    } else {
        (
            TauMap::InverseSquare,
            "two final-state legs, no resonance that spans them, and nothing bounds the jets' HT \
             from above",
        )
    }
}

impl SplitAngle {
    /// The flag spelling of the choice.
    pub(crate) fn name(self) -> &'static str {
        match self {
            SplitAngle::Isotropic => "isotropic",
            SplitAngle::Windowed => "windowed",
            SplitAngle::SoftEmission => "soft-emission",
            SplitAngle::SoftAll => "soft-all",
        }
    }
}

impl TauMap {
    /// The flag spelling of the choice.
    pub(crate) fn name(self) -> &'static str {
        match self {
            TauMap::Log => "log",
            TauMap::InverseSquare => "inverse-square",
            TauMap::BreitWigner => "breit-wigner",
        }
    }
}

impl RungOrder {
    /// The flag spelling of the choice.
    pub(crate) fn name(self) -> &'static str {
        match self {
            RungOrder::Derived => "derived",
            RungOrder::Reversed => "reversed",
        }
    }
}

impl PairOrder {
    /// The flag spelling of the choice.
    pub(crate) fn name(self) -> &'static str {
        match self {
            PairOrder::Ordered => "ordered",
            PairOrder::Symmetric => "symmetric",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lane_close::{assert_rel, assert_rel_scaled};

    /// A lane-built channel's weight and momenta against the `f64` build's,
    /// relative (a component on its leg's energy). Largest difference measured:
    /// 6.2e-12, on the multi-step chains.
    const MAP_REL: f64 = 1e-10;

    #[test]
    fn the_rule_reads_the_whole_state_resonance_and_shapes_every_split() {
        let auto = MapOptions::default();
        let flipped = MapChoices {
            split_angle: SplitAngle::SoftAll,
            tau: TauMap::InverseSquare,
            rung_order: RungOrder::Derived,
            pair_order: PairOrder::Symmetric,
        };
        assert_eq!(auto.resolve(&ProcessShape::default()), flipped);
        let resonant = ProcessShape {
            whole_state_resonance: true,
            ..ProcessShape::default()
        };
        assert_eq!(
            auto.resolve(&resonant),
            MapChoices {
                tau: TauMap::Log,
                ..flipped
            }
        );
        let with = ProcessShape {
            soft_emission_splits: 2,
            max_rungs: 1,
            resonant_pair_splits: 3,
            whole_state_resonance: false,
            narrow_whole_state_resonance: false,
            bounded_multijet_ht: false,
            open_shat: false,
            core_legs: 2,
        };
        assert_eq!(auto.resolve(&with), flipped);
    }

    /// The rule reads real processes the way its documentation says: only
    /// Drell–Yan carries a resonance spanning its final state, two legs without
    /// one take the inverse-square `τ` map and more legs the log map, and every
    /// process takes the soft-shaped angle whether or not it has
    /// a single-gluon split (`u u~ > g g g` has; the lepton pair recoiling against a
    /// gluon has none, its gluon a leg of the root split or of a rung).
    #[test]
    fn the_rule_reads_real_processes() {
        use crate::cuts::{Cuts, ExternalLeg};
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::runcard::RunCard;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let resolve = |process: &str, legs: &[(i32, bool)]| -> (MapChoices, ProcessShape) {
            let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
                .unwrap();
            let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &m)
                .unwrap()
                .into_iter()
                .flat_map(|s| s.diagrams)
                .collect();
            let legs: Vec<ExternalLeg> = legs
                .iter()
                .map(|&(pdg, incoming)| {
                    if incoming {
                        ExternalLeg::incoming(pdg, 0.0)
                    } else {
                        ExternalLeg::outgoing(pdg, 0.0)
                    }
                })
                .collect();
            let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
            let shape = ProcessShape::of(&diagrams, &ev, 500.0, &cuts);
            (MapOptions::default().resolve(&shape), shape)
        };
        let choices = |tau| MapChoices {
            split_angle: SplitAngle::SoftAll,
            tau,
            rung_order: RungOrder::Derived,
            pair_order: PairOrder::Symmetric,
        };
        let dy = resolve(
            "u u~ > e+ e-",
            &[(2, true), (-2, true), (-11, false), (11, false)],
        );
        assert_eq!(dy.0, choices(TauMap::Log));
        assert!(dy.1.whole_state_resonance);
        let jj = resolve(
            "u u~ > d d~",
            &[(2, true), (-2, true), (1, false), (-1, false)],
        );
        assert_eq!(jj.0, choices(TauMap::InverseSquare));
        assert!(!jj.1.whole_state_resonance);
        let llj = resolve(
            "u u~ > e+ e- g",
            &[
                (2, true),
                (-2, true),
                (-11, false),
                (11, false),
                (21, false),
            ],
        );
        assert_eq!(llj.0, choices(TauMap::Log));
        assert_eq!(
            (llj.1.whole_state_resonance, llj.1.soft_emission_splits),
            (false, 0)
        );
        let ggg = resolve(
            "u u~ > g g g",
            &[(2, true), (-2, true), (21, false), (21, false), (21, false)],
        );
        assert_eq!(ggg.0, choices(TauMap::Log));
        assert!(ggg.1.soft_emission_splits > 0);
        assert_eq!(dy.1.resonant_pair_splits, 0);
        // The s-channel `γ*/Z → W⁺W⁻` diagrams: two W pairs under one split.
        let four = resolve(
            "u u~ > e+ ve mu- vm~",
            &[
                (2, true),
                (-2, true),
                (-11, false),
                (12, false),
                (13, false),
                (-14, false),
            ],
        );
        assert!(four.1.resonant_pair_splits > 0);
    }

    /// A narrow whole-state resonance takes the Breit–Wigner mixture, ahead of the
    /// log map a wide one keeps, and a named choice still overrides it.
    #[test]
    fn a_narrow_whole_state_resonance_takes_the_breit_wigner_mixture() {
        let narrow = ProcessShape {
            whole_state_resonance: true,
            narrow_whole_state_resonance: true,
            ..ProcessShape::default()
        };
        assert_eq!(
            MapOptions::default().resolve(&narrow).tau,
            TauMap::BreitWigner
        );
        let asked = MapOptions {
            tau: Some(TauMap::Log),
            ..MapOptions::default()
        };
        assert_eq!(asked.resolve(&narrow).tau, TauMap::Log);
        assert_eq!(TauMap::BreitWigner.name(), "breit-wigner");
    }

    /// The narrowness test reads the pole's position and the peak's share of the
    /// log map's unit interval, on both sides of [`NARROW_TAU_SHARE`].
    #[test]
    fn narrowness_is_the_peak_s_share_of_the_log_map_inside_the_range() {
        let s = 13000.0f64.powi(2);
        let (tau_min, tau_max) = (50.0f64.powi(2) / s, 1.0);
        let l = (tau_max / tau_min).ln();
        // The Z of Drell–Yan: wide in the draw.
        assert!(!narrow_in_tau(91.1876, 2.4952, s, tau_min, tau_max));
        // Widths straddling the threshold at M = 3500 GeV.
        let edge = NARROW_TAU_SHARE * l * 3500.0 / 2.0;
        assert!(narrow_in_tau(3500.0, 0.99 * edge, s, tau_min, tau_max));
        assert!(!narrow_in_tau(3500.0, 1.01 * edge, s, tau_min, tau_max));
        assert!(narrow_in_tau(3500.0, 1e-3, s, tau_min, tau_max));
        // A pole outside the range, below it or above it, is not in the draw.
        assert!(!narrow_in_tau(40.0, 1e-3, s, tau_min, tau_max));
        assert!(!narrow_in_tau(
            3500.0,
            1e-3,
            s,
            tau_min,
            3000.0f64.powi(2) / s
        ));
        // No positive floor, no log map.
        assert!(!narrow_in_tau(3500.0, 1e-3, s, 0.0, tau_max));
    }

    /// The leg count the `τ` rule reads is the core process's: a particle that a
    /// decay chain decays is one leg, whatever its decays decay to in turn, and a
    /// line that is not a chain's leaves its products counted one by one.
    #[test]
    fn a_decayed_particle_is_one_leg_to_the_tau_rule() {
        use crate::cuts::{Cuts, ExternalLeg};
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::runcard::RunCard;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let read = |process: &str| -> (usize, TauMap) {
            let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
                .unwrap();
            let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &m)
                .unwrap()
                .into_iter()
                .flat_map(|s| s.diagrams)
                .collect();
            let first = &diagrams[0];
            let legs: Vec<ExternalLeg> = (0..first.n_ext())
                .map(|i| match i < first.n_in {
                    true => ExternalLeg::incoming(21, 0.0),
                    false => ExternalLeg::outgoing(22, 0.0),
                })
                .collect();
            let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
            let shape = ProcessShape::of(&diagrams, &ev, 13000.0, &cuts);
            assert!(!shape.whole_state_resonance, "{process}");
            (shape.core_legs, MapOptions::default().resolve(&shape).tau)
        };
        let two = (2, TauMap::InverseSquare);
        let three = (3, TauMap::Log);
        assert_eq!(read("g g > t t~"), two);
        assert_eq!(read("g g > t t~, t > w+ b, t~ > w- b~"), two);
        assert_eq!(
            read("g g > t t~, (t > w+ b, w+ > e+ ve), (t~ > w- b~, w- > mu- vm~)"),
            two
        );
        assert_eq!(read("g g > t t~ g"), three);
        assert_eq!(read("g g > t t~ g, (t > w+ b, w+ > e+ ve)"), three);
        assert_eq!(read("g u > z u, z > e+ e-"), two);
        assert_eq!(read("g u > e+ e- u"), three);
        // Diagrams of both counts over one phase space: the higher, in either order.
        let (chain, full) = ("g u > z u, z > e+ e-", "g c > e+ e- c");
        assert_eq!(read(&format!("{chain}\nadd process {full}")), three);
        assert_eq!(read(&format!("{full}\nadd process {chain}")), three);
    }

    /// Three legs take the log map, whatever the log line's other reasons say, and
    /// the line names this one; two legs keep inverse-square, and a resonance is
    /// read before the legs are counted.
    #[test]
    fn the_leg_count_settles_the_tau_map_last() {
        let legs = |core_legs| ProcessShape {
            core_legs,
            ..ProcessShape::default()
        };
        assert_eq!(auto_tau(&legs(2)).0, TauMap::InverseSquare);
        for n in [3, 4, 6] {
            assert_eq!(
                auto_tau(&legs(n)),
                (TauMap::Log, "three or more final-state legs")
            );
        }
        let narrow = ProcessShape {
            whole_state_resonance: true,
            narrow_whole_state_resonance: true,
            ..legs(4)
        };
        assert_eq!(auto_tau(&narrow).0, TauMap::BreitWigner);
        let asked = MapOptions {
            tau: Some(TauMap::InverseSquare),
            ..MapOptions::default()
        };
        assert_eq!(asked.resolve(&legs(4)).tau, TauMap::InverseSquare);
    }

    /// On a real process the rule reads the model's own width: Drell–Yan at the
    /// Standard Model's `Γ_Z` keeps the log map, and the same process with a
    /// 1 keV `Z` takes the Breit–Wigner mixture.
    #[test]
    fn the_rule_reads_the_width_of_a_real_resonance() {
        use crate::cuts::{Cuts, ExternalLeg};
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::runcard::RunCard;
        use crate::ufo::slha::ParamCard;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let m = sm_model(SMRestrict::Default);
        let card = parse_proc_card("generate u u~ > e+ e-", &ParsingOptions::default()).unwrap();
        let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &m)
            .unwrap()
            .into_iter()
            .flat_map(|s| s.diagrams)
            .collect();
        let legs = [
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
        ];
        let rc = RunCard::parse("  50.0 = mmll\n").expect("run card");
        let cuts = Cuts::compile(&rc, &legs).unwrap();
        let shape_at = |ev: &EvaluatedModel| ProcessShape::of(&diagrams, ev, 13000.0, &cuts);
        let wide = shape_at(&EvaluatedModel::from_model(m.clone()));
        assert!(wide.whole_state_resonance && !wide.narrow_whole_state_resonance);
        assert_eq!(MapOptions::default().resolve(&wide).tau, TauMap::Log);
        let pc: ParamCard = "DECAY 23 1e-6\n".parse().unwrap();
        let narrow =
            shape_at(&EvaluatedModel::from_model_card(m.clone(), &pc).expect("the card binds"));
        assert!(narrow.narrow_whole_state_resonance);
        assert_eq!(
            MapOptions::default().resolve(&narrow).tau,
            TauMap::BreitWigner
        );
    }

    /// An upper bound on the jets' `HT` that binds takes the log `τ` map: below
    /// the collider energy, on a final state of two jets or more. `p p > j j` and
    /// `p p > b b~` with no such bound keep inverse-square, as does a bound at
    /// `100000` GeV (CMS's "no maximum" in its open-ended bins), a single-jet
    /// final state under a bound, and the union of a bounded filter with an
    /// unbounded one.
    #[test]
    fn a_binding_upper_multijet_ht_bound_takes_the_log_tau_map() {
        use crate::cuts::{Cuts, ExternalLeg};
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::runcard::RunCard;
        use crate::ufo::sm::{sm_model, SMRestrict};

        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let diagrams = |process: &str| -> Vec<Diagram> {
            let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
                .unwrap();
            generate_from_proc_card(&card, &m)
                .unwrap()
                .into_iter()
                .flat_map(|s| s.diagrams)
                .collect()
        };
        let legs = |incoming: [i32; 2], outgoing: &[i32]| -> Vec<ExternalLeg> {
            incoming
                .iter()
                .map(|&p| ExternalLeg::incoming(p, 0.0))
                .chain(outgoing.iter().map(|&p| ExternalLeg::outgoing(p, 0.0)))
                .collect()
        };
        let cuts = |text: &str, legs: &[ExternalLeg]| {
            Cuts::compile(&RunCard::parse(text).unwrap(), legs).unwrap()
        };
        let tau = |process: &str, cuts: &Cuts| {
            let shape = ProcessShape::of(&diagrams(process), &ev, 13000.0, cuts);
            (
                shape.bounded_multijet_ht,
                MapOptions::default().resolve(&shape).tau,
            )
        };

        let gg = legs([21, 21], &[21, 21]);
        assert_eq!(
            tau("g g > g g", &cuts("  70 = htjmax\n", &gg)),
            (true, TauMap::Log)
        );
        assert_eq!(
            tau("g g > g g", &cuts("  100000 = htjmax\n", &gg)),
            (false, TauMap::InverseSquare)
        );
        assert_eq!(
            tau("g g > g g", &cuts("", &gg)),
            (false, TauMap::InverseSquare)
        );
        let bb = legs([2, -2], &[5, -5]);
        assert_eq!(
            tau("u u~ > b b~", &cuts("", &bb)),
            (false, TauMap::InverseSquare)
        );
        let aj = legs([2, -2], &[22, 21]);
        assert_eq!(
            tau("u u~ > a g", &cuts("  70 = htjmax\n", &aj)),
            (false, TauMap::InverseSquare)
        );

        let bounded = cuts("  70 = htjmax\n", &gg);
        let open = cuts("", &gg);
        let union = ProcessShape::of(
            &diagrams("g g > g g"),
            &ev,
            13000.0,
            &UnionBounds(&[&bounded, &open]),
        );
        assert!(!union.bounded_multijet_ht);
        let both = ProcessShape::of(
            &diagrams("g g > g g"),
            &ev,
            13000.0,
            &UnionBounds(&[&bounded, &bounded]),
        );
        assert!(both.bounded_multijet_ht);
    }

    #[test]
    fn a_named_choice_overrides_the_rule_and_fixed_names_every_choice() {
        let shape = ProcessShape {
            soft_emission_splits: 2,
            max_rungs: 2,
            resonant_pair_splits: 1,
            whole_state_resonance: false,
            narrow_whole_state_resonance: false,
            bounded_multijet_ht: false,
            open_shat: false,
            core_legs: 2,
        };
        let asked = MapOptions {
            split_angle: Some(SplitAngle::Isotropic),
            tau: Some(TauMap::InverseSquare),
            rung_order: None,
            pair_order: Some(PairOrder::Ordered),
        };
        let choices = asked.resolve(&shape);
        assert_eq!(
            choices,
            MapChoices {
                split_angle: SplitAngle::Isotropic,
                tau: TauMap::InverseSquare,
                rung_order: RungOrder::Derived,
                pair_order: PairOrder::Ordered,
            }
        );
        assert_eq!(
            MapOptions::fixed(choices).resolve(&ProcessShape::default()),
            choices
        );
        assert_eq!(
            choices.describe(&asked),
            "split-angle isotropic, tau inverse-square, rung-order derived (auto), pair-order \
             ordered"
        );
    }

    /// Final-state order `e+ e- g`, with the card's lepton and jet thresholds.
    fn llj_legs() -> Vec<crate::cuts::ExternalLeg> {
        use crate::cuts::ExternalLeg;
        vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ]
    }

    fn compiled(card: &str) -> Cuts {
        let card = crate::runcard::RunCard::parse(card).unwrap();
        Cuts::compile(&card, &llj_legs()).unwrap()
    }

    /// Over several filters a single leg's transfer bound is the weakest of
    /// theirs, and over one filter it is that filter's own.
    #[test]
    fn the_union_of_filters_bounds_a_single_leg_by_its_weakest() {
        let default = compiled("");
        let soft = compiled("5 = ptl\n10 = ptj\n");
        let free = compiled("0 = ptl\n");
        let jet = 0b100;
        let lepton = 0b001;
        let bound =
            |filters: &[&Cuts], slots| UnionBounds(filters).single_leg_transfer_bound(slots, 0);

        assert_eq!(bound(&[&default, &soft], jet), Some(100.0));
        assert_eq!(bound(&[&soft, &default], jet), Some(100.0));
        assert_eq!(bound(&[&default, &free], jet), Some(400.0));
        assert_eq!(bound(&[&default, &free], lepton), Some(0.0));
        assert_eq!(bound(&[&default, &soft], lepton), Some(25.0));
        assert_eq!(bound(&[&default, &soft], 0b011), None);
        for slots in [lepton, jet, 0b011, 0] {
            assert_eq!(
                bound(&[&default], slots),
                default.single_leg_transfer_bound(slots, 0)
            );
        }
    }

    /// The bounds a channel is built under, except that no single-leg side proves
    /// anything, which keeps every rung at its scale.
    struct NothingProven<'a>(&'a Cuts);

    impl ChannelBounds for NothingProven<'_> {
        fn spacelike_floor(&self) -> f64 {
            self.0.spacelike_floor()
        }
        fn timelike_floor(&self, slots: u64) -> f64 {
            self.0.timelike_floor(slots)
        }
        fn energy_floor(&self, slots: u64) -> f64 {
            self.0.energy_floor(slots)
        }
        fn single_leg_transfer_bound(&self, _slots: u64, _products: u64) -> Option<f64> {
            None
        }
        fn bwcutoff(&self) -> f64 {
            self.0.bwcutoff()
        }
        fn tau_range(&self, s: f64) -> (f64, f64) {
            self.0.tau_range(s)
        }
        fn upper_multijet_ht_bound(&self) -> Option<f64> {
            self.0.upper_multijet_ht_bound()
        }
    }

    /// A channel built for integration carries the bound the cuts prove for each
    /// rung: in `g g > b b~ g` with the card's `ptj` and no `ptb`, the lines with
    /// a single `b` on one side lose the jet's `pT²` scale, and no other line moves.
    #[test]
    fn a_built_channel_carries_the_transfer_bounds_the_cuts_prove() {
        use crate::cuts::ExternalLeg;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};

        let model = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(model.clone());
        let card = parse_proc_card("generate g g > b b~ g", &ParsingOptions::default()).unwrap();
        let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &model)
            .unwrap()
            .into_iter()
            .flat_map(|s| s.diagrams)
            .collect();
        let legs = [
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(5, 0.0),
            ExternalLeg::outgoing(-5, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ];
        let cuts = Cuts::compile(&crate::runcard::RunCard::default(), &legs).unwrap();
        assert_eq!(cuts.single_leg_transfer_bound(0b001, 0), Some(0.0));
        assert_eq!(cuts.single_leg_transfer_bound(0b100, 0), Some(400.0));

        let choices = MapChoices {
            split_angle: SplitAngle::SoftAll,
            tau: TauMap::InverseSquare,
            rung_order: RungOrder::Derived,
            pair_order: PairOrder::Symmetric,
        };
        let keys = |bounds: &dyn ChannelBounds| -> Vec<String> {
            diagrams
                .iter()
                .map(|d| choices.channel(d, &ev, 500.0, bounds).map_key())
                .collect()
        };
        let proven = keys(&cuts);
        let unproven = keys(&NothingProven(&cuts));
        let moved = proven.iter().zip(&unproven).filter(|(a, b)| a != b).count();
        assert!(moved > 0, "no channel's bound moved");
        assert!(moved < diagrams.len(), "every channel's bound moved");
    }

    /// A channel built at a lane field carries the bounds the `f64` build reads,
    /// each lane equal to them: at points uniform across the lanes, every lane of
    /// its sample is the `f64` channel's sample to [`MAP_REL`]. The choices set
    /// every builder the construction calls, and the card's cuts set nonzero
    /// timelike, energy and transfer floors.
    #[test]
    fn a_channel_built_at_lanes_samples_as_the_f64_build() {
        use crate::cuts::ExternalLeg;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::helas::eval::LaneField;
        use crate::phasespace::channel::PhaseSpaceMap;
        use crate::ufo::sm::{sm_model, SMRestrict};
        use rand::{Rng, SeedableRng};

        type L = LaneField<4>;
        let model = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(model.clone());
        let card = parse_proc_card("generate g g > b b~ g", &ParsingOptions::default()).unwrap();
        let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &model)
            .unwrap()
            .into_iter()
            .flat_map(|s| s.diagrams)
            .collect();
        let legs = [
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(5, 0.0),
            ExternalLeg::outgoing(-5, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ];
        let cuts = Cuts::compile(&crate::runcard::RunCard::default(), &legs).unwrap();
        let choices = MapChoices {
            split_angle: SplitAngle::SoftAll,
            tau: TauMap::InverseSquare,
            rung_order: RungOrder::Reversed,
            pair_order: PairOrder::Symmetric,
        };
        let mut rng = rand::rngs::StdRng::seed_from_u64(0x1A_0E5);
        for d in &diagrams {
            let scalar = choices.channel(d, &ev, 500.0, &cuts);
            let lanes = choices.channel(d, &ev, L::from_array([500.0; 4]), &cuts);
            for _ in 0..8 {
                let u: Vec<f64> = (0..scalar.ndim()).map(|_| rng.random()).collect();
                let want = scalar.sample(&u);
                let lane_u: Vec<L> = u.iter().map(|&x| L::from_array([x; 4])).collect();
                let got = lanes.sample(&lane_u);
                for k in 0..4 {
                    assert_rel(
                        got.weight.to_array()[k],
                        want.weight,
                        MAP_REL,
                        format_args!("weight, lane {k}"),
                    );
                    for (g, w) in got.momenta.iter().zip(&want.momenta) {
                        for (gc, wc) in [
                            (g.e(), w.e()),
                            (g.px(), w.px()),
                            (g.py(), w.py()),
                            (g.pz(), w.pz()),
                        ] {
                            // A component can vanish while the leg does not.
                            assert_rel_scaled(
                                gc.to_array()[k],
                                wc,
                                MAP_REL,
                                w.e(),
                                format_args!("momentum, lane {k}"),
                            );
                        }
                    }
                }
            }
        }
    }
}
