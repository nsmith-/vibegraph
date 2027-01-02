//! Decay chains and `$` lists against MadGraph standalone output, per diagram and
//! per helicity.
//!
//! Each table under `validation/madgraph/chain_jamps/` (written by
//! `validation/madgraph/gen_chain_jamps.py`) holds the process lines of a card, and
//! per subprocess MadGraph's `AMP()`, `JAMP()` and |M|² at points that put a
//! stitched line on and off its pole and a vetoed one in and out of its window, with
//! the propagators of every `AMP()` and which of them MadGraph stitched and vetoed.
//! This side enumerates the same card through the production path, keeps MadGraph's
//! one pairing of identical particles ([`DecayPairing::Single`]), applies the card's
//! `$` list as `subprocess_vetoes` builds it, and compares:
//!
//! * each diagram, compiled alone with its own veto, with `G · c_kf · AMP_k` in every
//!   colour flow `f`, one complex constant `G` of modulus one per subprocess;
//! * the whole vetoed amplitude with `G · JAMP(f)`, and its square, through the colour
//!   matrix, with |M|²;
//! * with identical particles across the decays, the amplitude over every pairing
//!   ([`DecayPairing::All`]) with the signed sum of MadGraph's at the permuted points;
//! * each diagram's forced lines with MadGraph's stitched ones.
//!
//! A diagram is paired with the graph it overlaps best, so nothing about the pairing
//! is assumed, and one with a wrong sign or phase still finds its graph and fails.
//!
//! The two sides' colour flows are matched by the legs their colour lines connect.
//!
//! What it cannot see: a coloured chain with a gluon, which no row has; the phase `G` shared by a whole subprocess; a relative sign in
//! a subprocess of one diagram; an exchange of two diagrams that are proportional
//! with unit ratio at every point; the symmetry factors, the cuts and the phase space.
//!
//! [`ROWS`] says what each card does today. A row that is not [`Today::Enforced`] is
//! informational, and fails as soon as its entry stops being true.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Deserializer};

use crate::diagrams::decay_pairing::{select_pairing, DecayPairing};
use crate::diagrams::diagram::OnShell;
use crate::diagrams::{
    forbidden_onshell_lists, generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions,
};
use crate::hadronic::compile_subprocesses;
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::C;
use crate::onshell::{subprocess_vetoes, OnShellVeto};
use crate::runcard::RunCard;
use crate::ufo::slha::ParamCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::{EvaluatedModel, UFOModel};

type V = LorentzVector<f64>;

/// Largest deviation allowed of an entry from MadGraph's, against the largest entry of
/// its own graph (or of the whole amplitude).
const REL_TOL: f64 = 1e-11;

