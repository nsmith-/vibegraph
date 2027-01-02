//! Extended validation: `p p > h j` at leading order by Gauss-Legendre quadrature, with the
//! one-loop amplitudes of this library and the densities of `PDF4LHC15_nnlo_mc`, against
//! MadGraph's cross sections of the same slices
//! (`validation/nlo/loop_induced_sigma_reference.json`) and table 1 of arXiv:2005.07762.
//!
//! The amplitude depends on two invariants, so
//!
//! ```text
//! dσ = Σ x₁f₁ x₂f₂ |M̄|²/(16π ŝ²) 2 p_T dp_T dy_h dy_j
//! ```
//!
//! is smooth in three variables and a few thousand points give a slice of `p_T` to `10⁻⁴`.
//! Nothing of `loop_induced`'s integrand is used: its map, its cuts and its sampler are not
//! here, and `validate_loop_induced` of the command has them and a statistical error.
//! One test puts that integrand on a grid of its own, without the sampler, beside it.
//!
//! The same quadrature of the effective `g g h` vertex, `αs/(3πv)`, stands beside it from
//! closed forms: it checks densities, scales and phase space without a loop.
//!
//! # What this cannot see
//!
//! Which beam the gluon of `g q` came from: at given momentum fractions the angles `θ` and
//! `π - θ` have one transverse momentum, so a cross section in slices of it sums them.
//! `a_higgs_and_a_jet_know_which_beam_the_gluon_came_from` has single points instead.
//! Whatever is in the amplitudes and in MadLoop's model file alike, and the reading of the
//! density set, which the command shares with it.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use serde_json::Value;
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{parse_proc_card, ParsingOptions};
use vibegraph::helas::LorentzVector;
use vibegraph::loop_induced::integrand::InducedIntegrand;
use vibegraph::loop_induced::process::{InducedGroup, InducedProcess};
use vibegraph::oneloop::LoopContent;
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loop_sm::loop_sm;
use vibegraph::ufo::sm::SMRestrict;
use vibegraph::ufo::EvaluatedModel;
use vibegraph::unweight::ChannelIntegrand;

const HIGGS: f64 = 125.0;
const TOP: f64 = 173.2;
const SQRT_S: f64 = 13000.0;
const GEV2_TO_FB: f64 = 0.3893793721e12;
const SET: &str = "PDF4LHC15_nnlo_mc";

/// Thresholds in GeV, and the published leading orders above them in fb as printed: of the
/// top loop and of the effective vertex.
const TABLE: [(f64, &str, &str); 18] = [
    (400.0, "11.9", "32"),
    (450.0, "6.5", "21"),
    (500.0, "3.7", "14.2"),
    (550.0, "2.1", "9.8"),
    (600.0, "1.28", "6.8"),
    (650.0, "0.79", "4.9"),
    (700.0, "0.49", "3.5"),
    (750.0, "0.32", "2.6"),
    (800.0, "0.20", "1.90"),
    (850.0, "0.135", "1.42"),
    (900.0, "0.090", "1.07"),
    (950.0, "0.061", "0.81"),
    (1000.0, "0.041", "0.62"),
    (1050.0, "0.029", "0.47"),
    (1100.0, "0.0199", "0.37"),
    (1150.0, "0.0139", "0.28"),
    (1200.0, "0.0098", "0.22"),
    (1250.0, "0.0070", "0.173"),
];

/// What the published numbers may be off beyond their rounding, for an integration error
/// they do not state. Measured: 0.6% for the top loop and nothing for the effective vertex.
const TABLE_ERROR: f64 = 0.01;

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation")
}

/// Nodes and weights on `[0, 1]`, by Newton's iteration on the Legendre polynomial.
fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let mut z = (PI * (k as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut slope = 0.0;
            for _ in 0..50 {
                let (mut below, mut value) = (1.0, z);
                for l in 2..=n {
                    let l = l as f64;
                    let next = ((2.0 * l - 1.0) * z * value - (l - 1.0) * below) / l;
                    (below, value) = (value, next);
                }
                slope = n as f64 * (z * value - below) / (z * z - 1.0);
                let step = value / slope;
                z -= step;
                if step.abs() < 1e-15 {
                    break;
                }
            }
            (0.5 * (1.0 - z), 1.0 / ((1.0 - z * z) * slope * slope))
        })
        .collect()
}

