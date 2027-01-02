//! The per-event reweighting plan and its evaluation.
//!
//! [`ReweightPlan`] owns one compiled amplitude per subprocess and decides, per
//! subprocess, which hypotheses take the polynomial path and which the exact path
//! (see the [module docs](super)). [`Reweighter`] is the plan bound to numeric
//! constant pools: mutable, single-threaded state whose
//! [`ratios`](Reweighter::ratios) is the per-event inner loop.
//!
//! # The polynomial path, concretely
//!
//! A subprocess's amplitude is `A(P) = Σ_μ μ(P)·a_μ` over the monomials `μ` its
//! [`Support`] proves — per helicity combination and colour flow, with `a_μ` the
//! amplitude of that coupling class. Its value at `K = |Support|` well-chosen
//! parameter nodes `P_j` determines every `a_μ`: `A(P_j) = Σ_μ V_jμ a_μ` with
//! `V_jμ = μ(P_j)`. Then for any hypothesis `P_L`,
//! `A(P_L) = Σ_j u_Lj A(P_j)` with `u_L = V⁻ᵀ μ(P_L)`, a real vector fixed before
//! the first event, and
//!
//! ```text
//! |M(P_L)|² = u_Lᵀ R u_L,   R_jk = Re Σ_hel Σ_fg CF_fg conj(J_f(P_j)) J_g(P_k)
//! ```
//!
//! so an event costs `K − 1` amplitude evaluations beyond the card's own (the card
//! point is always node 0) and one `K × K` matrix, and each hypothesis a quadratic
//! form in it. `R` in the node basis is the monomial Gram matrix `Σ conj(a_μ)·a_ν`
//! in another basis; the class amplitudes themselves never need forming.
//!
//! The nodes are picked for conditioning, not placed by hand: a Chebyshev grid over
//! the box the hypotheses span, from which a column-pivoted QR takes the `K − 1`
//! points that, after the card's own, best span the monomial basis.
//!
//! # Why the plan compiles its own amplitudes
//!
//! A generation's amplitudes drop the helicity combinations and diagram
//! contributions that vanish at the card's parameters. A hypothesis that switches
//! on a coupling the card leaves at zero revives exactly those, so the plan compiles
//! each subprocess again and prunes it at a *generic* parameter point instead —
//! every parameter any hypothesis moves set to an unremarkable value at once. A
//! contribution that vanishes there is a function of the parameters that vanishes
//! at a generic point, which is one that vanishes identically; everything any
//! hypothesis can reach survives.

use std::collections::{BTreeMap, BTreeSet};

use nalgebra::{DMatrix, DVector};
use num_complex::Complex64;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::cuts::Cuts;
use crate::diagrams::DiagramSet;
use crate::helas::eval::{AmplitudeEvaluator, ScaleAwareAmplitude, ScratchSpace};
use crate::helas::repr::lorentz::LorentzVector;
use crate::pairing::{kept_share, pairing_sets, PairingSets};
use crate::ufo::{EvaluatedModel, UFOModel};

use super::poly::{PolyAnalysis, Support};
use super::{Launch, ReweightError, SUMMED_REMEDY};
use crate::lhef::record::SPIN_UNKNOWN;

/// Largest condition number of the node system accepted. Past it the node values'
/// rounding would be amplified into the weights beyond what the ratios can carry.
const MAX_CONDITION: f64 = 1e10;
/// Candidate nodes drawn per basis monomial when the Chebyshev grid is larger.
const CANDIDATES_PER_TERM: usize = 16;
const CANDIDATE_SEED: u64 = 0x2E_16_4D;

/// Which ratio a hypothesis's weight carries.
///
/// Both are unbiased for the reweighted cross section where every helicity
/// combination a hypothesis reaches is one the card's amplitude reaches too
/// ([`ReweightPlan::new`] refuses the per-event ratio otherwise). They differ
/// event by event: the per-event ratio keeps the written helicities distributed
/// as the hypothesis would draw them, at the price of a larger weight spread
/// wherever a hypothesis moves one combination much more than another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HelicityRatio {
    /// `|M_hyp|² / |M_card|²` summed over helicities: MadGraph's
    /// `change helicity False`.
    #[default]
    Summed,
    /// `|M_hyp(λ)|² / |M_card(λ)|²` in the helicity combination `λ` the event
    /// records: MadGraph's `change helicity True`, its default.
    Event,
}

/// How the plan may evaluate hypotheses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReweightOptions {
    /// Every hypothesis takes the exact path.
    pub exact: bool,
    /// Serve every hypothesis by one polynomial per subprocess jointly in these
    /// parameters: each hypothesis may move only them, and each must enter every
    /// subprocess polynomially. `None` groups hypotheses by the single parameter
    /// they move, where that is cheaper than evaluating them.
    pub couplings: Option<Vec<String>>,
    /// The ratio each weight carries.
    pub helicity: HelicityRatio,
}

/// The card point's `|M|²` at one event, which [`Reweighter::ratios`] takes the
/// ratios against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPoint {
    /// Summed over helicities.
    pub m2: f64,
    /// In the event's helicity combination, under [`HelicityRatio::Event`].
    pub helicity_m2: Option<f64>,
    /// The event's pairing share `F` at the card's parameters, which every
    /// ratio's share is taken against, where the pairings' filters disagree on
    /// the event; `None` where `F` is one, or the subprocess has one pairing.
    pub pairing_share: Option<f64>,
}

/// Why one event cannot be weighted under [`HelicityRatio::Event`].
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum HelicityRefusal {
    #[error(
        "the event records no helicity for some leg (SPINUP 9), and the per-event-helicity \
         ratio is taken in the recorded one; {}",
        SUMMED_REMEDY
    )]
    Unrecorded,
    #[error(
        "the event's helicities {helicity:?} are not a combination the subprocess's \
         amplitude carries; {}",
        SUMMED_REMEDY
    )]
    Unknown { helicity: Vec<i32> },
    #[error(
        "|M|^2 at the card's parameters is {value:e} in the event's helicities {helicity:?}, \
         where no per-event-helicity ratio is defined (MadGraph stops on such an event); {}",
        SUMMED_REMEDY
    )]
    ZeroAtCard { helicity: Vec<i32>, value: f64 },
}

/// Where one node's amplitude comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeSource {
    /// The card's own point, whose amplitude every event evaluates anyway.
    Base,
    /// A bound amplitude of its own.
    Slot(usize),
}

/// Hypotheses of one subprocess served by one polynomial.
#[derive(Clone, Debug)]
struct PolynomialGroup {
    params: Vec<String>,
    nodes: Vec<NodeSource>,
    /// Per hypothesis: its launch index and its node weights `u_L`.
    launches: Vec<(usize, Box<[f64]>)>,
}

/// A subprocess's pairings under a pairing-weighted `cut_decays = F`
/// exemption, where it has more than one ([`crate::pairing`]).
struct PairingPlan {
    /// Per pairing, its bit of [`Cuts::pass_pairings`].
    bits: Vec<u64>,
    /// Per pairing, the amplitude over its diagrams, pruned as the subprocess's.
    evaluators: Vec<AmplitudeEvaluator>,
}

/// One subprocess's evaluation plan.
struct SubPlan {
    evaluator: AmplitudeEvaluator,
    /// Its pairings where an event's weight carries a pairing share.
    pairings: Option<PairingPlan>,
    /// The subprocess's external PDG codes, in its own leg order.
    pdgs: Vec<i32>,
    /// Parameter points to bind the amplitude at; slot 0 is the card's own.
    slots: Vec<EvaluatedModel>,
    groups: Vec<PolynomialGroup>,
    /// Hypotheses on the exact path: launch index and slot.
    exact: Vec<(usize, usize)>,
}

/// One polynomial group of a subprocess, for a run's log.
#[derive(Clone, Debug, PartialEq)]
pub struct PolynomialSummary {
    pub params: Vec<String>,
    /// Monomials of the amplitude: the number of nodes.
    pub terms: usize,
    /// Amplitude evaluations per event beyond the card's own.
    pub(crate) evaluations: usize,
    pub hypotheses: usize,
}

/// How one subprocess's hypotheses are evaluated, for a run's log.
#[derive(Clone, Debug, PartialEq)]
pub struct SubprocessSummary {
    pub polynomial: Vec<PolynomialSummary>,
    /// Hypotheses on the exact path.
    pub exact: usize,
    /// Their distinct parameter points other than the card's, one evaluation each.
    pub(crate) exact_evaluations: usize,
    /// Hypotheses that do not move this subprocess's `|M|²` at all.
    pub unchanged: usize,
}

impl SubprocessSummary {
    /// Amplitude evaluations per event, the card's own included.
    pub fn evaluations(&self) -> usize {
        1 + self.exact_evaluations + self.polynomial.iter().map(|g| g.evaluations).sum::<usize>()
    }
}

/// The compiled, planned reweighting of a run's subprocesses.
pub struct ReweightPlan {
    launches: Vec<Launch>,
    subs: Vec<SubPlan>,
    helicity: HelicityRatio,
}

impl ReweightPlan {
    /// Plan the reweighting of each subprocess in `sets` (in the caller's
    /// subprocess indexing) to each of `launches`, relative to `base`, the
    /// parameters the events were generated under.
    ///
    /// `forbidden_onshell` is the process's `$` veto, the PDG codes
    /// [`forbidden_onshell_lists`](crate::diagrams::forbidden_onshell_lists) reads
    /// off its card. The sets do not record it, and a vetoed process is
    /// refused: its weight depends on where each event sits relative to the
    /// veto windows.
    ///
    /// Under [`HelicityRatio::Event`] a subprocess is refused where the
    /// per-event ratio is not MadGraph's or not unbiased: a polarized leg, a
    /// signed `|M|²`, a hypothesis that reaches a helicity combination the
    /// card's amplitude vanishes in (no event is ever drawn there, so the
    /// reweighted cross section would miss it), and a process whose helicity
    /// combinations cannot be probed for that (fewer than two incoming or
    /// three external legs).
    pub fn new(
        sets: &[&DiagramSet],
        forbidden_onshell: &[i64],
        model: &UFOModel,
        base: &EvaluatedModel,
        launches: Vec<Launch>,
        options: ReweightOptions,
    ) -> Result<Self, ReweightError> {
        let unfiltered: Vec<(&DiagramSet, Option<&Cuts>)> =
            sets.iter().map(|&set| (set, None)).collect();
        Self::with_cut_filters(
            &unfiltered,
            forbidden_onshell,
            model,
            base,
            launches,
            options,
        )
    }

    /// [`new`](Self::new) for subprocesses each cut by its filter, where a
    /// pairing-weighted filter ([`crate::pairing`]) makes an event's weight
    /// `|M|² · F`, with `F = Σ_p Θ_p |M_p|² / Σ_q |M_q|²` the share of the
    /// pairings whose filters accept the event. Each ratio then carries
    /// `F_new / F_old` beside the `|M|²` ratio, so it is the ratio of the whole
    /// weight; a subprocess with one pairing has `F = 1` on every event it
    /// writes and needs nothing more.
    ///
    /// A subprocess with several pairings binds its pairing amplitudes wherever
    /// it binds its own: an exact hypothesis's share comes from them at its
    /// point, a polynomial group's from each pairing's node Gram over the
    /// group's nodes, at about one more evaluation per node and pairing on the
    /// events whose pairings' filters disagree. It is refused where a
    /// hypothesis gives some pairing an amplitude the card's parameters leave
    /// at zero: the card's events carry none of that pairing's share, so no
    /// ratio can supply it.
    pub fn with_cut_filters(
        sets: &[(&DiagramSet, Option<&Cuts>)],
        forbidden_onshell: &[i64],
        model: &UFOModel,
        base: &EvaluatedModel,
        launches: Vec<Launch>,
        options: ReweightOptions,
    ) -> Result<Self, ReweightError> {
        if !forbidden_onshell.is_empty() {
            return Err(ReweightError::ForbiddenSChannel {
                ids: forbidden_onshell.to_vec(),
            });
        }
        if let Some(couplings) = &options.couplings {
            for launch in &launches {
                if let Some((param, _)) = launch.values.iter().find(|(p, _)| !couplings.contains(p))
                {
                    return Err(ReweightError::OutsideCouplings {
                        launch: launch.id.clone(),
                        param: param.clone(),
                    });
                }
            }
        }
        if let Some((param, _)) = launches
            .iter()
            .flat_map(|l| &l.values)
            .find(|(p, _)| !base.param_values.contains_key(p))
        {
            return Err(ReweightError::UnknownParameter {
                line: 0,
                what: format!("named `{param}`"),
            });
        }
        check_finite(base, &launches)?;
        let generic = generic_point(base, &launches);
        let mut subs = Vec::with_capacity(sets.len());
        for &(set, filter) in sets {
            let pairings = match filter.and_then(|cuts| pairing_sets(set, cuts, base)) {
                None => None,
                Some(Err(reason)) => {
                    return Err(ReweightError::PairingFilter {
                        process: process_label(set),
                        reason,
                    })
                }
                Some(Ok(PairingSets { sets, .. })) if sets.is_empty() => None,
                Some(Ok(PairingSets { bits, sets })) => Some(pairing_plan(
                    bits, &sets, set, model, base, &generic, &launches,
                )?),
            };
            let mut evaluator = AmplitudeEvaluator::compile(set, model)
                .map_err(|e| ReweightError::Compile(e.to_string()))?;
            check_external_masses(&evaluator, model, &launches)?;
            evaluator.prune_zero_helicities(&generic);
            if options.helicity == HelicityRatio::Event {
                check_event_helicity(&evaluator, set, base, &launches)?;
            }
            let pdgs = evaluator
                .external_particles()
                .iter()
                .map(|&pid| model.particle(pid).pdg_code as i32)
                .collect();
            let mut sub = plan_subprocess(evaluator, set, model, base, &launches, &options)?;
            sub.pdgs = pdgs;
            sub.pairings = pairings;
            subs.push(sub);
        }
        Ok(ReweightPlan {
            launches,
            subs,
            helicity: options.helicity,
        })
    }