/// What a card does today.
#[derive(Clone, Copy)]
enum Today {
    /// Every comparison agrees, and must.
    Enforced,
    /// The card is refused, by an error containing this text.
    Refused(&'static str),
    /// No run of the row backs a claim, for this reason. It is measured and printed
    /// where its model is staged, and never passes: a measurement gives it another state.
    Unmeasured(&'static str),
}

/// A core line that could be the decay's resonance with the decay's products.
const AMBIGUOUS: &str = "which of them is on shell is ambiguous";

const ROWS: &[(&str, Today)] = &[
    // Chains that stitch only bosons.
    ("udx_to_wz_w_udx", Today::Enforced),
    ("udx_to_wz_w_ln", Today::Enforced),
    ("dux_to_wz_w_ln", Today::Enforced),
    ("udx_to_w_w_lnz", Today::Enforced),
    ("uux_to_nnz_z_ll", Today::Enforced),
    ("ud_to_dqz_dq_ud", Today::Enforced),
    ("uxdx_to_dqz_dq_uxdx", Today::Enforced),
    ("uux_to_ww_w_ln_w_ln", Today::Enforced),
    ("uux_to_zz_z_nn", Today::Enforced),
    // Chains that stitch a fermion.
    ("udx_to_lm_m_lw", Today::Enforced),
    ("udx_to_lm_m_lxw", Today::Enforced),
    ("udx_to_kn_k_lz", Today::Enforced),
    ("ud_to_ub_b_dz", Today::Enforced),
    ("udx_to_lmz_m_lw", Today::Enforced),
    ("udx_to_lmz_m_lxw", Today::Enforced),
    ("udx_to_klw_k_lz", Today::Enforced),
    ("ud_to_ub_b_uxud", Today::Enforced),
    ("udx_to_kmz_k_lz_m_lw", Today::Enforced),
    ("udx_to_kmz_k_lz_m_lxw", Today::Enforced),
    ("udx_to_lm_m_lw_w_ln", Today::Enforced),
    ("uux_to_nn_n_lw", Today::Enforced),
    // Chains with more than one colour flow, through epsilon tensors and sextets.
    ("uu_to_xx_x_uz_color", Today::Enforced),
    ("uxux_to_xxxx_xx_uxz_color", Today::Enforced),
    ("ud_to_d3z_d3_ud_color", Today::Enforced),
    ("uxdx_to_d3z_d3_uxdx_color", Today::Enforced),
    ("ud_to_d6z_d6_ud_color", Today::Enforced),
    ("ud_to_ub_b_dz_color", Today::Enforced),
    ("ud_to_ub_b_uxud_color", Today::Enforced),
    ("uux_to_bbx_b_dz_bx_dxz_color", Today::Enforced),
    ("uux_to_bbx_b_lld_bx_dxz_color", Today::Enforced),
    // Two or more pairs of epsilon tensors.
    ("ddx_to_bdx_b_uxd3_d3_ud_color", Today::Enforced),
    ("ddx_to_bbx_b_uxd3_d3_ud_bx_dxz_color", Today::Enforced),
    ("ddx_to_bbx_both_d3_color", Today::Enforced),
    ("uux_to_bbx_both_d3_color", Today::Enforced),
    ("uux_to_d3d3x_color", Today::Enforced),
    // `$` lists.
    ("ee_to_zh_h_eetata", Today::Enforced),
    ("ee_to_zh_h_eemumu_vetoz", Today::Enforced),
    ("ee_to_zh_h_eetata_vetoz", Today::Enforced),
    ("ee_to_mumuh_h_eetata_vetoz", Today::Enforced),
    ("udx_to_lm_m_lln_vetow", Today::Enforced),
    ("udx_to_w_w_lm_m_lln_vetow", Today::Enforced),
    ("ee_to_mumuh_vetoz_h_eetata", Today::Enforced),
    ("ee_to_llz_vetoes_per_line", Today::Enforced),
    ("mpvm_to_zepve_vetow_z_ee", Today::Enforced),
    ("ee_to_zmumu_vetoz_z_mumu", Today::Refused(AMBIGUOUS)),
    ("ee_to_ztata_vetoz_z_mumu", Today::Enforced),
];

/// Why the rows of [`EXTERNAL_ROWS`] have no state of their own yet.
const MODEL_ABSENT: &str =
    "the model is not in the repository, and the chains are no longer refused";

/// Rows on a model that carries no licence and so is not in the repository. Their
/// tables are, and name the archive the model comes from.
const EXTERNAL_ROWS: &[(&str, Today)] = &[
    ("hnl_udx_to_w_w_tan", Today::Unmeasured(MODEL_ABSENT)),
    ("hnl_udx_to_wg_w_tan", Today::Unmeasured(MODEL_ABSENT)),
];

#[derive(Deserialize)]
struct Table {
    lines: Vec<String>,
    ufo: Option<String>,
    external_ufo: Option<ExternalUfo>,
    bwcutoff: f64,
    param_card: Vec<String>,
    subprocesses: Vec<Sub>,
}

#[derive(Deserialize)]
struct ExternalUfo {
    name: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct Sub {
    process: String,
    pdgs_in: Vec<i64>,
    pdgs_out: Vec<i64>,
    graphs: Vec<Graph>,
    helicities: Vec<Vec<i32>>,
    exchanges: Vec<Exchange>,
    points: Vec<Point>,
}

#[derive(Deserialize)]
struct Graph {
    /// On each `JAMP()`; a table of one flow writes the one number.
    #[serde(alias = "jamp_coefficient", deserialize_with = "one_or_per_flow")]
    jamp_coefficients: Vec<f64>,
    propagators: Vec<Propagator>,
}

#[derive(Deserialize)]
struct Propagator {
    /// External legs on the side away from the first beam, 0-based.
    legs: Vec<usize>,
    stitched: bool,
    vetoed: bool,
}

#[derive(Deserialize)]
struct Exchange {
    permutation: Vec<usize>,
    sign: f64,
}

#[derive(Deserialize)]
struct Point {
    momenta: Vec<[f64; 4]>,
    m2: Vec<f64>,
    /// Per helicity, every `JAMP()`; a table of one flow writes the one value.
    #[serde(alias = "jamp", deserialize_with = "one_or_per_flow_each")]
    jamps: Vec<Vec<[f64; 2]>>,
    amps: Vec<Vec<[f64; 2]>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOr<T> {
    PerFlow(Vec<T>),
    One(T),
}

impl<T> OneOr<T> {
    fn per_flow(self) -> Vec<T> {
        match self {
            OneOr::PerFlow(all) => all,
            OneOr::One(one) => vec![one],
        }
    }
}

fn one_or_per_flow<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
    OneOr::deserialize(d).map(OneOr::per_flow)
}

fn one_or_per_flow_each<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<[f64; 2]>>, D::Error> {
    let each: Vec<OneOr<[f64; 2]>> = Vec::deserialize(d)?;
    Ok(each.into_iter().map(OneOr::per_flow).collect())
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read_table(key: &str) -> Table {
    let path = repo().join(format!("validation/madgraph/chain_jamps/{key}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn table_model(table: &Table) -> Arc<UFOModel> {
    let dir = match (&table.ufo, &table.external_ufo) {
        (Some(dir), _) => repo().join(dir),
        (None, Some(model)) => {
            let dir = repo()
                .join("validation/madgraph/output/models")
                .join(&model.name);
            assert!(
                dir.is_dir(),
                "{} is missing: unpack the *.py files of {} (sha256 {}) there",
                dir.display(),
                model.url,
                model.sha256
            );
            dir
        }
        (None, None) => return sm_model(SMRestrict::Default),
    };
    UFOModel::load(&dir, None).expect("the table's model loads")
}

/// An amplitude with its `$` veto, as the integrands evaluate it at a point.
struct Vetoed {
    eval: AmplitudeEvaluator,
    veto: Option<OnShellVeto>,
}

/// A colour flow by what its lines join: each leg's `(colour, anticolour)` labels,
/// renumbered in the order the legs meet them.
type Flow = Vec<[usize; 2]>;

fn flow_of(tags: impl Iterator<Item = [u32; 2]>) -> Flow {
    let mut seen: Vec<u32> = Vec::new();
    let mut number = |label: u32| {
        if label == 0 {
            return 0;
        }
        let at = seen.iter().position(|&s| s == label).unwrap_or(seen.len());
        if at == seen.len() {
            seen.push(label);
        }
        at + 1
    };
    tags.map(|[c, a]| [number(c), number(a)]).collect()
}

fn flows_of(eval: &AmplitudeEvaluator) -> Vec<Flow> {
    let tags = eval.color_flow_tags();
    let flows: Vec<Flow> = (0..eval.n_flows())
        .map(|f| flow_of(tags.flow(f).iter().copied()))
        .collect();
    assert!(
        flows
            .iter()
            .enumerate()
            .all(|(i, f)| !flows[..i].contains(f)),
        "two flows that join the same legs"
    );
    flows
}

impl Vetoed {
    /// Per helicity, the amplitude in each flow of `basis`.
    fn at(
        &self,
        evaluated: &EvaluatedModel,
        p: &[V],
        helicities: &[Vec<i32>],
        basis: &[Flow],
    ) -> Vec<C<f64>> {
        let zero = C::new(0.0, 0.0);
        let pattern = self.veto.as_ref().map_or(0, |v| v.pattern(p));
        let eval = match (&self.veto, pattern) {
            (Some(veto), 1..) => veto.amplitude(pattern).map(|(eval, _)| eval),
            _ => Some(&self.eval),
        };
        let Some(eval) = eval else {
            return vec![zero; helicities.len() * basis.len()];
        };
        let own = flows_of(eval);
        assert!(own.iter().all(|f| basis.contains(f)), "a flow not in basis");
        let from: Vec<Option<usize>> = basis
            .iter()
            .map(|f| own.iter().position(|o| o == f))
            .collect();
        let bound = BoundAmplitude::<f64>::bind(eval, evaluated);
        let mut scratch = bound.scratch_space();
        helicities
            .iter()
            .flat_map(|h| {
                let flows = if own.len() == 1 {
                    vec![bound.eval_amplitude(p, h, &mut scratch)]
                } else {
                    bound.run_flows(p, h, &mut scratch)
                };
                from.iter()
                    .map(move |f| f.map_or(zero, |f| flows[f]))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// One subprocess as production builds it: its diagrams, the amplitude over all of
/// them and each diagram's own, every one with the card's veto.
struct Built {
    set: DiagramSet,
    whole: Vetoed,
    each: Vec<Vetoed>,
}

/// The table's card through the production path, or the text of its refusal.
fn build(
    table: &Table,
    evaluated: &EvaluatedModel,
    pairing: DecayPairing,
) -> Result<Vec<Built>, String> {
    let model = evaluated.model();
    let text: Vec<String> = table
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| format!("{} {l}", if i == 0 { "generate" } else { "add process" }))
        .collect();
    let card =
        parse_proc_card(&text.join("\n"), &ParsingOptions::default()).map_err(|e| e.to_string())?;
    let sets = generate_from_proc_card(&card, model).map_err(|e| e.to_string())?;
    let forbidden = forbidden_onshell_lists(&card, model).map_err(|e| e.to_string())?;
    let run_card = RunCard::default();
    assert_eq!(run_card.float("bwcutoff"), table.bwcutoff);
    // One set at a time: process lines of one card may differ in their final state.
    let vetoed = |sets: &[DiagramSet]| -> Result<Vec<Vetoed>, String> {
        sets.iter()
            .map(std::slice::from_ref)
            .map(|set| {
                let evals =
                    compile_subprocesses(set, model, evaluated).map_err(|e| e.to_string())?;
                let veto = subprocess_vetoes(set, &evals, &forbidden, evaluated, &run_card)
                    .map_err(|e| e.to_string())?
                    .pop()
                    .flatten();
                let eval = evals.into_iter().next().expect("a set with diagrams");
                Ok(Vetoed { eval, veto })
            })
            .collect()
    };
    let sets: Vec<DiagramSet> = select_pairing(sets, pairing)
        .into_iter()
        .filter(|s| !s.diagrams.is_empty())
        .collect();
    let wholes = vetoed(&sets)?;
    sets.into_iter()
        .zip(wholes)
        .map(|(set, whole)| {
            let singles: Vec<DiagramSet> = set
                .diagrams
                .iter()
                .map(|d| DiagramSet {
                    diagrams: vec![d.clone()],
                    ..set.clone()
                })
                .collect();
            let each = vetoed(&singles)?;
            Ok(Built { set, whole, each })
        })
        .collect()
}

fn complex(v: &[f64; 2]) -> C<f64> {
    C::new(v[0], v[1])
}

fn dot(a: &[C<f64>], b: &[C<f64>]) -> C<f64> {
    a.iter().zip(b).map(|(x, y)| x.conj() * y).sum()
}

fn norm(a: &[C<f64>]) -> f64 {
    dot(a, a).re.sqrt()
}

/// The largest `|ours − g · theirs|` over the largest `|theirs|`.
fn deviation(ours: &[C<f64>], theirs: &[C<f64>], g: C<f64>) -> f64 {
    let scale = theirs.iter().map(|x| x.norm()).fold(0.0, f64::max);
    assert!(scale > 0.0, "a graph that vanishes at every banked entry");
    ours.iter()
        .zip(theirs)
        .map(|(a, b)| (a - g * b).norm())
        .fold(0.0, f64::max)
        / scale
}

/// Per diagram, the graph it is paired with: pairs taken from the largest overlap
/// down, overlaps within `1e-9` of each other from the ratio nearest unit modulus, each
/// diagram and each graph once.
fn pair(ours: &[Vec<C<f64>>], theirs: &[Vec<C<f64>>]) -> Vec<usize> {
    let mut candidates: Vec<(i64, f64, usize, usize)> = Vec::new();
    for (d, a) in ours.iter().enumerate() {
        for (k, b) in theirs.iter().enumerate() {
            let (na, nb) = (norm(a), norm(b));
            let overlap = if na * nb > 0.0 {
                dot(a, b).norm() / (na * nb)
            } else {
                0.0
            };
            let off_modulus = if na * nb > 0.0 {
                (na / nb).ln().abs()
            } else {
                f64::MAX
            };
            candidates.push((-(overlap * 1e9).round() as i64, off_modulus, d, k));
        }
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut graph_of = vec![usize::MAX; ours.len()];
    let mut taken = vec![false; theirs.len()];
    for (_, _, d, k) in candidates {
        if graph_of[d] == usize::MAX && !taken[k] {
            graph_of[d] = k;
            taken[k] = true;
        }
    }
    graph_of
}

/// The final-state legs of each forced line, sorted.
fn forced_lines(set: &DiagramSet, diagram: usize) -> Vec<Vec<usize>> {
    let d = &set.diagrams[diagram];
    let mut lines: Vec<Vec<usize>> = d
        .props
        .iter()
        .filter(|p| p.onshell == OnShell::Forced)
        .map(|p| {
            let side: Vec<usize> = (0..p.momentum.len())
                .filter(|&i| p.momentum[i] != 0)
                .collect();
            if side.iter().any(|&i| i < d.n_in) {
                (d.n_in..p.momentum.len())
                    .filter(|i| !side.contains(i))
                    .collect()
            } else {
                side
            }
        })
        .collect();
    lines.sort();
    lines
}

/// Every way `built` disagrees with MadGraph's `sub`, and a line of what was measured.
fn compare(
    sub: &Sub,
    built: &Built,
    every_pairing: &Built,
    evaluated: &EvaluatedModel,
) -> (Vec<String>, String) {
    let mut wrong = Vec::new();
    if built.each.len() != sub.graphs.len() {
        return (
            vec![format!(
                "{} diagrams against MadGraph's {} graphs",
                built.each.len(),
                sub.graphs.len()
            )],
            String::new(),
        );
    }
    let points: Vec<Vec<V>> = sub
        .points
        .iter()
        .map(|p| {
            p.momenta
                .iter()
                .map(|&[e, x, y, z]| V::new(e, x, y, z))
                .collect()
        })
        .collect();
    let basis = flows_of(&built.whole.eval);
    let n_flows = basis.len();
    let theirs_n = sub.points[0].jamps[0].len();
    if n_flows != theirs_n {
        return (
            vec![format!("{n_flows} flows against MadGraph's {theirs_n}")],
            String::new(),
        );
    }
    let over_points = |amplitude: &Vetoed| -> Vec<C<f64>> {
        points
            .iter()
            .flat_map(|p| amplitude.at(evaluated, p, &sub.helicities, &basis))
            .collect()
    };
    let jamp: Vec<C<f64>> = sub
        .points
        .iter()
        .flat_map(|p| p.jamps.iter().flatten().map(complex))
        .collect();
    let whole = over_points(&built.whole);
    let g = dot(&jamp, &whole) / dot(&jamp, &jamp).re;
    if (g.norm() - 1.0).abs() > REL_TOL {
        wrong.push(format!("|G| = {}", g.norm()));
    }
    let worst_whole = deviation(&whole, &jamp, g);
    if worst_whole > REL_TOL {
        wrong.push(format!("the amplitude is off by {worst_whole:.3e}"));
    }
    let m2: Vec<C<f64>> = sub
        .points
        .iter()
        .flat_map(|p| p.m2.iter().map(|&x| C::new(x, 0.0)))
        .collect();
    let cf = built.whole.eval.cf_matrix();
    let weight = |i: usize, j: usize| {
        let c = cf[i * n_flows + j];
        *c.numer() as f64 / *c.denom() as f64
    };
    let ours_m2: Vec<C<f64>> = whole
        .chunks(n_flows)
        .map(|flows| {
            let mut sum = 0.0;
            for i in 0..n_flows {
                for j in 0..n_flows {
                    sum += weight(i, j) * (flows[i].conj() * flows[j]).re;
                }
            }
            C::new(sum, 0.0)
        })
        .collect();
    let worst_m2 = deviation(&ours_m2, &m2, C::new(1.0, 0.0));
    if worst_m2 > REL_TOL {
        wrong.push(format!("|M|² is off by {worst_m2:.3e}"));
    }

    let ours: Vec<Vec<C<f64>>> = built.each.iter().map(over_points).collect();
    let theirs: Vec<Vec<C<f64>>> = sub
        .graphs
        .iter()
        .enumerate()
        .map(|(k, graph)| {
            sub.points
                .iter()
                .flat_map(|p| {
                    p.amps.iter().flat_map(move |a| {
                        graph
                            .jamp_coefficients
                            .iter()
                            .map(move |c| complex(&a[k]) * c)
                    })
                })
                .collect()
        })
        .collect();
    let graph_of = pair(&ours, &theirs);
    let mut worst_graph = 0.0f64;
    for (d, &k) in graph_of.iter().enumerate() {
        let dev = deviation(&ours[d], &theirs[k], g);
        worst_graph = worst_graph.max(dev);
        if dev > REL_TOL {
            let ratio = dot(&theirs[k], &ours[d]) / dot(&theirs[k], &theirs[k]).re / g;
            wrong.push(format!(
                "diagram {d} is off AMP({}) by {dev:.3e}, mean ratio over G {ratio:.6}",
                k + 1
            ));
        }
        let stitched: Vec<Vec<usize>> = sub.graphs[k]
            .propagators
            .iter()
            .filter(|p| p.stitched)
            .map(|p| p.legs.clone())
            .collect();
        let forced = forced_lines(&built.set, d);
        if forced != stitched {
            wrong.push(format!(
                "diagram {d} forces {forced:?}, AMP({}) stitches {stitched:?}",
                k + 1
            ));
        }
    }

    let mut pairings = String::new();
    if !sub.exchanges.is_empty() {
        let n_in = sub.pdgs_in.len();
        let group = 1 + sub.exchanges.len();
        let entry = |h: &[i32]| sub.helicities.iter().position(|x| x == h).unwrap();
        let all = flows_of(&every_pairing.whole.eval);
        // For each flow, the twin's flow that joins the legs the same particles sit on.
        let moved: Vec<Vec<Option<usize>>> = std::iter::once((0..sub.pdgs_out.len()).collect())
            .chain(sub.exchanges.iter().map(|e| e.permutation.clone()))
            .map(|permutation: Vec<usize>| {
                let legs: Vec<usize> = (0..n_in)
                    .chain(permutation.iter().map(|&i| n_in + i))
                    .collect();
                all.iter()
                    .map(|flow| {
                        let twin = legs.iter().map(|&l| flow[l].map(|label| label as u32));
                        let twin = flow_of(twin);
                        basis.iter().position(|f| *f == twin)
                    })
                    .collect()
            })
            .collect();
        let (mut full, mut expected) = (Vec::new(), Vec::new());
        for first in (0..points.len()).step_by(group) {
            full.extend(
                every_pairing
                    .whole
                    .at(evaluated, &points[first], &sub.helicities, &all),
            );
            for (ih, h) in sub.helicities.iter().enumerate() {
                expected.extend((0..all.len()).map(|f| {
                    let value = |point: usize, entry: usize, e: usize| {
                        moved[e][f].map_or(C::new(0.0, 0.0), |f| {
                            complex(&sub.points[point].jamps[entry][f])
                        })
                    };
                    let mut sum = value(first, ih, 0);
                    for (e, exchange) in sub.exchanges.iter().enumerate() {
                        let mut twin = h.clone();
                        for (i, &from) in exchange.permutation.iter().enumerate() {
                            twin[n_in + i] = h[n_in + from];
                        }
                        sum += value(first + 1 + e, entry(&twin), e + 1) * exchange.sign;
                    }
                    sum
                }));
            }
        }
        let worst = deviation(&full, &expected, g);
        if worst > REL_TOL {
            wrong.push(format!(
                "the amplitude over every pairing is off by {worst:.3e}"
            ));
        }
        pairings = format!(", every pairing {worst:.1e}");
    }
    let vetoed = sub
        .graphs
        .iter()
        .flat_map(|g| &g.propagators)
        .filter(|p| p.vetoed)
        .count();
    let measured = format!(
        "{}: {} graphs ({vetoed} vetoed lines), {n_flows} flows, {} points: G {g:.3}, amplitude {worst_whole:.1e}, \
         |M|² {worst_m2:.1e}, worst graph {worst_graph:.1e}{pairings}",
        sub.process,
        sub.graphs.len(),
        points.len(),
    );
    (wrong, measured)
}

/// The comparison of a whole table: its refusal, or what disagrees and what was
/// measured.
fn measure(
    table: &Table,
    evaluated: &EvaluatedModel,
) -> Result<(Vec<String>, Vec<String>), String> {
    let single = build(table, evaluated, DecayPairing::Single)?;
    let all = build(table, evaluated, DecayPairing::All)?;
    let codes = |names: &[String]| -> Vec<i64> {
        let model = evaluated.model();
        names
            .iter()
            .map(|n| model.particle(model.particle_id(n).unwrap()).pdg_code)
            .collect()
    };
    let (mut wrong, mut measured) = (Vec::new(), Vec::new());
    for sub in &table.subprocesses {
        let of = |built: &[Built]| {
            let hits: Vec<usize> = (0..built.len())
                .filter(|&i| {
                    codes(&built[i].set.particles_in) == sub.pdgs_in
                        && codes(&built[i].set.particles_out) == sub.pdgs_out
                })
                .collect();
            assert_eq!(hits.len(), 1, "{}: one subprocess", sub.process);
            hits[0]
        };
        let (w, m) = compare(sub, &single[of(&single)], &all[of(&all)], evaluated);
        wrong.extend(w);
        measured.push(m);
    }
    Ok((wrong, measured))
}

fn evaluated_of(table: &Table) -> EvaluatedModel {
    let card: ParamCard = table.param_card.join("\n").parse().unwrap();
    EvaluatedModel::from_model_card(table_model(table), &card).unwrap()
}

fn check(rows: &[(&str, Today)]) {
    let mut failures = Vec::new();
    for &(key, today) in rows {
        let table = read_table(key);
        // A row that panics fails on its own, without hiding the rows after it.
        let found = std::panic::catch_unwind(|| measure(&table, &evaluated_of(&table)));
        let Ok(found) = found else {
            let why = match today {
                Today::Unmeasured(why) => format!("{key} is unmeasured ({why}), and panicked"),
                Today::Enforced | Today::Refused(_) => format!("{key} panicked"),
            };
            println!("{why}");
            failures.push(why);
            continue;
        };
        match &found {
            Ok((_, measured)) => measured.iter().for_each(|m| println!("{key}: {m}")),
            Err(why) => println!("{key}: refused: {why}"),
        }
        match (today, found) {
            (Today::Unmeasured(why), found) => {
                let now = match found {
                    Ok((wrong, _)) if wrong.is_empty() => "it agrees: mark it Enforced".to_owned(),
                    Ok((wrong, _)) => format!("it disagrees: {}", wrong.join("; ")),
                    Err(refusal) => format!("it is refused: {refusal}"),
                };
                failures.push(format!("{key} was unmeasured ({why}); here {now}"));
            }
            (Today::Enforced, Ok((wrong, _))) => {
                failures.extend(wrong.iter().map(|w| format!("{key}: {w}")));
            }
            (Today::Enforced, Err(why)) => failures.push(format!("{key} is refused: {why}")),
            (Today::Refused(text), Err(why)) if why.contains(text) => {}
            (Today::Refused(text), Err(why)) => failures.push(format!(
                "{key} is refused for another reason than '{text}': {why}"
            )),
            (Today::Refused(_), Ok((wrong, _))) => failures.push(format!(
                "{key} is no longer refused; mark it Enforced ({})",
                if wrong.is_empty() {
                    "it agrees".to_owned()
                } else {
                    format!("once it agrees: {}", wrong.join("; "))
                }
            )),
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn chains_and_vetoes_against_madgraph_per_diagram() {
    check(ROWS);
}

/// The heavy-neutral-lepton cards on the model CMS runs them on.
#[test]
#[ignore = "needs a model the repository cannot carry: see the table's external_ufo"]
fn heavy_neutral_lepton_chains_against_madgraph_per_diagram() {
    check(EXTERNAL_ROWS);
}

/// Every table in the directory has a row, so none is banked and unread.
#[test]
fn every_chain_table_has_a_row() {
    let mut tables: Vec<String> = std::fs::read_dir(repo().join("validation/madgraph/chain_jamps"))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".json").map(str::to_owned)
        })
        .collect();
    tables.sort();
    let mut rows: Vec<String> = ROWS
        .iter()
        .chain(EXTERNAL_ROWS)
        .map(|(k, _)| (*k).to_owned())
        .collect();
    rows.sort();
    assert_eq!(tables, rows);
}