type Momentum = LorentzVector<f64>;

/// `|M̄|²` of the three amplitudes at a point: two gluons, a gluon of beam 1 with a quark, a
/// quark with a gluon of beam 2, a quark and an antiquark.
trait Squares: Sync {
    /// `momenta` are the two partons', the Higgs's and the jet's in the partons' rest frame.
    fn averaged(&self, momenta: &[Momentum; 4]) -> [f64; 4];
}

struct TopLoop<'a> {
    groups: [&'a InducedGroup; 3],
}

impl Squares for TopLoop<'_> {
    fn averaged(&self, momenta: &[Momentum; 4]) -> [f64; 4] {
        let turned = [momenta[0], momenta[1], turn(momenta[2]), turn(momenta[3])];
        let [gluons, gluon_quark, quarks] = self.groups.map(InducedGroup::amplitude);
        [
            (gluons, momenta),
            (gluon_quark, momenta),
            (gluon_quark, &turned),
            (quarks, momenta),
        ]
        .map(|(amplitude, p)| amplitude.average() * amplitude.squared(p).unwrap())
    }
}

/// By half a turn about the x axis, which exchanges the beams.
fn turn(p: Momentum) -> Momentum {
    Momentum::new(p.e(), p.px(), -p.py(), -p.pz())
}

struct Vertex {
    alpha_s: f64,
    fermi: f64,
}

impl Squares for Vertex {
    fn averaged(&self, [a, b, h, _]: &[Momentum; 4]) -> [f64; 4] {
        let product = |p: &Momentum, q: &Momentum| {
            p.e() * q.e() - p.px() * q.px() - p.py() * q.py() - p.pz() * q.pz()
        };
        let s = 2.0 * product(a, b);
        let t = HIGGS.powi(2) - 2.0 * product(a, h);
        let u = HIGGS.powi(2) - 2.0 * product(b, h);
        let coupling = self.alpha_s / (3.0 * PI);
        let common = 4.0 * PI * self.alpha_s * coupling.powi(2) * 2f64.sqrt() * self.fermi;
        let powers = [s, t, u, HIGGS.powi(2)].map(|x| x.powi(4));
        // A gluon and a quark exchange momentum between the quarks: `u`, or `t`, is negative.
        [
            24.0 * powers.iter().sum::<f64>() / (s * t * u) / 256.0,
            -4.0 * (s * s + u * u) / t / 96.0,
            -4.0 * (s * s + t * t) / u / 96.0,
            4.0 * (t * t + u * u) / s / 36.0,
        ]
        .map(|value| common * value)
    }
}

struct Setup {
    process: InducedProcess,
    pdf: PdfMember,
    alpha_s: AlphaSSource,
}

impl Setup {
    fn load() -> Self {
        let dir = validation().join("pdf").join(SET);
        let set = PdfSet::load(&dir, SET).unwrap_or_else(|e| {
            panic!(
                "cannot load {SET} from {}: {e}\nrun `validation/pdf/fetch.sh {SET}`",
                dir.display()
            )
        });
        let loops = loop_sm(SMRestrict::NoBMass).unwrap();
        let mut model = EvaluatedModel::from_model(loops.model().clone());
        for (name, value) in [("MT", TOP), ("ymt", TOP), ("MH", HIGGS)] {
            model.recompute(name, value.into()).unwrap();
        }
        let read = |name: &str| std::fs::read_to_string(validation().join(name)).unwrap();
        let card = parse_proc_card(
            &read("nlo/hj_top_proc_card.dat"),
            &ParsingOptions::default(),
        )
        .unwrap();
        let content = LoopContent::every_coloured(loops.model());
        let process = InducedProcess::new(&card, &loops, &model, &content).unwrap();
        let run_card = RunCard::parse(&read("nlo/hj_run_card.dat")).unwrap();
        let alpha_s = AlphaSSource::from_run_card(
            &run_card,
            model.alpha_s().unwrap(),
            Some(&set.info.alpha_s),
        )
        .unwrap();
        Self {
            process,
            pdf: set.member(0).unwrap(),
            alpha_s,
        }
    }

