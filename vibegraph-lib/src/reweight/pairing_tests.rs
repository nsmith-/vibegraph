//! Reweighting under the pairing-weighted `cut_decays = F` exemption: the
//! ratio of the whole event weight `|M|² · F`, held per event against both
//! weights evaluated afresh at each parameter point.

use super::*;
use crate::cuts::ForcedResonances;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::process_external_legs;
use crate::helas::eval::BoundAmplitude;
use crate::phasespace::rambo_massive;
use crate::reweight::card::ReweightCard;
use crate::reweight::poly::PolyAnalysis;
use crate::reweight::resolve;
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use rand::rngs::StdRng;

type V = LorentzVector<f64>;

const CHAIN: &str = "generate g g > z u u~, z > u u~";
/// The jet cuts every pairing's filter applies outside its own decay products.
const RUN_CARD: &str = "F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n";
/// Hypotheses that move the pairings' shares: the `Z` width reshapes each
/// pairing's Breit–Wigner, and `aEWM1` its couplings.
const SHARE_CARD: &str = "\
launch --rwgt_name=wz_up
 set DECAY 23 4.0
launch --rwgt_name=wz_down
 set DECAY 23 1.2
launch --rwgt_name=aew
 set aEWM1 110
";
const SQRT_S: f64 = 500.0;

/// The subprocesses of `card` with diagrams, and the one filter compiled from
/// all of them, as a fixed-beam run compiles it.
fn filtered(card: &str, model: &UFOModel, base: &EvaluatedModel) -> (Vec<DiagramSet>, Cuts) {
    let card = parse_proc_card(card, &ParsingOptions::default()).unwrap();
    let sets: Vec<DiagramSet> = generate_from_proc_card(&card, model)
        .unwrap()
        .into_iter()
        .filter(|s| !s.diagrams.is_empty())
        .collect();
    let eval = AmplitudeEvaluator::compile(&sets[0], model).unwrap();
    let legs = process_external_legs(&eval, model, base);
    let diagrams: Vec<_> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    let rc = RunCard::parse(RUN_CARD).unwrap();
    let cuts = Cuts::compile_with(&rc, &legs, &ForcedResonances::of(&diagrams, base)).unwrap();
    (sets, cuts)
}

fn launches(card: &str, model: &UFOModel) -> Vec<Launch> {
    let card: ReweightCard = card.parse().unwrap();
    resolve(&card, model).unwrap()
}

/// `n` partonic-CM points of `set`'s legs at [`SQRT_S`], beams first.
fn points(eval: &AmplitudeEvaluator, evaluated: &EvaluatedModel, n: usize) -> Vec<Vec<V>> {
    let ext = eval.external_particles();
    let masses: Vec<f64> = ext[2..].iter().map(|&p| evaluated.mass(p)).collect();
    let e = SQRT_S / 2.0;
    let mut rng = StdRng::seed_from_u64(0x9A_1E);
    (0..n)
        .map(|_| {
            let mut p = vec![V::new(e, 0.0, 0.0, e), V::new(e, 0.0, 0.0, -e)];
            p.extend(rambo_massive(SQRT_S, &masses, &mut rng));
            p
        })
        .collect()
}

/// `base` with `moved` applied, evaluated afresh from a parameter card, so no
/// value is carried over from the plan's own propagation.
fn fresh(base: &EvaluatedModel, moved: &[(String, f64)]) -> EvaluatedModel {
    let model = base.model().clone();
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
            .map_or(base.param_values[&p.name].re, |(_, v)| *v);
        card.insert(lha_block, lha_code.clone(), value);
    }
    EvaluatedModel::from_model_card(model, &card).unwrap()
}

/// The event weight `|M|² · F` at `point`'s parameters, from amplitudes
/// compiled unpruned: the whole subprocess, and each pairing's diagrams alone.
struct Weight {
    whole: AmplitudeEvaluator,
    pairings: Vec<AmplitudeEvaluator>,
    bits: Vec<u64>,
}