    pub fn launches(&self) -> &[Launch] {
        &self.launches
    }

    /// The ratio each weight carries.
    pub fn helicity(&self) -> HelicityRatio {
        self.helicity
    }

    /// How each subprocess's hypotheses are evaluated.
    pub fn summary(&self) -> Vec<SubprocessSummary> {
        self.subs
            .iter()
            .map(|sub| {
                let served =
                    sub.exact.len() + sub.groups.iter().map(|g| g.launches.len()).sum::<usize>();
                SubprocessSummary {
                    polynomial: sub
                        .groups
                        .iter()
                        .map(|g| PolynomialSummary {
                            params: g.params.clone(),
                            terms: g.nodes.len(),
                            evaluations: g
                                .nodes
                                .iter()
                                .filter(|n| matches!(n, NodeSource::Slot(_)))
                                .count(),
                            hypotheses: g.launches.len(),
                        })
                        .collect(),
                    exact: sub.exact.len(),
                    exact_evaluations: sub
                        .exact
                        .iter()
                        .map(|&(_, slot)| slot)
                        .filter(|&slot| slot != 0)
                        .collect::<BTreeSet<_>>()
                        .len(),
                    unchanged: self.launches.len() - served,
                }
            })
            .collect()
    }

    /// Bind every subprocess's amplitude at every parameter point the plan needs.
    pub fn bind(&self) -> Reweighter<'_> {
        let subs = self
            .subs
            .iter()
            .map(|sub| {
                let amps: Vec<ScaleAwareAmplitude<'_, f64>> = sub
                    .slots
                    .iter()
                    .map(|model| ScaleAwareAmplitude::new(&sub.evaluator, model))
                    .collect();
                let scratch = amps[0].scratch_space();
                let pairing_amps: Vec<Vec<ScaleAwareAmplitude<'_, f64>>> = match &sub.pairings {
                    Some(p) => sub
                        .slots
                        .iter()
                        .map(|model| {
                            p.evaluators
                                .iter()
                                .map(|e| ScaleAwareAmplitude::new(e, model))
                                .collect()
                        })
                        .collect(),
                    None => Vec::new(),
                };
                let pairing_scratch = pairing_amps.first().map_or(Vec::new(), |amps| {
                    amps.iter().map(|a| a.scratch_space()).collect()
                });
                BoundSub {
                    amps,
                    scratch,
                    pairing_amps,
                    pairing_scratch,
                    pairing_m2: Vec::new(),
                    share_at: Vec::new(),
                    pairing_jamps: Vec::new(),
                    pairing_contracted: Vec::new(),
                    pairing_grams: Vec::new(),
                    base_jamps: Vec::new(),
                    hel_m2: Vec::new(),
                    m2_at: Vec::new(),
                    jamps: Vec::new(),
                    contracted: Vec::new(),
                    gram: Vec::new(),
                }
            })
            .collect();
        Reweighter { plan: self, subs }
    }
}

/// One subprocess's amplitudes, bound, with per-event buffers.
struct BoundSub<'p> {
    amps: Vec<ScaleAwareAmplitude<'p, f64>>,
    scratch: ScratchSpace<f64>,
    /// Per slot, the pairing amplitudes bound there; empty for a subprocess
    /// without a [`PairingPlan`].
    pairing_amps: Vec<Vec<ScaleAwareAmplitude<'p, f64>>>,
    /// Per pairing, its amplitude's scratch.
    pairing_scratch: Vec<ScratchSpace<f64>>,
    /// Per pairing, `|M_p|²` at one slot.
    pairing_m2: Vec<f64>,
    /// Per slot, the event's pairing share there once evaluated.
    share_at: Vec<Option<f64>>,
    /// Per pairing, its node JAMPs and their colour contraction, for one
    /// polynomial group at a time.
    pairing_jamps: Vec<Vec<Complex64>>,
    pairing_contracted: Vec<Vec<Complex64>>,
    /// Per pairing, its node Gram over one polynomial group's nodes.
    pairing_grams: Vec<Vec<f64>>,
    /// The card point's JAMPs of every helicity combination, read once per event and
    /// shared by every polynomial group.
    base_jamps: Vec<Complex64>,
    /// Per node, the JAMPs of every helicity combination.
    jamps: Vec<Vec<Complex64>>,
    /// Per node, the JAMPs contracted with the colour matrix.
    contracted: Vec<Vec<Complex64>>,
    /// The node Gram matrix `R`, row-major.
    gram: Vec<f64>,
    /// Per helicity combination, `|M|²` at one slot.
    hel_m2: Vec<f64>,
    /// Per slot, its `|M|²` at this event once evaluated: helicity-summed, or in
    /// the event's helicity combination under [`HelicityRatio::Event`].
    m2_at: Vec<Option<f64>>,
}

/// A [`ReweightPlan`] bound to numeric pools: the per-event evaluator.
pub struct Reweighter<'p> {
    plan: &'p ReweightPlan,
    subs: Vec<BoundSub<'p>>,
}

impl Reweighter<'_> {
    /// The hypotheses, in the order [`ratios`](Self::ratios) reports them.
    pub fn launches(&self) -> &[Launch] {
        &self.plan.launches
    }

    /// The external PDG codes of subprocess `sub`, in the leg order
    /// [`ratios`](Self::ratios) takes its momenta in.
    pub fn pdgs(&self, sub: usize) -> &[i32] {
        &self.plan.subs[sub].pdgs
    }

    /// Whether subprocess `sub` holds MadGraph's single pairing of identical
    /// particles across its decays (`identical_decay_pairing = single`): its
    /// amplitude is built on the one assignment of those particles an event
    /// records, so a ratio read in that assignment is the whole ratio.
    pub fn single_pairing(&self, sub: usize) -> bool {
        self.plan.subs[sub].evaluator.madgraph_symmetry().is_some()
    }

    /// The ratio each weight carries.
    pub fn helicity(&self) -> HelicityRatio {
        self.plan.helicity
    }

    /// `|M|²_new / |M|²_old` of subprocess `sub` at `momenta` for every hypothesis,
    /// written to `out` in launch order; returns the card point's `|M|²`, which
    /// the ratios are taken against.
    ///
    /// `momenta` are the subprocess's own external momenta in its leg order, in the
    /// partonic centre of mass with the beams along ±z (the frame the generation
    /// evaluates in). `alpha_s` is the strong coupling the event's matrix element
    /// ran at, or `None` where nothing in it runs. An event whose card-point `|M|²`
    /// is zero — which an accepted event never is — gets zero summed ratios.
    ///
    /// `helicity` is the event's helicity combination, one entry per leg in the
    /// same leg order, as its `SPINUP` writes them: read only under
    /// [`HelicityRatio::Event`], where each ratio is taken in that combination
    /// alone, and refused where it is missing, not one the amplitude carries, or
    /// one the card's `|M|²` vanishes in.
    ///
    /// `passed` is the event's [`Cuts::pass_pairings`] mask where the subprocess
    /// was planned under a pairing-weighted filter
    /// ([`ReweightPlan::with_cut_filters`]): each ratio then also carries the
    /// helicity-summed `F_new / F_old` of the pairings it holds. It is read only
    /// for a subprocess with several pairings.
    ///
    /// # Panics
    ///
    /// If `passed` is `None` for a subprocess with several pairings.
    pub fn ratios(
        &mut self,
        sub: usize,
        momenta: &[LorentzVector<f64>],
        alpha_s: Option<f64>,
        helicity: Option<&[i32]>,
        passed: Option<u64>,
        out: &mut Vec<f64>,
    ) -> Result<CardPoint, HelicityRefusal> {
        let plan = &self.plan.subs[sub];
        let bound = &mut self.subs[sub];
        out.clear();
        out.resize(self.plan.launches.len(), 1.0);

        if let Some(alpha_s) = alpha_s.filter(|&a| a > 0.0) {
            for amp in bound
                .amps
                .iter_mut()
                .chain(bound.pairing_amps.iter_mut().flatten())
            {
                amp.set_alpha_s(alpha_s);
            }
        }
        let mut card = if self.plan.helicity == HelicityRatio::Event {
            let combo = combination(plan.evaluator.helicities(), helicity)?;
            bound.ratios_in(plan, combo, momenta, out)?
        } else {
            bound.summed_ratios(plan, momenta, out)
        };
        if let Some(pairings) = &plan.pairings {
            let mask = passed.expect("an event of a pairing-weighted subprocess carries its mask");
            card.pairing_share = bound.pairing_shares(pairings, plan, mask, momenta, out);
        }
        Ok(card)
    }
}

impl BoundSub<'_> {
    /// [`Reweighter::ratios`] under [`HelicityRatio::Summed`].
    fn summed_ratios(
        &mut self,
        plan: &SubPlan,
        momenta: &[LorentzVector<f64>],
        out: &mut [f64],
    ) -> CardPoint {
        let bound = self;
        let m0 = bound.amps[0].eval_m2(momenta, &mut bound.scratch);
        let ratio = |m: f64, m0: f64| if m0 > 0.0 { m / m0 } else { 0.0 };
        if !plan.groups.is_empty() {
            // Read while the scratch still holds the card point's evaluation.
            bound.read_card_point(momenta);
        }

        for group in &plan.groups {
            bound.node_gram(&group.nodes, momenta, None);
            let k = group.nodes.len();
            let r = &bound.gram;
            // The card point is node 0, so its |M|² is `R₀₀`: the denominator
            // comes out of the same contraction as every numerator.
            let r00 = r[0];
            for (launch, u) in &group.launches {
                out[*launch] = ratio(quadratic_form(r, k, u), r00);
            }
        }
        bound.exact_ratios(
            &plan.exact,
            m0,
            out,
            |b, slot| b.amps[slot].eval_m2(momenta, &mut b.scratch),
            |m| ratio(m, m0),
        );
        CardPoint {
            m2: m0,
            helicity_m2: None,
            pairing_share: None,
        }
    }

    /// Multiply each launch's ratio in `out` by `F_new / F_old`, the event's
    /// pairing share ([`kept_share`] of the pairings `mask` holds) at its
    /// parameters over the card's: an exact launch's from the pairing
    /// amplitudes at its slot, a polynomial group's from each pairing's node
    /// Gram over the group's nodes (a pairing's diagrams are a subset of the
    /// subprocess's, so its amplitude is a polynomial in the same monomials and
    /// `|M_p(P_L)|² = u_Lᵀ R_p u_L`). Nothing moves where `mask` holds every
    /// pairing, whose share is one at every point; every ratio is zero where
    /// the card's share is, which no written event's is. Returns the card's
    /// share where it was evaluated.
    fn pairing_shares(
        &mut self,
        pairings: &PairingPlan,
        plan: &SubPlan,
        mask: u64,
        momenta: &[LorentzVector<f64>],
        out: &mut [f64],
    ) -> Option<f64> {
        let exact = &plan.exact;
        if pairings.bits.iter().all(|&b| mask & b != 0) {
            return None;
        }
        let share0 = self.pairing_share(0, &pairings.bits, mask, momenta);
        if !(share0 > 0.0) {
            out.fill(0.0);
            return Some(share0);
        }
        self.share_at.clear();
        self.share_at.resize(self.pairing_amps.len(), None);
        self.share_at[0] = Some(share0);
        for &(launch, slot) in exact {
            let share = match self.share_at[slot] {
                Some(share) => share,
                None => {
                    let share = self.pairing_share(slot, &pairings.bits, mask, momenta);
                    self.share_at[slot] = Some(share);
                    share
                }
            };
            out[launch] *= share / share0;
        }
        for group in &plan.groups {
            self.pairing_node_grams(&group.nodes, momenta);
            let k = group.nodes.len();
            for (launch, u) in &group.launches {
                let mut kept = 0.0;
                let mut total = 0.0;
                for (gram, &bit) in self.pairing_grams.iter().zip(&pairings.bits) {
                    let m = quadratic_form(gram, k, u);
                    total += m;
                    if mask & bit != 0 {
                        kept += m;
                    }
                }
                let share = if total > 0.0 { kept / total } else { 0.0 };
                out[*launch] *= share / share0;
            }
        }
        Some(share0)
    }

    /// Fill `pairing_grams` with each pairing's node Gram over `nodes` at
    /// `momenta`, helicity-summed.
    fn pairing_node_grams(&mut self, nodes: &[NodeSource], momenta: &[LorentzVector<f64>]) {
        let BoundSub {
            pairing_amps,
            pairing_scratch,
            pairing_jamps,
            pairing_contracted,
            pairing_grams,
            ..
        } = self;
        let n_pairings = pairing_scratch.len();
        pairing_grams.resize_with(n_pairings, Vec::new);
        pairing_jamps.resize_with(nodes.len(), Vec::new);
        for (p, (scratch, gram)) in pairing_scratch
            .iter_mut()
            .zip(pairing_grams.iter_mut())
            .enumerate()
        {
            for (node, jamps) in nodes.iter().zip(pairing_jamps.iter_mut()) {
                let slot = match *node {
                    NodeSource::Base => 0,
                    NodeSource::Slot(slot) => slot,
                };
                pairing_amps[slot][p]
                    .amplitude()
                    .eval_hel_jamps(momenta, scratch, jamps);
            }
            let amp = pairing_amps[0][p].amplitude();
            contract_gram(
                pairing_jamps,
                amp.cf_weights(),
                amp.evaluator().n_jamps(),
                None,
                pairing_contracted,
                gram,
            );
        }
    }

    /// The pairing share of `mask` at `slot`'s parameters.
    fn pairing_share(
        &mut self,
        slot: usize,
        bits: &[u64],
        mask: u64,
        momenta: &[LorentzVector<f64>],
    ) -> f64 {
        let BoundSub {
            pairing_amps,
            pairing_scratch,
            pairing_m2,
            ..
        } = self;
        pairing_m2.clear();
        for (amp, scratch) in pairing_amps[slot].iter().zip(pairing_scratch.iter_mut()) {
            pairing_m2.push(amp.eval_m2(momenta, scratch));
        }
        kept_share(pairing_m2, bits, mask)
    }
}