    fn top_loop(&self) -> TopLoop<'_> {
        let with = |gluons: usize| {
            let count = |g: &&InducedGroup| {
                let pdg = &g.subprocesses()[0].pdg;
                pdg[..2].iter().filter(|&&p| p == 21).count() == gluons
            };
            self.process.groups().iter().find(count).unwrap()
        };
        TopLoop {
            groups: [with(2), with(1), with(0)],
        }
    }

    fn vertex(&self) -> Vertex {
        let amplitude = self.process.groups()[0].amplitude();
        Vertex {
            alpha_s: self.process.alpha_s(),
            fermi: amplitude.model().param_values["Gf"].re,
        }
    }

    /// The cross section in fb for `low < p_T < high`, from two gluons, from a gluon and a
    /// quark and from a quark and an antiquark, with `n` points in each rapidity.
    fn slice(&self, squares: &dyn Squares, low: f64, high: f64, n: usize) -> [f64; 3] {
        let in_pt = if high / low < 1.5 { 4 } else { 14 };
        let nodes = gauss_legendre(n);
        let (log_low, span) = (low.ln(), (high / low).ln());
        let mut sums = [0.0; 3];
        for (a, weight_pt) in gauss_legendre(in_pt) {
            let pt = (log_low + span * a).exp();
            let m_t = pt.hypot(HIGGS);
            let coupling = (self.alpha_s.eval(m_t) / self.process.alpha_s()).powi(3);
            let largest = ((SQRT_S.powi(2) + HIGGS.powi(2)) / (2.0 * SQRT_S * m_t)).acosh();
            for &(b, weight_h) in &nodes {
                let y_h = largest * (2.0 * b - 1.0);
                let top = ((SQRT_S - m_t * y_h.exp()) / pt).ln();
                let bottom = -((SQRT_S - m_t * (-y_h).exp()) / pt).ln();
                if !(top > bottom) {
                    continue;
                }
                for &(c, weight_j) in &nodes {
                    let y_j = bottom + (top - bottom) * c;
                    let x = [1.0, -1.0].map(|sign: f64| {
                        (m_t * (sign * y_h).exp() + pt * (sign * y_j).exp()) / SQRT_S
                    });
                    let s = x[0] * x[1] * SQRT_S.powi(2);
                    let (half, boost) = (0.5 * s.sqrt(), 0.5 * (x[0] / x[1]).ln());
                    let leg = |m: f64, pt: f64, y: f64| {
                        Momentum::new(m * y.cosh(), pt, 0.0, m * y.sinh())
                    };
                    let momenta = [
                        Momentum::new(half, 0.0, 0.0, half),
                        Momentum::new(half, 0.0, 0.0, -half),
                        leg(m_t, pt, y_h - boost),
                        leg(pt, -pt, y_j - boost),
                    ];
                    let density = x.map(|x| move |pdg: i32| self.pdf.xfx_q2(pdg, x, m_t.powi(2)));
                    let quarks = || (-5..=5).filter(|&q| q != 0);
                    let sea = [0, 1].map(|beam: usize| quarks().map(&density[beam]).sum::<f64>());
                    let gluon = [density[0](21), density[1](21)];
                    let pairs: f64 = quarks().map(|q| density[0](q) * density[1](-q)).sum();
                    let squares = squares.averaged(&momenta);
                    let weight = weight_pt * weight_h * weight_j * coupling / (16.0 * PI * s * s)
                        * (2.0 * pt * pt * span)
                        * (2.0 * largest * (top - bottom))
                        * GEV2_TO_FB;
                    sums[0] += weight * gluon[0] * gluon[1] * squares[0];
                    sums[1] += weight * gluon[0] * sea[1] * squares[1];
                    sums[1] += weight * sea[0] * gluon[1] * squares[2];
                    sums[2] += weight * pairs * squares[3];
                }
            }
        }
        sums
    }

    /// Every slice of the table, the last one without an upper edge.
    fn slices(&self, squares: &dyn Squares, n: usize) -> Vec<[f64; 3]> {
        let end = (SQRT_S.powi(2) - HIGGS.powi(2)) / (2.0 * SQRT_S);
        let next = AtomicUsize::new(0);
        let done = Mutex::new(vec![[0.0; 3]; TABLE.len()]);
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
                scope.spawn(|| loop {
                    // From the last, which is the longest.
                    let taken = next.fetch_add(1, Ordering::Relaxed);
                    let Some(slice) = (TABLE.len() - 1).checked_sub(taken) else {
                        break;
                    };
                    let high = TABLE.get(slice + 1).map_or(end, |line| line.0);
                    let value = self.slice(squares, TABLE[slice].0, high, n);
                    done.lock().unwrap()[slice] = value;
                });
            }
        });
        done.into_inner().unwrap()
    }
}