impl Weight {
    fn new(set: &DiagramSet, cuts: &Cuts, model: &UFOModel, base: &EvaluatedModel) -> Self {
        let PairingSets { bits, sets } = pairing_sets(set, cuts, base).unwrap().unwrap();
        Weight {
            whole: AmplitudeEvaluator::compile(set, model).unwrap(),
            pairings: sets
                .iter()
                .map(|s| AmplitudeEvaluator::compile(s, model).unwrap())
                .collect(),
            bits,
        }
    }

    /// `(|M|², F)` at `momenta` and parameters `point`, for the filters `mask`
    /// holds.
    fn at(&self, point: &EvaluatedModel, momenta: &[V], mask: u64) -> (f64, f64) {
        let m2 = |eval: &AmplitudeEvaluator| {
            let bound = BoundAmplitude::<f64>::bind(eval, point);
            let mut scratch = bound.scratch_space();
            bound.eval_m2(momenta, &mut scratch)
        };
        let per: Vec<f64> = self.pairings.iter().map(m2).collect();
        let total: f64 = per.iter().sum();
        let kept: f64 = per
            .iter()
            .zip(&self.bits)
            .filter(|(_, &b)| mask & b != 0)
            .map(|(m, _)| m)
            .sum();
        (m2(&self.whole), kept / total)
    }
}

/// The points of `pts` some pairing's filter accepts and another rejects,
/// with their masks: the only events whose weight carries a share below one.
fn split_points(pts: Vec<Vec<V>>, cuts: &Cuts, all: u64) -> Vec<(Vec<V>, u64)> {
    pts.into_iter()
        .map(|p| {
            let mask = cuts.pass_pairings(&p);
            (p, mask)
        })
        .filter(|&(_, mask)| mask != 0 && mask & all != all)
        .collect()
}

/// The finest oracle the ratio has: on events whose pairings' filters
/// disagree, `r · W(θ) = W(θ′)` with `W = |M|² · F` evaluated afresh at both
/// points, for every hypothesis, to rounding. The hypotheses move the shares by
/// several per cent, so the `|M|²` ratio alone — the ratio without the share —
/// misses by far more than the tolerance.
///
/// Mutations: dropping the share factor from [`Reweighter::ratios`], or
/// inverting it, fails it.
///
/// Blind to anything both sides share: the pairings' diagram partition
/// ([`pairing_sets`]) and the filters' masks.
#[test]
fn the_ratio_is_the_ratio_of_the_whole_weight() {
    let model = sm_model(SMRestrict::Default);
    let base = EvaluatedModel::from_model(model.clone());
    let (sets, cuts) = filtered(CHAIN, &model, &base);
    assert!(cuts.is_pairing_weighted());
    let set = &sets[0];
    let launches = launches(SHARE_CARD, &model);
    let plan = ReweightPlan::with_cut_filters(
        &[(set, Some(&cuts))],
        &[],
        &model,
        &base,
        launches.clone(),
        ReweightOptions::default(),
    )
    .unwrap();
    let pairings = plan.subs[0].pairings.as_ref().expect("several pairings");
    assert_eq!(pairings.bits.len(), 4);
    assert!(plan.subs[0].groups.is_empty(), "every hypothesis is exact");
    assert_eq!(plan.summary()[0].exact, launches.len());

    let weight = Weight::new(set, &cuts, &model, &base);
    let all: u64 = pairings.bits.iter().fold(0, |a, b| a | b);
    let pts = split_points(points(&plan.subs[0].evaluator, &base, 3000), &cuts, all);
    assert!(pts.len() >= 20, "only {} split events", pts.len());
    let card = fresh(&base, &[]);
    let mut rw = plan.bind();
    let mut out = Vec::new();
    let mut largest_share_move = 0.0f64;
    for (p, mask) in &pts {
        rw.ratios(0, p, None, None, Some(*mask), &mut out).unwrap();
        let (m0, f0) = weight.at(&card, p, *mask);
        assert!(f0 > 0.0 && f0 < 1.0, "a split event's share is {f0}");
        for (launch, &got) in launches.iter().zip(&out) {
            let (m1, f1) = weight.at(&fresh(&base, &launch.values), p, *mask);
            let want = (m1 * f1) / (m0 * f0);
            assert!(
                (got - want).abs() <= 1e-10 * want,
                "{}: ratio {got} against the whole weight's {want} (|M|^2 ratio {})",
                launch.id,
                m1 / m0
            );
            largest_share_move = largest_share_move.max((f1 / f0 - 1.0).abs());
        }
    }
    assert!(
        largest_share_move > 0.02,
        "the hypotheses move the shares by at most {largest_share_move}: the oracle cannot \
         tell the |M|^2 ratio from the whole weight's"
    );
}