/// `uᵀ R u` for the row-major `k × k` node Gram matrix `r`: a hypothesis's
/// `|M|²` from its node coefficients `u`.
fn quadratic_form(r: &[f64], k: usize, u: &[f64]) -> f64 {
    let mut m = 0.0;
    for (j, &uj) in u.iter().enumerate() {
        let row = &r[j * k..(j + 1) * k];
        let ru: f64 = row.iter().zip(u.iter()).map(|(a, b)| a * b).sum();
        m += uj * ru;
    }
    m
}

/// The index of `helicity` among an amplitude's combinations.
fn combination(combos: &[Vec<i32>], helicity: Option<&[i32]>) -> Result<usize, HelicityRefusal> {
    let helicity = helicity.ok_or(HelicityRefusal::Unrecorded)?;
    if helicity.iter().any(|&h| f64::from(h) == SPIN_UNKNOWN) {
        return Err(HelicityRefusal::Unrecorded);
    }
    combos
        .iter()
        .position(|c| c.as_slice() == helicity)
        .ok_or_else(|| HelicityRefusal::Unknown {
            helicity: helicity.to_vec(),
        })
}

impl BoundSub<'_> {
    /// [`Reweighter::ratios`] under [`HelicityRatio::Event`], in helicity
    /// combination `combo`: every path's `|M|²` taken in that combination alone.
    fn ratios_in(
        &mut self,
        plan: &SubPlan,
        combo: usize,
        momenta: &[LorentzVector<f64>],
        out: &mut [f64],
    ) -> Result<CardPoint, HelicityRefusal> {
        let n_combos = plan.evaluator.helicities().len();
        let refuse = |value: f64| HelicityRefusal::ZeroAtCard {
            helicity: plan.evaluator.helicities()[combo].clone(),
            value,
        };
        self.hel_m2.resize(n_combos, 0.0);
        self.amps[0]
            .amplitude()
            .eval_hel_m2(momenta, &mut self.scratch, &mut self.hel_m2);
        let m0: f64 = self.hel_m2.iter().sum();
        let m0_combo = self.hel_m2[combo];
        if !(m0_combo > 0.0) {
            return Err(refuse(m0_combo));
        }
        if !plan.groups.is_empty() {
            self.read_card_point(momenta);
        }
        for group in &plan.groups {
            self.node_gram(&group.nodes, momenta, Some(combo));
            let k = group.nodes.len();
            let r = &self.gram;
            // The denominator comes out of the same contraction as every
            // numerator, as on the summed path, here in the one combination.
            let r00 = r[0];
            if !(r00 > 0.0) {
                return Err(refuse(r00));
            }
            for (launch, u) in &group.launches {
                out[*launch] = quadratic_form(r, k, u) / r00;
            }
        }
        self.exact_ratios(
            &plan.exact,
            m0_combo,
            out,
            |b, slot| {
                b.amps[slot]
                    .amplitude()
                    .eval_hel_m2(momenta, &mut b.scratch, &mut b.hel_m2);
                b.hel_m2[combo]
            },
            |m| m / m0_combo,
        );
        Ok(CardPoint {
            m2: m0,
            helicity_m2: Some(m0_combo),
            pairing_share: None,
        })
    }

    /// Write each exact launch's ratio, `ratio(m)` of its slot's `|M|²` `m`, to
    /// `out`. Launches sharing a parameter point share its slot, evaluated once
    /// by `eval`; slot 0, the card's own, is `m0`.
    fn exact_ratios(
        &mut self,
        exact: &[(usize, usize)],
        m0: f64,
        out: &mut [f64],
        eval: impl Fn(&mut Self, usize) -> f64,
        ratio: impl Fn(f64) -> f64,
    ) {
        self.m2_at.clear();
        self.m2_at.resize(self.amps.len(), None);
        self.m2_at[0] = Some(m0);
        for &(launch, slot) in exact {
            let m = match self.m2_at[slot] {
                Some(m) => m,
                None => {
                    let m = eval(self, slot);
                    self.m2_at[slot] = Some(m);
                    m
                }
            };
            out[launch] = ratio(m);
        }
    }

    /// Read the card point's JAMPs at `momenta` into `base_jamps`, for every
    /// [`node_gram`](Self::node_gram) at this event.
    fn read_card_point(&mut self, momenta: &[LorentzVector<f64>]) {
        self.amps[0]
            .amplitude()
            .eval_hel_jamps(momenta, &mut self.scratch, &mut self.base_jamps);
    }

    /// Fill `gram` with `R_jk = Re Σ_hel Σ_fg CF_fg conj(J_f(P_j)) J_g(P_k)` over
    /// `nodes` at `momenta`; the card point's JAMPs are `base_jamps`, already read.
    /// With `combo`, the helicity sum is that one combination.
    fn node_gram(
        &mut self,
        nodes: &[NodeSource],
        momenta: &[LorentzVector<f64>],
        combo: Option<usize>,
    ) {
        let k = nodes.len();
        self.jamps.resize_with(k, Vec::new);
        self.contracted.resize_with(k, Vec::new);
        for (j, node) in nodes.iter().enumerate() {
            match *node {
                NodeSource::Base => self.jamps[j].clone_from(&self.base_jamps),
                NodeSource::Slot(slot) => self.amps[slot].amplitude().eval_hel_jamps(
                    momenta,
                    &mut self.scratch,
                    &mut self.jamps[j],
                ),
            }
        }
        let cf = self.amps[0].amplitude().cf_weights();
        let n = self.amps[0].amplitude().evaluator().n_jamps();
        contract_gram(
            &self.jamps[..k],
            cf,
            n,
            combo,
            &mut self.contracted,
            &mut self.gram,
        );
    }
}

/// `gram ← R_jk = Re Σ_hel Σ_fg CF_fg conj(J_f(P_j)) J_g(P_k)` over the node
/// JAMPs `jamps` (every helicity combination, `n` flows each, contracted with
/// the `n × n` colour matrix `cf`); with `combo`, the helicity sum is that one
/// combination. `contracted` is scratch.
fn contract_gram(
    jamps: &[Vec<Complex64>],
    cf: &[f64],
    n: usize,
    combo: Option<usize>,
    contracted: &mut Vec<Vec<Complex64>>,
    gram: &mut Vec<f64>,
) {
    let k = jamps.len();
    contracted.resize_with(k, Vec::new);
    let span = match combo {
        Some(c) => c * n..(c + 1) * n,
        None => 0..jamps.first().map_or(0, Vec::len),
    };
    // `T_j = CF · J_j` per helicity combination, the contraction `eval_m2`
    // forms as its `ZTEMP`.
    for (jamps, t) in jamps.iter().zip(contracted.iter_mut()) {
        t.clear();
        for combo in jamps[span.clone()].chunks_exact(n) {
            for i in 0..n {
                let mut z = Complex64::new(0.0, 0.0);
                for (jj, a) in combo.iter().enumerate() {
                    z += a * cf[jj * n + i];
                }
                t.push(z);
            }
        }
    }
    gram.clear();
    gram.resize(k * k, 0.0);
    for a in 0..k {
        for b in a..k {
            let value: f64 = contracted[a]
                .iter()
                .zip(&jamps[b][span.clone()])
                .map(|(t, j)| (t * j.conj()).re)
                .sum();
            gram[a * k + b] = value;
            gram[b * k + a] = value;
        }
    }
}

/// Set `name` to `value` in `model`.
///
/// Every launch name is checked against the model's parameters at the top of
/// [`ReweightPlan::new`], before any plan code calls this.
fn move_parameter(model: &mut EvaluatedModel, name: &str, value: f64) {
    model
        .recompute(name, value.into())
        .expect("launch parameters are checked by ReweightPlan::new");
}

/// `base` with each `(name, value)` applied.
fn moved_to<'a>(
    base: &EvaluatedModel,
    values: impl IntoIterator<Item = (&'a str, f64)>,
) -> EvaluatedModel {
    let mut point = base.clone();
    for (name, value) in values {
        move_parameter(&mut point, name, value);
    }
    point
}

/// `base` with every parameter any hypothesis moves set to an unremarkable value.
fn generic_point(base: &EvaluatedModel, launches: &[Launch]) -> EvaluatedModel {
    let mut generic = base.clone();
    let mut seen: Vec<&str> = Vec::new();
    for (name, value) in launches.iter().flat_map(|l| l.values.iter()) {
        if seen.contains(&name.as_str()) {
            continue;
        }
        seen.push(name);
        let v0 = base.param_values[name].re;
        // Away from the card's value, from zero and from every hypothesis's
        // round numbers, without leaving their scale. Zero is where a coupling's
        // contributions vanish, so a shift that lands near it is taken the other
        // way, which puts it at least `offset · scale` from zero.
        let scale = v0.abs().max(value.abs()).max(1.0);
        let offset = 0.291_7 + 0.017 * seen.len() as f64;
        let mut shifted = v0 + offset * scale;
        if shifted.abs() < 0.5 * offset * scale {
            shifted = v0 - offset * scale;
        }
        move_parameter(&mut generic, name, shifted);
    }
    generic
}

/// Refuse a hypothesis at which a parameter or coupling the card keeps finite is not
/// (`set aEWM1 0` makes the Standard Model's `aEW = 1/aEWM1` infinite), before any
/// event is weighted at it.
fn check_finite(base: &EvaluatedModel, launches: &[Launch]) -> Result<(), ReweightError> {
    let at_card: BTreeSet<&str> = base.non_finite().into_iter().collect();
    for launch in launches {
        let point = moved_to(base, launch.values.iter().map(|(n, v)| (n.as_str(), *v)));
        if let Some(name) = point
            .non_finite()
            .into_iter()
            .find(|n| !at_card.contains(n))
        {
            let value = match point.param_values.get(name) {
                Some(v) => v.to_string(),
                None => {
                    let id = point.model().coupling_id(name).expect("a named coupling");
                    point.coupling(id).to_string()
                }
            };
            return Err(ReweightError::NonFinite {
                launch: launch.id.clone(),
                name: name.to_string(),
                value,
            });
        }
    }
    Ok(())
}