/// Above each threshold.
fn cumulative(slices: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut sum = [0.0; 3];
    let mut above: Vec<_> = (slices.iter().rev())
        .map(|slice| {
            sum = [0, 1, 2].map(|k| sum[k] + slice[k]);
            sum
        })
        .collect();
    above.reverse();
    above
}

fn total(parts: &[f64; 3]) -> f64 {
    parts.iter().sum()
}

/// Against the column of the table that `printed` picks: how far beyond its rounding.
fn against_the_table(
    above: &[[f64; 3]],
    printed: impl Fn(&(f64, &'static str, &'static str)) -> &'static str,
) -> f64 {
    let mut worst = 0f64;
    for (line, ours) in TABLE.iter().zip(above) {
        let (ours, printed) = (total(ours), printed(line));
        let published: f64 = printed.parse().unwrap();
        let digits = printed.split_once('.').map_or(0, |(_, d)| d.len());
        let rounding = 0.5 * 10f64.powi(-(digits as i32));
        let beyond = ((ours - published).abs() - rounding).max(0.0) / published;
        println!(
            "{:>6} {ours:>9.6} fb, table {printed:>6}, {:.2}% beyond its rounding",
            line.0,
            100.0 * beyond
        );
        worst = worst.max(beyond);
    }
    worst
}

/// The pulls of MadGraph's slices, and of its initial states above the first threshold.
fn against_madgraph(name: &str, slices: &[[f64; 3]]) -> Vec<f64> {
    let path = validation().join("nlo/loop_induced_sigma_reference.json");
    let bank: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let row = (bank["rows"].as_array().unwrap().iter())
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no row {name}"));
    let pull = |what: String, ours: f64, entry: &Value| {
        let number = |key: &str| 1e3 * entry[key].as_f64().unwrap();
        let error = number("error_pb").max(number("seed_spread_error_pb"));
        let pull = (number("sigma_pb") - ours) / error;
        println!(
            "{name} {what}: {ours:.6} fb, MadGraph {:.6} ± {error:.1e}, pull {pull:+.2}",
            number("sigma_pb")
        );
        pull
    };
    for (line, (ours, entry)) in (TABLE.iter())
        .zip((cumulative(slices).iter()).zip(row["above_pt_higgs"].as_array().unwrap()))
    {
        pull(format!("above {}", line.0), total(ours), entry);
    }
    let mut pulls: Vec<f64> = (TABLE.iter())
        .zip(slices.iter().zip(row["slices"].as_array().unwrap()))
        .map(|(line, (ours, entry))| {
            assert_eq!(entry["pt_min_gev"].as_f64(), Some(line.0));
            pull(format!("slice from {}", line.0), total(ours), entry)
        })
        .collect();
    let n = pulls.len() as f64;
    println!(
        "{name}: mean pull of the slices {:+.2} ± {:.2}, χ² {:.1} for {n}",
        pulls.iter().sum::<f64>() / n,
        n.sqrt().recip(),
        pulls.iter().map(|p| p * p).sum::<f64>()
    );
    let first = cumulative(slices)[0];
    for (group, entry) in row["above_pt_higgs"][0]["by_group"].as_object().unwrap() {
        let index = ["gg", "gq", "qq"]
            .iter()
            .position(|g| group.starts_with(g))
            .unwrap();
        pulls.push(pull(format!("{group} above 400"), first[index], entry));
    }
    pulls
}