/// An event every pairing's filter accepts has `F = 1` at every point: its
/// ratio is the `|M|²` ratio, with no pairing amplitude in it.
#[test]
fn an_event_every_pairing_accepts_takes_the_matrix_element_ratio() {
    let model = sm_model(SMRestrict::Default);
    let base = EvaluatedModel::from_model(model.clone());
    let (sets, cuts) = filtered(CHAIN, &model, &base);
    let set = &sets[0];
    let launches = launches(SHARE_CARD, &model);
    let filtered_plan = ReweightPlan::with_cut_filters(
        &[(set, Some(&cuts))],
        &[],
        &model,
        &base,
        launches.clone(),
        ReweightOptions::default(),
    )
    .unwrap();
    let plain = ReweightPlan::new(
        &[set],
        &[],
        &model,
        &base,
        launches,
        ReweightOptions {
            exact: true,
            ..ReweightOptions::default()
        },
    )
    .unwrap();
    let all: u64 = filtered_plan.subs[0]
        .pairings
        .as_ref()
        .unwrap()
        .bits
        .iter()
        .fold(0, |a, b| a | b);
    let (mut a, mut b) = (filtered_plan.bind(), plain.bind());
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut seen = 0;
    for p in points(&filtered_plan.subs[0].evaluator, &base, 200) {
        if cuts.pass_pairings(&p) & all != all {
            continue;
        }
        seen += 1;
        a.ratios(0, &p, None, None, Some(all), &mut got).unwrap();
        b.ratios(0, &p, None, None, None, &mut want).unwrap();
        assert_eq!(got, want);
    }
    assert!(seen >= 20, "only {seen} events every pairing accepts");
}

/// Under the per-event-helicity ratio, the share factor keeps the weight
/// unbiased: the event's helicity `λ` is drawn with probability
/// `|M_λ(θ)|² / |M(θ)|²`, so at every split point
/// `Σ_λ |M_λ(θ)|² · r_λ · F(θ) = |M(θ′)|² · F(θ′)`, the whole weight at the
/// hypothesis.
///
/// Mutations: dropping the share factor, or inverting it, fails it.
#[test]
fn the_per_event_helicity_ratio_averages_to_the_whole_weight() {
    let model = sm_model(SMRestrict::Default);
    let base = EvaluatedModel::from_model(model.clone());
    let (sets, cuts) = filtered(CHAIN, &model, &base);
    let set = &sets[0];
    let launches = launches(SHARE_CARD, &model);
    let plan = ReweightPlan::with_cut_filters(
        &[(set, Some(&cuts))],
        &[],
        &model,
        &base,
        launches.clone(),
        ReweightOptions {
            helicity: HelicityRatio::Event,
            ..ReweightOptions::default()
        },
    )
    .unwrap();
    let weight = Weight::new(set, &cuts, &model, &base);
    let all: u64 = plan.subs[0]
        .pairings
        .as_ref()
        .unwrap()
        .bits
        .iter()
        .fold(0, |a, b| a | b);
    let combos = plan.subs[0].evaluator.helicities().to_vec();
    let card = fresh(&base, &[]);
    let mut rw = plan.bind();
    let mut out = Vec::new();
    let pts = split_points(points(&plan.subs[0].evaluator, &base, 1500), &cuts, all);
    assert!(pts.len() >= 5, "only {} split events", pts.len());
    for (p, mask) in pts.iter().take(5) {
        let (m0, f0) = weight.at(&card, p, *mask);
        let mut sum = vec![0.0; launches.len()];
        for combo in &combos {
            let point = match rw.ratios(0, p, None, Some(combo), Some(*mask), &mut out) {
                Ok(point) => point,
                Err(HelicityRefusal::ZeroAtCard { .. }) => continue,
                Err(e) => panic!("{e}"),
            };
            let drawn = point.helicity_m2.unwrap();
            for (s, r) in sum.iter_mut().zip(&out) {
                *s += drawn * r * f0;
            }
        }
        for (launch, got) in launches.iter().zip(&sum) {
            let (m1, f1) = weight.at(&fresh(&base, &launch.values), p, *mask);
            let want = m1 * f1;
            assert!(
                (got - want).abs() <= 1e-9 * want,
                "{}: {got} against {want} (card weight {})",
                launch.id,
                m0 * f0
            );
        }
    }
}