/// Refuse a hypothesis that moves the mass of one of the subprocess's own legs.
fn check_external_masses(
    evaluator: &AmplitudeEvaluator,
    model: &UFOModel,
    launches: &[Launch],
) -> Result<(), ReweightError> {
    for launch in launches {
        for (name, _) in &launch.values {
            let mut moved = model.params.dependents(name);
            moved.insert(name.clone());
            for &pid in evaluator.external_particles() {
                let particle = model.particle(pid);
                if moved.contains(&particle.mass_param) {
                    return Err(ReweightError::ExternalMass {
                        launch: launch.id.clone(),
                        param: particle.mass_param.clone(),
                        particle: particle.name.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Refuse a subprocess the per-event-helicity ratio cannot serve (see
/// [`ReweightPlan::new`]).
///
/// A combination contributes at a parameter point where it does on the probe
/// points helicity pruning reads ([`AmplitudeEvaluator::contributing_helicities`]);
/// one that contributes at some hypothesis's point and not at the card's is
/// never written to an event, so no per-event-helicity weight carries its share
/// of that hypothesis.
fn check_event_helicity(
    evaluator: &AmplitudeEvaluator,
    set: &DiagramSet,
    base: &EvaluatedModel,
    launches: &[Launch],
) -> Result<(), ReweightError> {
    let process = || process_label(set);
    if evaluator.is_polarized() {
        return Err(ReweightError::HelicityPolarized { process: process() });
    }
    if evaluator.is_signed() {
        return Err(ReweightError::HelicitySigned { process: process() });
    }
    let Some(at_card) = evaluator.contributing_helicities(base) else {
        return Err(ReweightError::HelicityUnchecked { process: process() });
    };
    for launch in launches.iter().filter(|l| !l.values.is_empty()) {
        let point = moved_to(base, launch.values.iter().map(|(n, v)| (n.as_str(), *v)));
        let at_launch = evaluator
            .contributing_helicities(&point)
            .expect("probed at the card's point, so at every point");
        if let Some(c) = (0..at_card.len()).find(|&c| at_launch[c] && !at_card[c]) {
            return Err(ReweightError::HelicityRevived {
                launch: launch.id.clone(),
                process: process(),
                helicity: evaluator.helicities()[c].clone(),
            });
        }
    }
    Ok(())
}

/// Compile `sets`, the pairings of `set` ([`pairing_sets`]), pruned at
/// `generic` as the subprocess is. Refused where a hypothesis gives a pairing
/// an amplitude that vanishes at `base`, the card's parameters: on the probe
/// points helicity pruning reads, no combination of it contributes at the card
/// and some does at the hypothesis.
fn pairing_plan(
    bits: Vec<u64>,
    sets: &[DiagramSet],
    set: &DiagramSet,
    model: &UFOModel,
    base: &EvaluatedModel,
    generic: &EvaluatedModel,
    launches: &[Launch],
) -> Result<PairingPlan, ReweightError> {
    let mut evaluators = Vec::with_capacity(sets.len());
    for subset in sets {
        let mut evaluator = AmplitudeEvaluator::compile(subset, model)
            .map_err(|e| ReweightError::Compile(e.to_string()))?;
        evaluator.prune_zero_helicities(generic);
        let silent_at_card = evaluator
            .contributing_helicities(base)
            .is_some_and(|at_card| !at_card.contains(&true));
        if silent_at_card {
            for launch in launches.iter().filter(|l| !l.values.is_empty()) {
                let point = moved_to(base, launch.values.iter().map(|(n, v)| (n.as_str(), *v)));
                let revived = evaluator
                    .contributing_helicities(&point)
                    .is_some_and(|at| at.contains(&true));
                if revived {
                    return Err(ReweightError::PairingRevived {
                        launch: launch.id.clone(),
                        process: process_label(set),
                    });
                }
            }
        }
        evaluators.push(evaluator);
    }
    Ok(PairingPlan { bits, evaluators })
}

fn process_label(set: &DiagramSet) -> String {
    format!(
        "{} > {}",
        set.particles_in.join(" "),
        set.particles_out.join(" ")
    )
}

/// What one polynomial group of hypotheses becomes for one subprocess.
enum GroupPlan {
    /// The hypotheses leave this subprocess's `|M|²` where it is.
    Unchanged,
    /// Evaluating the hypotheses directly is no dearer.
    Exact,
    /// The group, and each slot node's full parameter point.
    Polynomial(PolynomialGroup, Vec<Vec<(String, f64)>>),
}

/// Decide, for one subprocess, which hypotheses the polynomial path serves.
fn plan_subprocess(
    evaluator: AmplitudeEvaluator,
    set: &DiagramSet,
    model: &UFOModel,
    base: &EvaluatedModel,
    launches: &[Launch],
    options: &ReweightOptions,
) -> Result<SubPlan, ReweightError> {
    let mut slots = vec![base.clone()];
    let mut groups = Vec::new();
    let mut exact = Vec::new();

    // `(parameters, members, forced)`: with an explicit coupling set, one group
    // over all of it that must be served; otherwise one per single parameter,
    // served where cheaper.
    let mut specs: Vec<(Vec<String>, Vec<usize>, bool)> = Vec::new();
    let moving = |k: usize| !launches[k].values.is_empty();
    if options.exact {
        exact.extend((0..launches.len()).filter(|&k| moving(k)));
    } else if let Some(couplings) = &options.couplings {
        specs.push((
            couplings.clone(),
            (0..launches.len()).filter(|&k| moving(k)).collect(),
            true,
        ));
    } else {
        let mut by_param: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (k, launch) in launches.iter().enumerate() {
            match launch.values.as_slice() {
                [] => {}
                [(name, _)] => by_param.entry(name.as_str()).or_default().push(k),
                _ => exact.push(k),
            }
        }
        specs.extend(
            by_param
                .into_iter()
                .map(|(p, members)| (vec![p.to_string()], members, false)),
        );
    }

    for (params, members, forced) in specs {
        let names: Vec<&str> = params.iter().map(String::as_str).collect();
        let support = PolyAnalysis::new(model, &names).amplitude_support(&set.diagrams);
        let plan = match support {
            None if forced => {
                return Err(ReweightError::NotPolynomial {
                    couplings: params.join(","),
                    process: process_label(set),
                })
            }
            None => GroupPlan::Exact,
            Some(s) if s.is_constant() => GroupPlan::Unchanged,
            Some(s) => polynomial_group(&params, &s, base, &members, launches, !forced).map_err(
                |reason| ReweightError::NodeSystem {
                    process: process_label(set),
                    reason,
                },
            )?,
        };
        match plan {
            GroupPlan::Unchanged => {}
            GroupPlan::Exact => exact.extend(members),
            GroupPlan::Polynomial(mut group, points) => {
                let mut points = points.into_iter();
                for node in group.nodes.iter_mut() {
                    if let NodeSource::Slot(slot) = node {
                        let point = points.next().expect("one point per slot node");
                        let model = moved_to(base, point.iter().map(|(n, v)| (n.as_str(), *v)));
                        *slot = slots.len();
                        slots.push(model);
                    }
                }
                groups.push(group);
            }
        }
    }

    // One slot per distinct parameter point, the card's own included, which is the
    // cost the polynomial gate compares against.
    exact.sort_unstable();
    let mut exact_points: Vec<(Vec<(String, u64)>, usize)> = Vec::new();
    let exact = exact
        .into_iter()
        .map(|k| {
            let mut key: Vec<(String, u64)> = launches[k]
                .values
                .iter()
                .filter(|(name, value)| base.param_values[name].re != *value)
                .map(|(name, value)| (name.clone(), value.to_bits()))
                .collect();
            key.sort();
            if key.is_empty() {
                return (k, 0);
            }
            if let Some(&(_, slot)) = exact_points.iter().find(|(p, _)| *p == key) {
                return (k, slot);
            }
            let values = launches[k].values.iter().map(|(n, v)| (n.as_str(), *v));
            slots.push(moved_to(base, values));
            exact_points.push((key, slots.len() - 1));
            (k, slots.len() - 1)
        })
        .collect();

    Ok(SubPlan {
        evaluator,
        pairings: None,
        pdgs: Vec::new(),
        slots,
        groups,
        exact,
    })
}

/// The variables a group's polynomial actually runs over, and the affine map
/// `x = (P − c)/h` into the unit box its monomials are evaluated in.
struct Coordinates {
    /// Indices into the group's parameter list.
    active: Vec<usize>,
    center: Vec<f64>,
    half: Vec<f64>,
    lo: Vec<f64>,
    hi: Vec<f64>,
}

impl Coordinates {
    fn scaled(&self, point: &[f64]) -> Vec<f64> {
        self.active
            .iter()
            .enumerate()
            .map(|(a, &i)| (point[i] - self.center[a]) / self.half[a])
            .collect()
    }
}

fn monomial(x: &[f64], exponents: &[u8]) -> f64 {
    x.iter()
        .zip(exponents)
        .map(|(v, &e)| v.powi(i32::from(e)))
        .product()
}

/// The polynomial group serving `members` jointly in `params`, whose amplitude
/// carries the monomials `support`.
///
/// With `gate`, a group that would cost as many evaluations as its hypotheses is
/// declined ([`GroupPlan::Exact`]). The error is a node system that cannot be
/// solved stably, which only an explicitly requested group reports.
fn polynomial_group(
    params: &[String],
    support: &Support,
    base: &EvaluatedModel,
    members: &[usize],
    launches: &[Launch],
    gate: bool,
) -> Result<GroupPlan, String> {
    let v0: Vec<f64> = params.iter().map(|p| base.param_values[p].re).collect();
    let point_of = |k: usize| -> Vec<f64> {
        let mut p = v0.clone();
        for (name, value) in &launches[k].values {
            if let Some(i) = params.iter().position(|q| q == name) {
                p[i] = *value;
            }
        }
        p
    };
    let points: Vec<Vec<f64>> = members.iter().map(|&k| point_of(k)).collect();

    // A parameter the amplitude does not carry, or one no hypothesis moves off the
    // card, is not a variable of this polynomial.
    let mut coords = Coordinates {
        active: Vec::new(),
        center: Vec::new(),
        half: Vec::new(),
        lo: Vec::new(),
        hi: Vec::new(),
    };
    for i in 0..params.len() {
        let lo = points.iter().map(|p| p[i]).fold(v0[i], f64::min);
        let hi = points.iter().map(|p| p[i]).fold(v0[i], f64::max);
        if support.max_exponent(i) == 0 || !(hi > lo) {
            continue;
        }
        // Centred at zero where the range reaches it, which keeps the monomials
        // the analysis proved; elsewhere at the middle, which needs every lower
        // power too.
        let center = if lo <= 0.0 && 0.0 <= hi {
            0.0
        } else {
            0.5 * (lo + hi)
        };
        coords.active.push(i);
        coords.center.push(center);
        coords
            .half
            .push((lo - center).abs().max((hi - center).abs()));
        coords.lo.push(lo);
        coords.hi.push(hi);
    }
    if coords.active.is_empty() {
        return Ok(GroupPlan::Unchanged);
    }

    let basis = monomial_basis(support, &coords);
    let k = basis.len();

    if gate {
        let base_x = coords.scaled(&v0);
        let mut distinct: Vec<Vec<u64>> = points
            .iter()
            .map(|p| coords.scaled(p))
            .filter(|x| *x != base_x)
            .map(|x| x.iter().map(|v| v.to_bits()).collect())
            .collect();
        distinct.sort();
        distinct.dedup();
        if k > distinct.len() {
            return Ok(GroupPlan::Exact);
        }
    }

    let candidates = candidate_nodes(&coords, &basis, &v0);
    let chosen = select_nodes(&candidates, &basis, &coords)?;

    let v = DMatrix::from_fn(k, k, |row, col| {
        monomial(&coords.scaled(&candidates[chosen[row]]), &basis[col])
    });
    let singular = v.clone().svd(false, false).singular_values;
    let condition = singular.max() / singular.min();
    if !(condition <= MAX_CONDITION) {
        return Err(format!(
            "the {k} interpolation nodes are ill-conditioned (condition number {condition:.1e})"
        ));
    }
    let vt = v.transpose().full_piv_lu();
    let weights = members
        .iter()
        .zip(&points)
        .map(|(&launch, p)| {
            let x = coords.scaled(p);
            let rhs = DVector::from_iterator(k, basis.iter().map(|e| monomial(&x, e)));
            let u = vt
                .solve(&rhs)
                .ok_or_else(|| "the interpolation nodes are singular".to_string())?;
            Ok((launch, u.iter().copied().collect()))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let nodes = (0..k)
        .map(|j| {
            if j == 0 {
                NodeSource::Base
            } else {
                NodeSource::Slot(0)
            }
        })
        .collect();
    let node_points = chosen[1..]
        .iter()
        .map(|&c| {
            coords
                .active
                .iter()
                .map(|&i| (params[i].clone(), candidates[c][i]))
                .collect()
        })
        .collect();
    Ok(GroupPlan::Polynomial(
        PolynomialGroup {
            params: coords.active.iter().map(|&i| params[i].clone()).collect(),
            nodes,
            launches: weights,
        },
        node_points,
    ))
}

/// The monomials of the amplitude in the group's own coordinates: the support
/// projected onto the active variables and, along each variable whose centre is
/// not zero, closed downwards — `(c + h·x)ⁿ` carries every lower power of `x`.
fn monomial_basis(support: &Support, coords: &Coordinates) -> Vec<Vec<u8>> {
    let mut basis: BTreeSet<Vec<u8>> = support
        .terms()
        .map(|t| coords.active.iter().map(|&i| t[i]).collect())
        .collect();
    for (a, &c) in coords.center.iter().enumerate() {
        if c == 0.0 {
            continue;
        }
        let mut closed = BTreeSet::new();
        for t in &basis {
            for e in 0..=t[a] {
                let mut lower = t.clone();
                lower[a] = e;
                closed.insert(lower);
            }
        }
        basis = closed;
    }
    basis.into_iter().collect()
}

/// Candidate nodes, full parameter points: the card's first, then the tensor grid
/// of Chebyshev–Lobatto points along each active variable (as many as its degree
/// needs), or a seeded sample of that grid when it is much larger than the basis.
fn candidate_nodes(coords: &Coordinates, basis: &[Vec<u8>], v0: &[f64]) -> Vec<Vec<f64>> {
    let axes: Vec<Vec<f64>> = (0..coords.active.len())
        .map(|a| {
            let degree = basis.iter().map(|t| t[a]).max().unwrap_or(0).max(1) as usize;
            let (lo, hi) = (coords.lo[a], coords.hi[a]);
            (0..=degree)
                .map(|j| {
                    let x = (std::f64::consts::PI * j as f64 / degree as f64).cos();
                    lo + (hi - lo) * (1.0 - x) / 2.0
                })
                .collect()
        })
        .collect();
    let at = |index: &[usize]| -> Vec<f64> {
        let mut p = v0.to_vec();
        for (a, &i) in coords.active.iter().enumerate() {
            p[i] = axes[a][index[a]];
        }
        p
    };
    let cap = (CANDIDATES_PER_TERM * basis.len()).max(64);
    let grid: Option<usize> = axes
        .iter()
        .try_fold(1usize, |n, axis| n.checked_mul(axis.len()));
    let mut out = vec![v0.to_vec()];
    match grid {
        Some(n) if n <= cap => {
            let mut index = vec![0; axes.len()];
            for _ in 0..n {
                out.push(at(&index));
                for (a, i) in index.iter_mut().enumerate() {
                    *i += 1;
                    if *i < axes[a].len() {
                        break;
                    }
                    *i = 0;
                }
            }
        }
        _ => {
            let mut rng = ChaCha8Rng::seed_from_u64(CANDIDATE_SEED);
            for _ in 0..cap {
                let index: Vec<usize> = axes
                    .iter()
                    .map(|axis| rng.random_range(0..axis.len()))
                    .collect();
                out.push(at(&index));
            }
        }
    }
    out
}

/// Pick the card point and the `K − 1` candidates that, after it, best span the
/// monomial basis: a column-pivoted QR of the candidates' monomial vectors with
/// the card's projected out, whose pivot order is the greedy choice.
fn select_nodes(
    candidates: &[Vec<f64>],
    basis: &[Vec<u8>],
    coords: &Coordinates,
) -> Result<Vec<usize>, String> {
    let k = basis.len();
    let rows: Vec<Vec<f64>> = candidates
        .iter()
        .map(|p| {
            let x = coords.scaled(p);
            basis.iter().map(|e| monomial(&x, e)).collect()
        })
        .collect();
    let norm = rows[0].iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(norm > 0.0) {
        return Err("every monomial of the amplitude vanishes at the card's parameters".into());
    }
    let q: Vec<f64> = rows[0].iter().map(|v| v / norm).collect();
    let others = candidates.len() - 1;
    let residual = DMatrix::from_fn(k, others, |r, c| {
        let row = &rows[c + 1];
        let dot: f64 = row.iter().zip(&q).map(|(a, b)| a * b).sum();
        row[r] - dot * q[r]
    });
    let qr = residual.col_piv_qr();
    let mut order = DMatrix::from_fn(1, others, |_, c| c as f64);
    qr.p().permute_columns(&mut order);
    let mut chosen = vec![0];
    chosen.extend(order.iter().take(k - 1).map(|&c| c as usize + 1));
    if chosen.len() < k {
        return Err(format!(
            "{} candidate nodes cannot determine {k} monomials",
            candidates.len()
        ));
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::helas::eval::BoundAmplitude;
    use crate::phasespace::rambo_massive;
    use crate::reweight::card::ReweightCard;
    use crate::reweight::{resolve, resolve_couplings};
    use crate::ufo::sm::{sm_model, SMRestrict};
    use rand::rngs::StdRng;
    use std::sync::Arc;

    type V = LorentzVector<f64>;

    fn sets(process: &str, model: &UFOModel) -> Vec<DiagramSet> {
        let card =
            parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
        generate_from_proc_card(&card, model)
            .unwrap()
            .into_iter()
            .filter(|s| !s.diagrams.is_empty())
            .collect()
    }

    /// Partonic-CM points for a 2 → n process, beams along ±z on their mass shells.
    fn points(eval: &AmplitudeEvaluator, evaluated: &EvaluatedModel, sqrt_s: f64) -> Vec<Vec<V>> {
        let mass = |p| evaluated.mass(p);
        let ext = eval.external_particles();
        let masses: Vec<f64> = ext[2..].iter().map(|&p| mass(p)).collect();
        let (m1, m2) = (mass(ext[0]), mass(ext[1]));
        let s = sqrt_s * sqrt_s;
        let e1 = (s + m1 * m1 - m2 * m2) / (2.0 * sqrt_s);
        let pz = (e1 * e1 - m1 * m1).sqrt();
        let mut rng = StdRng::seed_from_u64(0x2E_3E16);
        (0..8)
            .map(|_| {
                let mut p = vec![V::new(e1, 0.0, 0.0, pz), V::new(sqrt_s - e1, 0.0, 0.0, -pz)];
                p.extend(rambo_massive(sqrt_s, &masses, &mut rng));
                p
            })
            .collect()
    }

    fn plan(
        process: &str,
        card: &str,
        options: ReweightOptions,
    ) -> (Arc<UFOModel>, EvaluatedModel, Vec<DiagramSet>, ReweightPlan) {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let sets = sets(process, &model);
        let card: ReweightCard = card.parse().unwrap();
        let launches = resolve(&card, &model).unwrap();
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let plan = ReweightPlan::new(&refs, &[], &model, &base, launches, options).unwrap();
        (model, base, sets, plan)
    }

    fn joint(names: &[&str]) -> ReweightOptions {
        let model = sm_model(SMRestrict::Default);
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        ReweightOptions {
            exact: false,
            couplings: Some(resolve_couplings(&model, &names).unwrap()),
            ..ReweightOptions::default()
        }
    }

    /// `at`'s external parameters with `moved` applied, evaluated afresh from a
    /// parameter card: no `recompute` on the way, so the oracle does not share the
    /// plan's parameter propagation.
    fn fresh(at: &EvaluatedModel, moved: &[(String, f64)]) -> EvaluatedModel {
        let model = at.model().clone();
        let mut card = crate::ufo::slha::ParamCard::default();
        for p in &model.params.externals {
            let crate::ufo::parameters::ParamNature::External {
                lha_block,
                lha_code,
                ..
            } = &p.nature
            else {
                continue;
            };
            let value = moved
                .iter()
                .rev()
                .find(|(n, _)| *n == p.name)
                .map_or(at.param_values[&p.name].re, |(_, v)| *v);
            card.insert(lha_block, lha_code.clone(), value);
        }
        EvaluatedModel::from_model_card(model, &card).unwrap()
    }

    /// The oracle every path answers to: the unpruned amplitude bound directly at
    /// the hypothesis's parameters, over the one bound at the card's, both
    /// evaluated afresh ([`fresh`]).
    fn direct_ratio(
        set: &DiagramSet,
        model: &UFOModel,
        base: &EvaluatedModel,
        launch: &Launch,
        momenta: &[V],
    ) -> f64 {
        let eval = AmplitudeEvaluator::compile(set, model).unwrap();
        let card = fresh(base, &[]);
        let point = fresh(base, &launch.values);
        let old = BoundAmplitude::<f64>::bind(&eval, &card);
        let new = BoundAmplitude::<f64>::bind(&eval, &point);
        let mut scratch = old.scratch_space();
        new.eval_m2(momenta, &mut scratch) / old.eval_m2(momenta, &mut scratch)
    }

    /// Every hypothesis's ratio at every point against [`direct_ratio`], to `tol`
    /// relative to the larger of the ratio and one; returns the ratios' spread.
    fn check_against_direct(
        process: &str,
        sqrt_s: f64,
        base: &EvaluatedModel,
        plan: &ReweightPlan,
        alpha_s: Option<f64>,
        tol: f64,
    ) -> (f64, f64) {
        let model = base.model().clone();
        let set = &sets(process, &model)[0];
        let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
        let mut at = base.clone();
        if let Some(a) = alpha_s {
            at.set_alpha_s(a).unwrap();
        }
        let mut rw = plan.bind();
        let mut out = Vec::new();
        let mut spread = (f64::INFINITY, 0.0f64);
        for p in points(&eval, base, sqrt_s).iter().take(4) {
            rw.ratios(0, p, alpha_s, None, None, &mut out).unwrap();
            for (launch, &got) in plan.launches().iter().zip(&out) {
                let want = direct_ratio(set, &model, &at, launch, p);
                spread = (spread.0.min(want), spread.1.max(want));
                assert!(
                    (got - want).abs() <= tol * want.abs().max(1.0),
                    "{process} {}: {got} vs {want}",
                    launch.id
                );
            }
        }
        spread
    }

    const YMT_SCAN: &str = "\
launch --rwgt_name=y0
 set ymt 0
launch --rwgt_name=y1
 set ymt 100
launch --rwgt_name=y2
 set ymt 150
launch --rwgt_name=y3
 set ymt 200
launch --rwgt_name=y4
 set ymt 350
";

    /// `e+ e- > t t~ h` is `a + b·ymt` (Higgsstrahlung plus top-Yukawa radiation):
    /// two amplitude classes, so one evaluation beyond the card's serves the scan.
    #[test]
    fn the_polynomial_path_reproduces_direct_evaluation() {
        let (_, base, _, plan) = plan("e+ e- > t t~ h", YMT_SCAN, ReweightOptions::default());
        let summary = plan.summary();
        assert_eq!(
            summary[0].polynomial,
            [PolynomialSummary {
                params: vec!["ymt".into()],
                terms: 2,
                evaluations: 1,
                hypotheses: 5
            }]
        );
        assert_eq!((summary[0].exact, summary[0].evaluations()), (0, 2));
        let spread = check_against_direct("e+ e- > t t~ h", 1000.0, &base, &plan, None, 1e-11);
        // The hypotheses really do move |M|², and not by one common factor.
        assert!(spread.1 / spread.0 > 1.5, "{spread:?}");
    }

    /// The Gram contraction of the JAMPs is `eval_m2`'s own: at the card's point,
    /// `R₀₀` must be `|M|²`. On a two-flow process, so the colour matrix enters.
    /// Blind to a transpose of the colour matrix, which is symmetric.
    #[test]
    fn the_gram_matrix_reproduces_the_matrix_element() {
        let (model, base, sets, plan) = plan(
            "g g > t t~ h",
            "launch\n set ymt 0\nlaunch\n set ymt 120\nlaunch\n set ymt 300\n",
            ReweightOptions::default(),
        );
        assert_eq!(plan.subs[0].evaluator.n_flows(), 2);
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let mut rw = plan.bind();
        let group = &plan.subs[0].groups[0];
        for p in points(&eval, &base, 900.0).iter().take(3) {
            let bound = &mut rw.subs[0];
            let m0 = bound.amps[0].eval_m2(p, &mut bound.scratch);
            bound.read_card_point(p);
            bound.node_gram(&group.nodes, p, None);
            let r00 = bound.gram[0];
            assert!((r00 - m0).abs() <= 1e-13 * m0, "{r00} vs {m0}");
        }
    }

    /// Finer than `|M|²`: the class amplitudes the node solve implies rebuild the
    /// complex JAMP of every helicity combination and colour flow at every
    /// hypothesis, against a direct evaluation there. `u u~ > t t~ h` with both
    /// coupling orders has two flows and two classes: the Yukawa class (QCD and
    /// electroweak diagrams) reaches both flows, and the constant one —
    /// Higgsstrahlung off an s-channel Z, colour-singlet — one of them, which the
    /// Yukawa class shares. A node or flow mix-up in the decomposition is then an
    /// O(1) miss on some entry here while `|M|²` could still agree.
    ///
    /// Blind to anything the two sides share: the evaluator and its helicity
    /// list (the amplitude itself is held to MadGraph by the amplitude oracles),
    /// and the colour matrix, which this never contracts.
    #[test]
    fn class_amplitudes_rebuild_every_helicity_and_flow() {
        let card = "launch\n set ymt 0\nlaunch\n set ymt 100\nlaunch\n set ymt 250\nlaunch\n set ymt 400\n";
        let process = "u u~ > t t~ h QCD=2 QED=3";
        let (model, base, sets, plan) = plan(process, card, joint(&["ymt"]));
        let sub = &plan.subs[0];
        let n = sub.evaluator.n_flows();
        assert_eq!(n, 2);
        let group = &sub.groups[0];
        assert_eq!(group.nodes.len(), 2, "classes 1 and ymt");
        let ymt = |m: &EvaluatedModel| m.param_values["ymt"].re;
        let node_ymt: Vec<f64> = group
            .nodes
            .iter()
            .map(|node| match *node {
                NodeSource::Base => ymt(&sub.slots[0]),
                NodeSource::Slot(s) => ymt(&sub.slots[s]),
            })
            .collect();
        assert!(node_ymt[0] != node_ymt[1]);

        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let mut rw = plan.bind();
        let mut direct = Vec::new();
        let mut populated = [vec![false; n], vec![false; n]];
        for p in points(&eval, &base, 1000.0).iter().take(3) {
            let bound = &mut rw.subs[0];
            bound.read_card_point(p);
            bound.node_gram(&group.nodes, p, None);
            let (j0, j1) = (bound.jamps[0].clone(), bound.jamps[1].clone());
            // `J(y) = a + y·b`, read off the two nodes.
            let b: Vec<Complex64> = j0
                .iter()
                .zip(&j1)
                .map(|(x0, x1)| (x1 - x0) / (node_ymt[1] - node_ymt[0]))
                .collect();
            let a: Vec<Complex64> = j0
                .iter()
                .zip(&b)
                .map(|(x0, bb)| x0 - bb * node_ymt[0])
                .collect();
            let scale = j0.iter().chain(&j1).map(|z| z.norm()).fold(0.0, f64::max);
            for (k, (aa, bb)) in a.iter().zip(&b).enumerate() {
                populated[0][k % n] |= aa.norm() > 1e-6 * scale;
                populated[1][k % n] |= bb.norm() > 1e-6 * scale;
            }
            for (launch, u) in &group.launches {
                let values = &plan.launches[*launch].values;
                let y = values[0].1;
                let point = fresh(&base, values);
                let bound_direct = BoundAmplitude::<f64>::bind(&sub.evaluator, &point);
                let mut scratch = bound_direct.scratch_space();
                bound_direct.eval_hel_jamps(p, &mut scratch, &mut direct);
                assert_eq!(direct.len(), a.len());
                for (k, want) in direct.iter().enumerate() {
                    let classes = a[k] + b[k] * y;
                    let nodes = j0[k] * u[0] + j1[k] * u[1];
                    for (what, got) in [("classes", classes), ("node weights", nodes)] {
                        assert!(
                            (got - want).norm() <= 1e-11 * scale,
                            "ymt {y}, helicity combination {}, flow {}: {what} give {got} \
                             against {want}",
                            k / n,
                            k % n
                        );
                    }
                }
            }
        }
        let reached = |c: usize| populated[c].iter().filter(|&&f| f).count();
        assert_eq!(
            (reached(0), reached(1)),
            (1, 2),
            "flows reached: {populated:?}"
        );
        assert!(
            (0..n).any(|f| populated[0][f] && populated[1][f]),
            "the classes share no flow: {populated:?}"
        );
    }

    /// The case the polynomial path exists for: SMEFTsim with one insertion per
    /// diagram and a basis grid in three coefficients — a top dipole (`ctWRe`, a new
    /// Lorentz structure), `cHt` (on the Standard Model's own `Z t t~` vertex) and
    /// `cHWB` (the input-scheme shift, on both fermion lines). `K = 1 + 3` monomials
    /// serve all eleven hypotheses, against direct evaluation.
    #[test]
    fn a_smeft_basis_grid_takes_one_evaluation_per_coefficient() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
        let model = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
        let base = EvaluatedModel::from_model(model.clone());
        let process = "e+ e- > t t~ NP<=1";
        let sets = sets(process, &model);
        let mut card = String::new();
        for (a, b, c) in [
            (0, 0, 0),
            (1, 0, 0),
            (0, 1, 0),
            (0, 0, 1),
            (1, 1, 0),
            (1, 0, 1),
            (0, 1, 1),
            (2, 0, 0),
            (0, 2, 0),
            (0, 0, 2),
            (-1, 1, 1),
        ] {
            card += &format!(
                "launch\n set ctWRe {a}\n set cHt {b}\n set cHWB {}\n",
                0.5 * f64::from(c)
            );
        }
        let launches = resolve(&card.parse().unwrap(), &model).unwrap();
        let names: Vec<String> = ["ctWRe", "cHt", "cHWB"].map(String::from).to_vec();
        let options = ReweightOptions {
            exact: false,
            couplings: Some(resolve_couplings(&model, &names).unwrap()),
            ..ReweightOptions::default()
        };
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let plan = ReweightPlan::new(&refs, &[], &model, &base, launches, options).unwrap();
        let g = &plan.summary()[0].polynomial[0];
        assert_eq!((g.terms, g.evaluations, g.hypotheses), (4, 3, 11), "{g:?}");

        // No diagram spans several classes here. SMEFTsim puts `cHt` beside the
        // Standard Model's own couplings on one `Z t t~` vertex, but gives every
        // coefficient its own coupling order (`NPcHt`, `NPctW`, ...), so the vertex
        // splits into one interaction per order, as MadGraph splits it. A coupling
        // that is itself `a + b·c` would make a diagram span two classes; this
        // model has none.
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut analysis = PolyAnalysis::new(&model, &names);
        let spanning = sets[0]
            .diagrams
            .iter()
            .filter(|d| {
                analysis
                    .amplitude_support(std::slice::from_ref(*d))
                    .is_some_and(|s| s.terms().count() > 1)
            })
            .count();
        assert_eq!((sets[0].diagrams.len(), spanning), (36, 0));

        let spread = check_against_direct(process, 500.0, &base, &plan, None, 1e-9);
        assert!(spread.1 / spread.0 > 1.2, "{spread:?}");
    }

    /// The monomials of an amplitude are those of the couplings its vertices bind: a
    /// charged vertex's are its Hermitian partner's. In the boson toy model the two charge
    /// states of `W H S` have couplings of their own, `gaR` and `gacR`, and a process
    /// moves with one of them only. Reading the vertices' own couplings in `poly.rs` takes
    /// the amplitude for constant in the one it moves with, and fails.
    #[test]
    fn a_charged_vertex_moves_with_its_partners_coupling() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/vibegraph_toy_boson_UFO");
        let model = UFOModel::load(&dir, None).unwrap();
        let base = EvaluatedModel::from_model(model.clone());
        let card: String = [(0.9, 0.2), (-0.6, 0.8), (0.4, -1.3), (1.7, 1.1)]
            .iter()
            .map(|(a, ac)| format!("launch\n set gaR {a}\n set gacR {ac}\n"))
            .collect();
        let names = ["gaR", "gacR"].map(String::from);
        let launches = resolve(&card.parse().unwrap(), &model).unwrap();
        for process in [
            "ut dt~ > hp+ st QED<=2 NPA<=1 NPB<=1",
            "dt ut~ > hp- st QED<=2 NPA<=1 NPB<=1",
        ] {
            let sets = sets(process, &model);
            let refs: Vec<&DiagramSet> = sets.iter().collect();
            let options = ReweightOptions {
                exact: false,
                couplings: Some(resolve_couplings(&model, &names).unwrap()),
                ..ReweightOptions::default()
            };
            let plan =
                ReweightPlan::new(&refs, &[], &model, &base, launches.clone(), options).unwrap();
            let spread = check_against_direct(process, 600.0, &base, &plan, None, 1e-9);
            assert!(spread.1 / spread.0 > 1.2, "{process}: {spread:?}");
        }
    }

    /// A vertex that evaluates its Hermitian partner's terms moves with the partner's
    /// parameters, not its own: on `ut~ dt st+` the split toy model has two vertices, one
    /// coupling carrying `ya` and the other `yb`, and the conjugate vertex's one coupling
    /// carries both. Each charge state is reweighted to other complex values of either
    /// and of both, on the polynomial path and on the exact one, against direct
    /// evaluation. Both charge states carry the same parameters, so this cannot see which
    /// of the two `poly.rs` reads.
    #[test]
    fn a_vertex_evaluating_its_partners_terms_moves_with_them() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/vibegraph_toy_split_UFO");
        let model = UFOModel::load(&dir, None).unwrap();
        let base = EvaluatedModel::from_model(model.clone());
        let card: String = [
            (0.23, 0.41, -0.8, 0.3),
            (0.5, -0.6, 0.37, -0.19),
            (0.1, 0.9, 0.7, 0.2),
            (-0.4, 0.2, 0.0, 0.6),
            (0.0, 0.0, 0.37, -0.19),
            (0.3, 0.3, 0.3, -0.5),
        ]
        .iter()
        .map(|(ya, ya_i, yb, yb_i)| {
            format!("launch\n set ya {ya}\n set yaI {ya_i}\n set yb {yb}\n set ybI {yb_i}\n")
        })
        .collect();
        let names = ["ya", "yaI", "yb", "ybI"].map(String::from);
        let launches = resolve(&card.parse().unwrap(), &model).unwrap();
        for process in [
            "ut dt~ > st+ zt QED<=2 NPS<=1",
            "dt ut~ > st- zt QED<=2 NPS<=1",
        ] {
            let sets = sets(process, &model);
            let refs: Vec<&DiagramSet> = sets.iter().collect();
            for exact in [false, true] {
                let options = ReweightOptions {
                    exact,
                    couplings: Some(resolve_couplings(&model, &names).unwrap()),
                    ..ReweightOptions::default()
                };
                let plan = ReweightPlan::new(&refs, &[], &model, &base, launches.clone(), options)
                    .unwrap();
                let in_groups: usize = plan.summary()[0]
                    .polynomial
                    .iter()
                    .map(|g| g.hypotheses)
                    .sum();
                assert_eq!(in_groups, if exact { 0 } else { 6 }, "{process}");
                let spread = check_against_direct(process, 600.0, &base, &plan, None, 1e-9);
                assert!(spread.1 / spread.0 > 1.2, "{process}: {spread:?}");
            }
        }
    }

    /// The node count is load-bearing: the ymt scan's `|M|²` has a quadratic
    /// term a straight line through the ends misses by far more than rounding.
    #[test]
    fn a_lower_degree_would_be_wrong() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let set = &sets("e+ e- > t t~ h", &model)[0];
        let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
        let p = &points(&eval, &base, 1000.0)[0];
        let at = |v: f64| {
            let mut point = base.clone();
            point.recompute("ymt", v.into()).unwrap();
            let bound = BoundAmplitude::<f64>::bind(&eval, &point);
            let mut scratch = bound.scratch_space();
            bound.eval_m2(p, &mut scratch)
        };
        let (m0, m1, m2) = (at(0.0), at(175.0), at(350.0));
        let linear = 0.5 * (m0 + m2);
        assert!(
            (linear - m1).abs() > 1e-3 * m1,
            "the quadratic term is too small for this check: {m0} {m1} {m2}"
        );
    }

    #[test]
    fn the_exact_path_agrees_with_direct_evaluation() {
        let (_, base, _, exact) = plan(
            "e+ e- > t t~ h",
            YMT_SCAN,
            ReweightOptions {
                exact: true,
                ..ReweightOptions::default()
            },
        );
        assert_eq!(exact.summary()[0].exact, 5);
        check_against_direct("e+ e- > t t~ h", 800.0, &base, &exact, None, 1e-12);
    }

    /// Launches at one parameter point share one evaluation, and a launch at the
    /// card's own point takes none: the exact path costs what the polynomial gate
    /// compares it against.
    #[test]
    fn the_exact_path_evaluates_each_distinct_point_once() {
        let card = "launch --rwgt_name=a\n set ymt 100\nlaunch --rwgt_name=b\n set ymt 100\n\
                    launch --rwgt_name=c\n set ymt 173\nlaunch --rwgt_name=d\n set ymt 200\n";
        let options = ReweightOptions {
            exact: true,
            ..ReweightOptions::default()
        };
        let (_, base, _, plan) = plan("e+ e- > t t~ h", card, options);
        assert_eq!(
            base.param_values["ymt"].re, 173.0,
            "launch c is at the card"
        );
        let summary = &plan.summary()[0];
        assert_eq!((summary.exact, summary.exact_evaluations), (4, 2));
        assert_eq!(summary.evaluations(), 3);
        assert_eq!(plan.subs[0].slots.len(), 3);
        check_against_direct("e+ e- > t t~ h", 800.0, &base, &plan, None, 1e-12);
    }

    /// Two polynomial groups in one subprocess share the card point's JAMPs, read
    /// once per event: `ymt` and `ymtau` scanned separately on `ta+ ta- > t t~ h`.
    #[test]
    fn polynomial_groups_share_the_card_point() {
        let card = "launch\n set ymt 100\nlaunch\n set ymt 200\nlaunch\n set ymt 0\n\
                    launch\n set ymtau 3\nlaunch\n set ymtau 0\nlaunch\n set ymtau 9\n";
        let (_, base, _, plan) = plan("ta+ ta- > t t~ h", card, ReweightOptions::default());
        let summary = &plan.summary()[0];
        // Each scan is quadratic (diagrams with two Yukawa vertices), K = 3 apiece:
        // the card's evaluation plus two nodes per group.
        assert_eq!(summary.polynomial.len(), 2, "{summary:?}");
        assert_eq!(summary.evaluations(), 5, "{summary:?}");
        check_against_direct("ta+ ta- > t t~ h", 1200.0, &base, &plan, None, 1e-10);
    }

    /// A hypothesis at which a parameter the card keeps finite is not is refused
    /// before any event is weighted: `aEWM1 = 0` makes `aEW = 1/aEWM1` infinite.
    #[test]
    fn a_non_finite_hypothesis_is_refused() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let sets = sets("e+ e- > mu+ mu-", &model);
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let launches = resolve(
            &"launch --rwgt_name=zero\n set aEWM1 0\n".parse().unwrap(),
            &model,
        )
        .unwrap();
        let options = ReweightOptions {
            exact: true,
            ..ReweightOptions::default()
        };
        match ReweightPlan::new(&refs, &[], &model, &base, launches, options) {
            Err(ReweightError::NonFinite { launch, .. }) => assert_eq!(launch, "zero"),
            other => panic!("expected a refusal, got {:?}", other.err()),
        }
    }

    /// A launch naming a parameter the model lacks is refused by the plan, naming
    /// it, whoever built the launch.
    #[test]
    fn a_launch_naming_an_unknown_parameter_is_refused() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let sets = sets("e+ e- > mu+ mu-", &model);
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let launch = Launch {
            id: "x".into(),
            info: String::new(),
            values: vec![("no_such_parameter".into(), 1.0)],
        };
        match ReweightPlan::new(&refs, &[], &model, &base, vec![launch], Default::default()) {
            Err(ReweightError::UnknownParameter { what, .. }) => {
                assert!(what.contains("no_such_parameter"), "{what}")
            }
            other => panic!("expected a refusal, got {:?}", other.err()),
        }
    }

    /// The pruning point stays away from zero, where a coupling's contributions
    /// vanish: a card at `ymt = -offset` with a first hypothesis at `ymt = 1` puts
    /// the plain shift `ymt + offset · max(|ymt|, 1)` exactly at zero, which would
    /// prune the top-Yukawa diagrams every other hypothesis needs.
    #[test]
    fn the_pruning_point_avoids_zero() {
        let model = sm_model(SMRestrict::Default);
        let mut base = EvaluatedModel::from_model(model.clone());
        base.recompute("ymt", (-(0.291_7 + 0.017)).into()).unwrap();
        let launches = resolve(
            &"launch\n set ymt 1\nlaunch\n set ymt 173\nlaunch\n set ymt 350\n"
                .parse()
                .unwrap(),
            &model,
        )
        .unwrap();
        let generic = generic_point(&base, &launches);
        assert!(
            generic.param_values["ymt"].re.abs() > 0.1,
            "{}",
            generic.param_values["ymt"]
        );
        let sets = sets("e+ e- > t t~ h", &model);
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let plan = ReweightPlan::new(
            &refs,
            &[],
            &model,
            &base,
            launches,
            ReweightOptions::default(),
        )
        .unwrap();
        check_against_direct("e+ e- > t t~ h", 1000.0, &base, &plan, None, 1e-9);
    }

    /// One hypothesis along a parameter is cheaper evaluated directly, and a
    /// hypothesis moving a parameter the process does not see changes nothing.
    #[test]
    fn the_plan_picks_the_cheaper_path() {
        let (_, _, _, one) = plan(
            "e+ e- > t t~ h",
            "launch\n set ymt 150\n",
            ReweightOptions::default(),
        );
        let s = &one.summary()[0];
        assert!(s.polynomial.is_empty());
        assert_eq!(s.exact, 1);

        let (model, base, sets, blind) = plan(
            "e+ e- > mu+ mu-",
            "launch\n set ymt 150\nlaunch\n set ymt 200\nlaunch\n set ymt 1\n",
            ReweightOptions::default(),
        );
        let s = &blind.summary()[0];
        assert_eq!((s.unchanged, s.exact, s.evaluations()), (3, 0, 1));
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let mut rw = blind.bind();
        let mut out = Vec::new();
        rw.ratios(
            0,
            &points(&eval, &base, 300.0)[0],
            None,
            None,
            None,
            &mut out,
        )
        .unwrap();
        assert_eq!(out, vec![1.0; 3]);
    }

    /// Without an explicit coupling set, a parameter that is not a polynomial
    /// coupling — the Z mass, also a propagator pole — and a launch moving two
    /// parameters take the exact path.
    #[test]
    fn non_polynomial_and_multi_parameter_hypotheses_are_exact() {
        let card = "\
launch --rwgt_name=mz
 set MZ 91.0
launch --rwgt_name=both
 set ymt 150
 set ymtau 2.0
launch --rwgt_name=mz2
 set MZ 92.0
launch --rwgt_name=mz3
 set MZ 93.0
launch --rwgt_name=aew
 set aEWM1 130
";
        let (_, base, _, plan) = plan("e+ e- > t t~ h", card, ReweightOptions::default());
        let s = &plan.summary()[0];
        assert!(s.polynomial.is_empty(), "{s:?}");
        assert_eq!(s.exact, 5);
        check_against_direct("e+ e- > t t~ h", 900.0, &base, &plan, None, 1e-12);
    }

    /// A basis-point grid over two couplings, the way an effective-theory scan is
    /// laid out, served jointly. `ta+ ta- > t t~ h` radiates the Higgs off either
    /// fermion line, and an s-channel Higgs joins the two Yukawas in one diagram,
    /// so the amplitude carries `1`, `ymt`, `ymtau` and `ymt·ymtau` — and `ymb`,
    /// named in the set, enters nowhere.
    #[test]
    fn a_joint_coupling_grid_reproduces_direct_evaluation() {
        let mut card = String::new();
        for (i, ymt) in [0.0, 100.0, 250.0].iter().enumerate() {
            for (j, ymtau) in [0.0, 1.777, 5.0].iter().enumerate() {
                card +=
                    &format!("launch --rwgt_name=g{i}{j}\n set ymt {ymt}\n set ymtau {ymtau}\n");
            }
        }
        card += "launch --rwgt_name=only_tau\n set ymtau 3.0\nlaunch --rwgt_name=nothing\n";
        let (_, base, _, plan) = plan("ta+ ta- > t t~ h", &card, joint(&["ymt", "ymtau", "ymb"]));
        let s = &plan.summary()[0];
        assert_eq!(s.exact, 0);
        assert_eq!(s.polynomial.len(), 1);
        let g = &s.polynomial[0];
        assert_eq!(g.params, ["ymt", "ymtau"], "ymb is not a variable here");
        assert!(g.terms >= 4, "{g:?}");
        assert_eq!((g.evaluations, g.hypotheses), (g.terms - 1, 10));
        let spread = check_against_direct("ta+ ta- > t t~ h", 1200.0, &base, &plan, None, 1e-9);
        assert!(spread.1 / spread.0 > 2.0, "{spread:?}");
    }

    /// Ranges that do not reach zero are centred elsewhere, which needs the lower
    /// powers the support alone does not list; the result must not change.
    #[test]
    fn an_off_centre_range_is_closed_downwards() {
        let card = "launch\n set ymt 150\nlaunch\n set ymt 200\nlaunch\n set ymt 260\nlaunch\n set ymt 330\n";
        let (_, base, _, plan) = plan("e+ e- > t t~ h", card, joint(&["ymt"]));
        let g = &plan.summary()[0].polynomial[0];
        assert_eq!((g.terms, g.evaluations), (2, 1));
        check_against_direct("e+ e- > t t~ h", 1000.0, &base, &plan, None, 1e-11);

        let coords = Coordinates {
            active: vec![0, 1],
            center: vec![0.0, 5.0],
            half: vec![1.0, 1.0],
            lo: vec![-1.0, 4.0],
            hi: vec![1.0, 6.0],
        };
        let mut support = Support::empty(2);
        for t in [[2u8, 0u8], [0, 2]] {
            let mut one = Support::constant(2);
            for (i, &e) in t.iter().enumerate() {
                for _ in 0..e {
                    one = one.product(&Support::variable(2, i)).unwrap();
                }
            }
            support = support.union(&one);
        }
        assert_eq!(
            monomial_basis(&support, &coords),
            [vec![0, 0], vec![0, 1], vec![0, 2], vec![2, 0]]
        );
    }

    #[test]
    fn an_explicit_coupling_set_is_enforced() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let sets = sets("e+ e- > mu+ mu-", &model);
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let launches = |text: &str| resolve(&text.parse().unwrap(), &model).unwrap();

        // A launch moving something outside the set.
        assert!(matches!(
            ReweightPlan::new(
                &refs,
                &[],
                &model,
                &base,
                launches("launch\n set ymt 1\n set ymtau 2\n"),
                joint(&["ymt"])
            ),
            Err(ReweightError::OutsideCouplings { param, .. }) if param == "ymtau"
        ));
        // A coupling that is not polynomial in the process.
        assert!(matches!(
            ReweightPlan::new(
                &refs,
                &[],
                &model,
                &base,
                launches("launch\n set MZ 90\n"),
                joint(&["MZ"])
            ),
            Err(ReweightError::NotPolynomial { .. })
        ));
        assert!(matches!(
            resolve_couplings(&model, &["aS".to_string()]),
            Err(ReweightError::BadCoupling { .. })
        ));
        assert!(matches!(
            resolve_couplings(&model, &["nosuch".to_string()]),
            Err(ReweightError::BadCoupling { .. })
        ));
    }

    /// A hypothesis that switches on a coupling the card leaves at zero revives
    /// contributions the card's own pruning would drop: the plan must prune at a
    /// generic point, not at the card. At `ymt = 0` every diagram of
    /// `e+ e- > t t~ h` radiating the Higgs off the top is exactly zero, and the
    /// zero-amplitude pass removes them.
    #[test]
    fn pruning_keeps_what_a_hypothesis_revives() {
        let model = sm_model(SMRestrict::Default);
        let mut base = EvaluatedModel::from_model(model.clone());
        base.recompute("ymt", 0.0.into()).unwrap();
        let sets = sets("e+ e- > t t~ h", &model);
        let launches = resolve(&YMT_SCAN.parse().unwrap(), &model).unwrap();
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let plan = ReweightPlan::new(
            &refs,
            &[],
            &model,
            &base,
            launches,
            ReweightOptions::default(),
        )
        .unwrap();
        check_against_direct("e+ e- > t t~ h", 1000.0, &base, &plan, None, 1e-10);

        // The check is load-bearing: pruned at the card, the amplitude has lost the
        // Yukawa diagrams and no longer moves with `ymt`.
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let mut at_card = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        at_card.prune_zero_helicities(&base);
        let (before, after) = at_card.zeroamp_node_reduction();
        assert!(after < before, "the card's pruning removed nothing");
        let mut point = base.clone();
        point.recompute("ymt", 173.0.into()).unwrap();
        let p = &points(&eval, &base, 1000.0)[0];
        let pruned = BoundAmplitude::<f64>::bind(&at_card, &point);
        let mut scratch = pruned.scratch_space();
        let lost = pruned.eval_m2(p, &mut scratch);
        let full = BoundAmplitude::<f64>::bind(&eval, &point).eval_m2(p, &mut scratch);
        assert!(
            (lost - full).abs() > 1e-3 * full,
            "pruning at the card kept the Yukawa diagrams: {lost} vs {full}"
        );
    }

    /// A `$` veto reaches the plan only through `forbidden_onshell`, and a
    /// vetoed process is refused; the same sets with no veto plan as usual.
    #[test]
    fn a_process_with_an_onshell_veto_is_refused() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let card =
            parse_proc_card("generate e+ e- > mu+ mu- $ z", &ParsingOptions::default()).unwrap();
        let forbidden = crate::diagrams::forbidden_onshell_lists(&card, &model)
            .unwrap()
            .ids();
        assert_eq!(forbidden, [23]);
        let sets: Vec<DiagramSet> = generate_from_proc_card(&card, &model)
            .unwrap()
            .into_iter()
            .filter(|s| !s.diagrams.is_empty())
            .collect();
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let launches = || resolve(&"launch\n set MZ 90\n".parse().unwrap(), &model).unwrap();

        match ReweightPlan::new(
            &refs,
            &forbidden,
            &model,
            &base,
            launches(),
            ReweightOptions::default(),
        ) {
            Err(ReweightError::ForbiddenSChannel { ids }) => assert_eq!(ids, [23]),
            other => panic!("expected the veto to be refused, got {:?}", other.err()),
        }
        assert!(ReweightPlan::new(
            &refs,
            &[],
            &model,
            &base,
            launches(),
            ReweightOptions::default()
        )
        .is_ok());
    }

    #[test]
    fn a_hypothesis_moving_an_external_mass_is_refused() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let sets = sets("e+ e- > t t~", &model);
        let launches = resolve(&"launch\n set MT 170\n".parse().unwrap(), &model).unwrap();
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        assert!(matches!(
            ReweightPlan::new(
                &refs,
                &[],
                &model,
                &base,
                launches,
                ReweightOptions::default()
            ),
            Err(ReweightError::ExternalMass { .. })
        ));
    }

    /// The per-event strong coupling moves every node amplitude together, and the
    /// ratio is the one at that coupling.
    #[test]
    fn ratios_are_taken_at_the_events_strong_coupling() {
        let card = "launch\n set ymt 0\nlaunch\n set ymt 120\nlaunch\n set ymt 250\nlaunch\n set ymt 300\n";
        let (_, base, _, plan) = plan("g g > t t~ h", card, ReweightOptions::default());
        assert_eq!(plan.summary()[0].polynomial.len(), 1);
        check_against_direct("g g > t t~ h", 900.0, &base, &plan, Some(0.09), 1e-10);
    }

    fn per_event(options: ReweightOptions) -> ReweightOptions {
        ReweightOptions {
            helicity: HelicityRatio::Event,
            ..options
        }
    }

    /// Per helicity combination of `combos`, `|M|²` at the card's parameters and
    /// at the hypothesis's, from an unpruned amplitude bound afresh at each
    /// ([`fresh`]): the oracle the per-event-helicity path answers to.
    fn direct_per_helicity(
        set: &DiagramSet,
        at: &EvaluatedModel,
        launch: &Launch,
        momenta: &[V],
        combos: &[Vec<i32>],
    ) -> Vec<(f64, f64)> {
        let eval = AmplitudeEvaluator::compile(set, at.model()).unwrap();
        let card = fresh(at, &[]);
        let point = fresh(at, &launch.values);
        let m2 = |model: &EvaluatedModel| {
            let bound = BoundAmplitude::<f64>::bind(&eval, model);
            let mut scratch = bound.scratch_space();
            let mut hel = vec![0.0; eval.helicities().len()];
            bound.eval_hel_m2(momenta, &mut scratch, &mut hel);
            hel
        };
        let (old, new) = (m2(&card), m2(&point));
        combos
            .iter()
            .map(|h| {
                let c = eval
                    .helicities()
                    .iter()
                    .position(|g| g == h)
                    .expect("a pruned combination is one of the unpruned ones");
                (old[c], new[c])
            })
            .collect()
    }

    /// Every hypothesis's per-event-helicity ratio, in every combination the plan
    /// carries, at every point, against [`direct_per_helicity`] to `tol` relative
    /// to the larger of the ratio and one; and the card-weighted mean of the
    /// combinations' ratios against the summed plan's ratio, the identity that
    /// makes the per-event ratio unbiased for the cross section. Returns the
    /// largest relative distance of a combination's ratio from the summed one.
    fn check_per_helicity(
        process: &str,
        sqrt_s: f64,
        card: &str,
        options: ReweightOptions,
        alpha_s: Option<f64>,
        tol: f64,
    ) -> f64 {
        let (_, base, sets, summed) = plan(process, card, options.clone());
        let (_, _, _, event) = plan(process, card, per_event(options));
        assert_eq!(event.helicity(), HelicityRatio::Event);
        let set = &sets[0];
        let mut at = base.clone();
        if let Some(a) = alpha_s {
            at.set_alpha_s(a).unwrap();
        }
        let combos = event.subs[0].evaluator.helicities().to_vec();
        let eval = AmplitudeEvaluator::compile(set, base.model()).unwrap();
        let (mut rs, mut re) = (summed.bind(), event.bind());
        let (mut whole, mut one) = (Vec::new(), Vec::new());
        let mut uneven = 0.0f64;
        for p in points(&eval, &base, sqrt_s).iter().take(3) {
            let m0 = rs.ratios(0, p, alpha_s, None, None, &mut whole).unwrap().m2;
            let direct: Vec<Vec<(f64, f64)>> = event
                .launches()
                .iter()
                .map(|l| direct_per_helicity(set, &at, l, p, &combos))
                .collect();
            let mut mean = vec![0.0; whole.len()];
            let mut card_sum = 0.0;
            for (c, combo) in combos.iter().enumerate() {
                let card_m2 = direct[0][c].0;
                if !(card_m2 > 0.0) {
                    continue;
                }
                let at_card = re
                    .ratios(0, p, alpha_s, Some(combo), None, &mut one)
                    .unwrap();
                assert!(
                    (at_card.m2 - m0).abs() <= 1e-12 * m0,
                    "{process}: the card-point |M|^2 is the summed one"
                );
                let in_combo = at_card.helicity_m2.expect("the combination's |M|^2");
                assert!(
                    (in_combo - card_m2).abs() <= 1e-12 * card_m2,
                    "{process} {combo:?}: {in_combo} vs {card_m2}"
                );
                card_sum += card_m2;
                for (h, &got) in one.iter().enumerate() {
                    let (old, new) = direct[h][c];
                    let want = new / old;
                    assert!(
                        (got - want).abs() <= tol * want.abs().max(1.0),
                        "{process} {} {combo:?}: {got} vs {want}",
                        event.launches()[h].id
                    );
                    mean[h] += card_m2 * got;
                    uneven = uneven.max((got / whole[h] - 1.0).abs());
                }
            }
            for (h, (&m, &w)) in mean.iter().zip(&whole).enumerate() {
                assert!(
                    (m / card_sum - w).abs() <= tol * w.abs().max(1.0),
                    "{process} {}: card-weighted mean {} against the summed {w}",
                    event.launches()[h].id,
                    m / card_sum
                );
            }
        }
        uneven
    }

    /// The per-event-helicity ratio on the polynomial path, the exact path and a
    /// two-flow process at the event's strong coupling, combination by
    /// combination. `e+ e- > t t~ h` moves its combinations unevenly (the Yukawa
    /// diagrams against Higgsstrahlung), so a summed ratio in its place fails;
    /// `g g > t t~ h` is `ymt` times one amplitude, so its combinations move
    /// together and it checks the colour contraction restricted to one
    /// combination, which the uneven case alone could not tell from a
    /// contraction over the wrong combination's flows only through the values.
    #[test]
    fn per_event_helicity_ratios_reproduce_direct_evaluation() {
        let uneven = check_per_helicity(
            "e+ e- > t t~ h",
            1000.0,
            YMT_SCAN,
            ReweightOptions::default(),
            None,
            1e-10,
        );
        assert!(uneven > 0.1, "the combinations move together: {uneven}");
        let exact = ReweightOptions {
            exact: true,
            ..ReweightOptions::default()
        };
        let uneven = check_per_helicity("e+ e- > t t~ h", 1000.0, YMT_SCAN, exact, None, 1e-10);
        assert!(uneven > 0.1, "the combinations move together: {uneven}");
        let card = "launch\n set ymt 0\nlaunch\n set ymt 120\nlaunch\n set ymt 250\n";
        let options = ReweightOptions::default();
        check_per_helicity("g g > t t~ h", 900.0, card, options, Some(0.09), 1e-10);
        // A hypothesis moving the Z mass, a propagator pole: exact, and uneven
        // between the left- and right-handed couplings.
        let uneven = check_per_helicity(
            "e+ e- > mu+ mu-",
            120.0,
            "launch\n set MZ 89.0\nlaunch\n set aEWM1 120\n",
            ReweightOptions::default(),
            None,
            1e-10,
        );
        assert!(uneven > 0.01, "the combinations move together: {uneven}");
    }

    /// An event with no helicity, a helicity the amplitude does not carry, or
    /// one the card's `|M|²` vanishes in is refused by name; the summed ratio
    /// reads none of them.
    #[test]
    fn per_event_helicity_refusals_are_named() {
        let card = "launch\n set MZ 89.0\n";
        let (model, base, sets, event) =
            plan("e+ e- > mu+ mu-", card, per_event(Default::default()));
        let mut rw = event.bind();
        let mut out = Vec::new();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let p = &points(&eval, &base, 120.0)[0];
        let good = event.subs[0].evaluator.helicities()[0].clone();
        assert!(rw.ratios(0, p, None, Some(&good), None, &mut out).is_ok());
        assert_eq!(
            rw.ratios(0, p, None, None, None, &mut out),
            Err(HelicityRefusal::Unrecorded)
        );
        let mut unknown = good.clone();
        unknown[2] = 9;
        assert_eq!(
            rw.ratios(0, p, None, Some(&unknown), None, &mut out),
            Err(HelicityRefusal::Unrecorded)
        );
        unknown[2] = 3;
        assert!(matches!(
            rw.ratios(0, p, None, Some(&unknown), None, &mut out),
            Err(HelicityRefusal::Unknown { .. })
        ));
        assert!(matches!(
            rw.ratios(0, p, None, Some(&good[..3]), None, &mut out),
            Err(HelicityRefusal::Unknown { .. })
        ));

        // Along the beam axis, angular momentum about it forbids the
        // combinations whose spins along z do not add up: exactly zero there.
        let e = 60.0;
        let forward = vec![
            V::new(e, 0.0, 0.0, e),
            V::new(e, 0.0, 0.0, -e),
            V::new(e, 0.0, 0.0, e),
            V::new(e, 0.0, 0.0, -e),
        ];
        let bound = BoundAmplitude::<f64>::bind(&event.subs[0].evaluator, &base);
        let mut scratch = bound.scratch_space();
        let combos = event.subs[0].evaluator.helicities();
        let mut hel = vec![0.0; combos.len()];
        bound.eval_hel_m2(&forward, &mut scratch, &mut hel);
        let zero = hel
            .iter()
            .position(|&m| m == 0.0)
            .expect("a forbidden combination");
        let allowed = hel.iter().position(|&m| m > 0.0).expect("an allowed one");
        assert!(rw
            .ratios(0, &forward, None, Some(&combos[allowed]), None, &mut out)
            .is_ok());
        assert!(matches!(
            rw.ratios(0, &forward, None, Some(&combos[zero]), None, &mut out),
            Err(HelicityRefusal::ZeroAtCard { value, .. }) if value == 0.0
        ));
        // The summed path reads no helicity at all.
        let (_, _, _, summed) = plan("e+ e- > mu+ mu-", card, ReweightOptions::default());
        let mut rw = summed.bind();
        assert!(rw.ratios(0, &forward, None, None, None, &mut out).is_ok());
    }

    /// The subprocesses the per-event-helicity ratio cannot serve are refused
    /// when the plan is made, each by name, and the summed ratio serves them.
    #[test]
    fn per_event_helicity_refuses_what_it_cannot_serve() {
        let model = sm_model(SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let new = |process: &str, card: &str, helicity| {
            let sets = sets(process, &model);
            let refs: Vec<&DiagramSet> = sets.iter().collect();
            let launches = resolve(&card.parse().unwrap(), &model).unwrap();
            let options = ReweightOptions {
                helicity,
                ..ReweightOptions::default()
            };
            ReweightPlan::new(&refs, &[], &model, &base, launches, options).map(|_| ())
        };
        let (summed, event) = (HelicityRatio::Summed, HelicityRatio::Event);
        for (process, refused) in [
            ("e+ e- > z{0} h", "HelicityPolarized"),
            ("u u~ > u u~ QCD^2==2", "HelicitySigned"),
            ("e+ e- > z", "HelicityUnchecked"),
        ] {
            let card = "launch\n set aEWM1 130\n";
            let got = new(process, card, event);
            assert!(format!("{got:?}").contains(refused), "{process}: {got:?}");
            assert!(new(process, card, summed).is_ok(), "{process}");
        }

        // `cHtbRe` couples the W to a right-handed b, which the Standard Model's
        // left-handed current never produces: at a card with every Wilson
        // coefficient and the b mass at zero, the b~'s other helicity is reached
        // only under the hypothesis, and no event at the card's point is drawn
        // there. The top dipole flips the top's chirality and keeps the b's.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
        let smeft = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
        let mut base = EvaluatedModel::from_model(smeft.clone());
        for p in &smeft.params.externals {
            let is_smeft = matches!(&p.nature, crate::ufo::parameters::ParamNature::External { lha_block, .. }
                if lha_block.eq_ignore_ascii_case("SMEFT"));
            if is_smeft && !smeft.params.zeros.contains(&p.name) {
                move_parameter(&mut base, &p.name, 0.0);
            }
        }
        for name in ["MB", "ymb"] {
            move_parameter(&mut base, name, 0.0);
        }
        let sets = sets("u d~ > t b~ NP<=1", &smeft);
        let refs: Vec<&DiagramSet> = sets.iter().collect();
        let plan_for = |card: &str, helicity| {
            let launches = resolve(&card.parse().unwrap(), &smeft).unwrap();
            let options = ReweightOptions {
                helicity,
                ..ReweightOptions::default()
            };
            ReweightPlan::new(&refs, &[], &smeft, &base, launches, options).map(|_| ())
        };
        let revived = plan_for("launch\n set ctWRe 1\nlaunch\n set cHtbRe 1\n", event);
        assert!(
            matches!(&revived, Err(ReweightError::HelicityRevived { launch, .. }) if launch == "rwgt_2"),
            "{revived:?}"
        );
        assert!(plan_for("launch\n set ctWRe 1\n", event).is_ok());
        assert!(plan_for("launch\n set cHtbRe 1\n", summed).is_ok());
    }

    /// Every refusal of the per-event-helicity ratio names both ways back to the
    /// helicity-summed one: a card without `change helicity` reaches the ratio
    /// by default, and that card ran before the ratio existed.
    #[test]
    fn every_per_event_helicity_refusal_names_both_remedies() {
        let process = || "u d~ > t b~".to_string();
        let texts = [
            ReweightError::HelicityPolarized { process: process() }.to_string(),
            ReweightError::HelicitySigned { process: process() }.to_string(),
            ReweightError::HelicityUnchecked { process: process() }.to_string(),
            ReweightError::HelicityRevived {
                launch: "a".into(),
                process: process(),
                helicity: vec![1, -1],
            }
            .to_string(),
            HelicityRefusal::Unrecorded.to_string(),
            HelicityRefusal::Unknown {
                helicity: vec![1, -1],
            }
            .to_string(),
            HelicityRefusal::ZeroAtCard {
                helicity: vec![1, -1],
                value: 0.0,
            }
            .to_string(),
        ];
        for text in texts {
            assert!(
                text.contains("`change helicity False`")
                    && text.contains("`--reweight-helicity summed`"),
                "{text}"
            );
        }
    }
}

#[cfg(test)]
#[path = "pairing_tests.rs"]
mod pairing_tests;