/// The effective vertex: the published heavy-top column at every threshold, and MadGraph's
/// tree-level runs.
#[test]
#[ignore = "long tier: the PDF4LHC15_nnlo_mc density set"]
fn the_effective_vertex_has_the_published_cross_sections() {
    let setup = Setup::load();
    let vertex = setup.vertex();
    let slices = setup.slices(&vertex, 24);
    for (coarse, fine) in slices.iter().zip(setup.slices(&vertex, 60)) {
        let off = total(coarse) / total(&fine) - 1.0;
        assert!(off.abs() < 3e-4, "{coarse:?} {fine:?}: {off:.1e}");
    }
    assert_eq!(against_the_table(&cumulative(&slices), |line| line.2), 0.0);
    let pulls = against_madgraph("hj_eft", &slices);
    assert!(pulls.iter().all(|p| p.abs() < 4.0), "{pulls:?}");
}

/// The top loop, with 24 points in each rapidity, which the effective vertex shows to be
/// enough.
#[test]
#[ignore = "long tier: a minute and a half of one-loop amplitudes in an optimised build"]
fn the_top_loop_has_the_cross_sections_of_madgraph() {
    let setup = Setup::load();
    let slices = setup.slices(&setup.top_loop(), 24);
    let beyond = against_the_table(&cumulative(&slices), |line| line.1);
    assert!(beyond < TABLE_ERROR, "{beyond}");
    let pulls = against_madgraph("hj_top", &slices);
    assert!(pulls.iter().all(|p| p.abs() < 4.0), "{pulls:?}");
}

/// The integrand of the command, with its map, flux, cuts, scale and sum of subprocesses, on
/// a grid in place of its sampler: in fb above `low`.
fn by_the_map(setup: &Setup, low: f64, n: usize) -> f64 {
    let card = std::fs::read_to_string(validation().join("nlo/hj_run_card.dat")).unwrap();
    let card = card.replace("{25:400}", &format!("{{25:{low}}}"));
    let card = RunCard::parse(&card).unwrap();
    let integrand =
        InducedIntegrand::new(&setup.process, &setup.pdf, &setup.alpha_s, &card).unwrap();
    let nodes = gauss_legendre(n);
    let next = AtomicUsize::new(0);
    let sum = Mutex::new(0.0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                while let Some(&(v, weight_v)) = nodes.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // The range of angles opens as the root of the distance from threshold.
                    let (tau, weight_tau) = (v * v, 2.0 * v * weight_v);
                    let mut part = 0.0;
                    for &(y, weight_y) in &nodes {
                        for &(angle, weight_angle) in &nodes {
                            for channel in 0..integrand.channel_count() {
                                let value = integrand.value_in_channel(channel, &[tau, y, angle]);
                                part += weight_tau * weight_y * weight_angle * value;
                            }
                        }
                    }
                    *sum.lock().unwrap() += part;
                }
            });
        }
    });
    sum.into_inner().unwrap() * GEV2_TO_FB
}

/// The integrand of the command and the laboratory's variables have one cross section above
/// thresholds low, middle and high.
///
/// Catches a wrong map, flux, cut, scale or sum at 5e-4, far below the error of a sampled
/// run, and leaves the sampler alone to explain what such a run has beyond it.
#[test]
#[ignore = "long tier: minutes of one-loop amplitudes in an optimised build"]
fn the_integrand_of_the_command_has_the_same_integral() {
    let setup = Setup::load();
    let above = cumulative(&setup.slices(&setup.top_loop(), 24));
    for slice in [0, 6, 17] {
        let low = TABLE[slice].0;
        let exact = total(&above[slice]);
        let mapped = by_the_map(&setup, low, 24);
        println!(
            "above {low}: {mapped:.6} fb by the map, {exact:.6} in the laboratory: {:+.1e}",
            mapped / exact - 1.0
        );
        assert!((mapped / exact - 1.0).abs() < 5e-4);
    }
}