/// A subprocess with one pairing under a pairing-weighted filter carries
/// `F = Θ = 1` on every event it writes: it is planned without pairing
/// amplitudes, and its hypotheses keep the polynomial path.
#[test]
fn a_subprocess_with_one_pairing_needs_no_share() {
    let model = sm_model(SMRestrict::Default);
    let base = EvaluatedModel::from_model(model.clone());
    let card = format!("{CHAIN}\nadd process g g > z d d~, z > u u~");
    let (sets, cuts) = filtered(&card, &model, &base);
    assert!(cuts.is_pairing_weighted());
    assert_eq!(sets.len(), 2);
    let filters: Vec<(&DiagramSet, Option<&Cuts>)> =
        sets.iter().map(|s| (s, Some(&cuts))).collect();
    let card = "launch --rwgt_name=aew\n set aEWM1 110\nlaunch --rwgt_name=mt\n set MT 180\n";
    let plan = ReweightPlan::with_cut_filters(
        &filters,
        &[],
        &model,
        &base,
        launches(card, &model),
        ReweightOptions::default(),
    )
    .unwrap();
    let unfiltered = ReweightPlan::new(
        &[&sets[1]],
        &[],
        &model,
        &base,
        launches(card, &model),
        ReweightOptions::default(),
    )
    .unwrap();
    assert!(plan.subs[0].pairings.is_some());
    assert!(plan.subs[1].pairings.is_none());
    assert_eq!(plan.summary()[1], unfiltered.summary()[0]);
    let (mut a, mut b) = (plan.bind(), unfiltered.bind());
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for p in points(&plan.subs[1].evaluator, &base, 4) {
        // No mask: none is read for a subprocess with one pairing.
        a.ratios(1, &p, None, None, None, &mut got).unwrap();
        b.ratios(0, &p, None, None, None, &mut want).unwrap();
        assert_eq!(got, want);
    }
}

/// A pairing whose amplitude vanishes at the card's parameters and not at a
/// hypothesis's is refused: the card's events carry none of its share. Two
/// classes of `e+ e- > t t~ h` stand in for two pairings — the top-Yukawa
/// diagrams and the rest — at a card point with `ymt = 0`, where the first
/// vanishes; at the default `ymt` neither does.
///
/// Mutation: never refusing fails it.
#[test]
fn a_pairing_silent_at_the_card_is_refused() {
    let model = sm_model(SMRestrict::Default);
    let default = EvaluatedModel::from_model(model.clone());
    let silent = fresh(&default, &[("ymt".to_string(), 0.0)]);
    let card = parse_proc_card("generate e+ e- > t t~ h", &ParsingOptions::default()).unwrap();
    let set = generate_from_proc_card(&card, &model)
        .unwrap()
        .into_iter()
        .find(|s| !s.diagrams.is_empty())
        .unwrap();
    let mut analysis = PolyAnalysis::new(&model, &["ymt"]);
    let (yukawa, rest): (Vec<_>, Vec<_>) = set.diagrams.iter().cloned().partition(|d| {
        !analysis
            .amplitude_support(std::slice::from_ref(d))
            .is_some_and(|s| s.is_constant())
    });
    assert!(!yukawa.is_empty() && !rest.is_empty());
    let with = |diagrams: Vec<_>| DiagramSet {
        diagrams,
        ..set.clone()
    };
    let classes = [with(yukawa), with(rest)];
    let launches = launches("launch --rwgt_name=y\n set ymt 150\n", &model);
    let generic = generic_point(&silent, &launches);
    match pairing_plan(
        vec![1, 2],
        &classes,
        &set,
        &model,
        &silent,
        &generic,
        &launches,
    ) {
        Err(ReweightError::PairingRevived { launch, .. }) => assert_eq!(launch, "y"),
        other => panic!("expected the revival refusal, got {:?}", other.map(|_| ())),
    }
    let generic = generic_point(&default, &launches);
    assert!(pairing_plan(
        vec![1, 2],
        &classes,
        &set,
        &model,
        &default,
        &generic,
        &launches
    )
    .is_ok());
}

/// The polynomial path's shares: SMEFTsim, with `cHj1` and `cHu` moving the
/// production `Z u ū` coupling and the decay held at the Standard Model
/// (`NP=0`, as CMS's tt̄ card holds its top decays). Every hypothesis is served
/// by one polynomial jointly in both, each pairing's share from its own node
/// Gram; on split events `r · W(θ) = W(θ′)` against both weights evaluated
/// afresh, as on the exact path.
///
/// Mutation: dropping the polynomial group's share factor fails it.
#[test]
fn the_polynomial_path_takes_the_ratio_of_the_whole_weight() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
    let model = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
    let base = EvaluatedModel::from_model(model.clone());
    let (sets, cuts) = filtered(
        "generate g g > z u u~ QCD<=2 QED<=1 NP<=1, z > u u~ NP=0",
        &model,
        &base,
    );
    assert!(cuts.is_pairing_weighted());
    let set = &sets[0];
    let mut card = String::new();
    for (a, b) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (-2.0, 0.5), (3.0, -3.0)] {
        card += &format!("launch\n set cHj1 {a}\n set cHu {b}\n");
    }
    let launches = launches(&card, &model);
    let names = vec!["cHj1".to_string(), "cHu".to_string()];
    let options = ReweightOptions {
        couplings: Some(crate::reweight::resolve_couplings(&model, &names).unwrap()),
        ..ReweightOptions::default()
    };
    let plan = ReweightPlan::with_cut_filters(
        &[(set, Some(&cuts))],
        &[],
        &model,
        &base,
        launches.clone(),
        options,
    )
    .unwrap();
    let sub = &plan.subs[0];
    assert!(sub.pairings.is_some());
    assert!(sub.exact.is_empty(), "{:?}", plan.summary()[0]);
    assert_eq!(sub.groups.len(), 1);

    let weight = Weight::new(set, &cuts, &model, &base);
    let all: u64 = weight.bits.iter().fold(0, |a, b| a | b);
    let pts = split_points(points(&sub.evaluator, &base, 3000), &cuts, all);
    assert!(pts.len() >= 20, "only {} split events", pts.len());
    let card = fresh(&base, &[]);
    let mut rw = plan.bind();
    let mut out = Vec::new();
    let mut largest_share_move = 0.0f64;
    for (p, mask) in &pts {
        rw.ratios(0, p, None, None, Some(*mask), &mut out).unwrap();
        let (m0, f0) = weight.at(&card, p, *mask);
        for (launch, &got) in launches.iter().zip(&out) {
            let (m1, f1) = weight.at(&fresh(&base, &launch.values), p, *mask);
            let want = (m1 * f1) / (m0 * f0);
            assert!(
                (got - want).abs() <= 1e-9 * want.abs().max(1.0),
                "{}: ratio {got} against the whole weight's {want} (|M|^2 ratio {})",
                launch.id,
                m1 / m0
            );
            largest_share_move = largest_share_move.max((f1 / f0 - 1.0).abs());
        }
    }
    assert!(
        largest_share_move > 0.02,
        "the hypotheses move the shares by at most {largest_share_move}"
    );
}

/// CMS's tt̄ card names its coefficients both ways, `set param_card <name>
/// <value>` and `set <name> <value>`: both resolve to the same change.
#[test]
fn a_named_parameter_resolves_with_and_without_the_param_card_keyword() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
    let model = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
    let card = "launch --rwgt_name=keyword\n set param_card ctGRe 1.5\n set param_card cQj18 -2\n\
                launch --rwgt_name=bare\n set ctGRe 1.5\n set cQj18 -2\n";
    let launches = launches(card, &model);
    assert_eq!(launches[0].values, launches[1].values);
    assert_eq!(launches[0].values.len(), 2);
}
