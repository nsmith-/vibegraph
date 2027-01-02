//! What the sum is compared with, from the finest to the coarsest:
//!
//! * the poles of every helicity configuration and colour flow, complex, with those the
//!   colour charges, the anomalous dimensions and the coupling's renormalisation give the
//!   bare amplitude;
//! * the insertion operator on the colour-correlated Borns, which shares no code with the
//!   first;
//! * the Ward identity of an external gluon, which no Born enters;
//! * the analytic quark form factor and MadLoop's poles.
//!
//! None sees a finite part except the form factor's, where the missing rational term is a
//! known number. The finite parts are tested in `renormalised`, with the rational terms,
//! which only the loop model has.

use std::path::PathBuf;
use std::sync::LazyLock;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::helas::color::{BoundColorCorrelations, ColorCorrelations};
use crate::nlo::insertion::kernels::Parton;
use crate::nlo::insertion::BornPoint;
use crate::oneloop::diagrams::{enumerate_loops, LoopContent};
use crate::oneloop::testing::{trees, worst_of, WITH_PENTAGONS};
use crate::phasespace::rambo_massive;
use crate::ufo::particles::ParticleId;
use crate::ufo::sm::{sm_model, SMRestrict};

mod renormalised;

type Momentum = LorentzVector<f64>;

static PROCESSES: [&str; 8] = [
    "e+ e- > u u~",
    "u u~ > e+ e-",
    "u u~ > z g",
    "u u~ > g g",
    "u g > u g",
    "g g > g g",
    "u u~ > d d~",
    "u u~ > u u~",
];

/// Massless flavours of the Standard Model under its default restriction: all but `b` and `t`.
const N_F: u32 = 4;

const SQRT_S: f64 = 500.0;

static SM: LazyLock<EvaluatedModel> =
    LazyLock::new(|| EvaluatedModel::from_model(sm_model(SMRestrict::Default)));

/// The bare amplitude by itself.
impl LoopAmplitude {
    /// Prepare every loop diagram of `born` with lines of `content`.
    ///
    /// `model` must be the one `born` was enumerated over. Its values are kept, the
    /// strong coupling among them.
    fn compile(
        born: &DiagramSet,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<Self, LoopAmplitudeRefusal> {
        let loops = enumerate_loops(born, model, content)?;
        LoopAmplitude::of_diagrams(born, model, &loops.diagrams, loops.omitted)
    }

    /// The loop diagrams that were left out.
    fn omitted(&self) -> &Omitted {
        &self.omitted
    }
}

struct Subprocess {
    born: DiagramSet,
    amplitude: LoopAmplitude,
    charges: ColorCorrelations,
    bound_charges: BoundColorCorrelations<f64>,
    /// The power of `αs` in the squared Born.
    n: f64,
}

fn born(process: &str) -> DiagramSet {
    trees(process, SM.model())
}

impl Subprocess {
    fn new(name: &str) -> Self {
        Subprocess::over(&SM, name, &LoopContent::massless_coloured(&SM))
    }

    fn over(model: &EvaluatedModel, name: &str, content: &LoopContent) -> Self {
        let born = trees(name, model.model());
        let amplitude = LoopAmplitude::compile(&born, model, content).unwrap();
        let charges = amplitude.born.color_correlations().unwrap();
        let orders = born.diagrams[0].coupling_orders(model.model());
        Subprocess {
            bound_charges: charges.bind(),
            charges,
            n: orders.get("QCD").copied().unwrap_or(0) as f64,
            amplitude,
            born,
        }
    }

    fn point(&self, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
        let model = &self.amplitude.model;
        let mass = |name: &String| model.mass(model.model().particle_id(name).unwrap());
        let masses: Vec<f64> = self.born.particles_out.iter().map(mass).collect();
        let e = 0.5 * SQRT_S;
        let mut momenta = vec![
            Momentum::new(e, 0.6 * e, 0.0, 0.8 * e),
            Momentum::new(e, -0.6 * e, 0.0, -0.8 * e),
        ];
        momenta.extend(rambo_massive(SQRT_S, &masses, rng));
        momenta
    }

    /// `B` and `B_ik`.
    fn born_squared(&self, momenta: &[Momentum]) -> (f64, Vec<f64>) {
        let bound = BoundAmplitude::<f64>::bind(&self.amplitude.born, &self.amplitude.model);
        let mut correlated = vec![0.0; self.charges.pairs().len()];
        let mut scratch = bound.scratch_space();
        let b = bound.eval_color_correlated_m2(
            &self.bound_charges,
            momenta,
            &mut scratch,
            &mut correlated,
        );
        (b, correlated)
    }
}

/// Every number of a series over one scale.
fn over(series: Laurent, scale: f64) -> [f64; 3] {
    [series.double_pole, series.single_pole, series.finite].map(|c| c.norm() / scale)
}

fn poles(value: LaurentCoefficients) -> [f64; 2] {
    [value.double_pole, value.single_pole]
}

/// The poles the bare one-loop amplitude must have, projected on every Born flow of one
/// helicity configuration, for a squared Born of order `αs^n`. Those of the renormalised
/// amplitude are at `n = 0`.
fn expected_poles(
    s: &Subprocess,
    jamps: &[Complex64],
    momenta: &[Momentum],
    mu2: f64,
    n_f: u32,
    order: f64,
) -> Vec<Laurent> {
    let n = jamps.len();
    let pairs = s.charges.pairs();
    let parton = |leg: usize| {
        if *pairs.casimir(leg).unwrap().denom() == 3 {
            Parton::Quark
        } else {
            Parton::Gluon
        }
    };
    let act = |f: usize, matrix: &[num_rational::Ratio<i64>]| -> Complex64 {
        (0..n)
            .map(|g| {
                let r = matrix[f * n + g];
                jamps[g] * (*r.numer() as f64 / *r.denom() as f64)
            })
            .sum()
    };
    let half = 0.5 * s.amplitude.unit;
    (0..n)
        .map(|f| {
            let mut sum = Laurent::ZERO;
            for (pair, (i, k)) in pairs.iter().enumerate() {
                let charged = act(f, s.charges.matrix(pair));
                let same_side = (i < 2) == (k < 2);
                let dot = momenta[i].e() * momenta[k].e()
                    - momenta[i].px() * momenta[k].px()
                    - momenta[i].py() * momenta[k].py()
                    - momenta[i].pz() * momenta[k].pz();
                let phase = if same_side { PI } else { 0.0 };
                let log = Complex64::new((mu2 / (2.0 * dot)).ln(), phase);
                for leg in [i, k] {
                    let p = parton(leg);
                    sum.double_pole += charged * half;
                    sum.single_pole += charged * half * (log + p.gamma(n_f) / p.casimir());
                }
            }
            let own = act(f, s.amplitude.born.cf_matrix());
            sum.single_pole += own * half * order * Parton::Gluon.gamma(n_f);
            sum
        })
        .collect()
}

/// The largest pole coefficient of a table.
fn pole_size(table: &[Vec<Laurent>]) -> f64 {
    let poles = table.iter().flatten();
    worst_of(poles.flat_map(|p| [p.double_pole.norm(), p.single_pole.norm()]))
}

/// The worst deviation of the loop sum's poles from [`expected_poles`]: see
/// [`worst_deviation`].
fn worst_pole_deviation(s: &Subprocess, momenta: &[Momentum], mu2: f64, n_f: u32) -> f64 {
    let loops = s.amplitude.flow_amplitudes(momenta, mu2).unwrap();
    worst_deviation(s, &loops, momenta, mu2, n_f, s.n)
}

/// The worst deviation of the poles of `amplitudes` from [`expected_poles`], over every flow
/// of every helicity configuration, relative to the largest pole expected of any.
fn worst_deviation(
    s: &Subprocess,
    amplitudes: &FlowAmplitudes,
    momenta: &[Momentum],
    mu2: f64,
    n_f: u32,
    order: f64,
) -> f64 {
    let jamps = s.amplitude.born_flows(momenta);
    let expected: Vec<Vec<Laurent>> = (0..jamps.n_helicities())
        .map(|h| expected_poles(s, jamps.flows(h), momenta, mu2, n_f, order))
        .collect();
    let size = pole_size(&expected);
    let mut worst = 0.0_f64;
    for (h, row) in expected.iter().enumerate() {
        for (&got, &want) in amplitudes.flows(h).iter().zip(row) {
            let [double, single, _] = over(got.value - want, size);
            worst = worst_of([worst, double, single]);
        }
    }
    worst
}

/// The poles of `Σ_colours C_f* A_loop(λ)` for every Born flow `f` and helicity
/// configuration `λ`, as complex numbers, are those of
///
/// ```text
/// αs/(4π) { Σ_{i≠k} T_i·T_k [1/ε² + (ln(μ²/(−s_ik − i0)) + γ_i/T_i²)/ε] + n γ_g/ε } M_0.
/// ```
///
/// This sees a colour structure paired with another one's kinematics, a diagram missing or
/// counted twice, its sign against its Born, and the imaginary parts, which do not survive
/// in the interference; and that configurations whose Born vanishes have no pole.
/// Blind to every finite part, and to a part of the loop amplitude outside the space of
/// the Born's flows.
#[test]
fn every_flow_has_the_poles_of_the_colour_charges() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9001);
    for name in PROCESSES {
        check_poles_of_every_flow(name, &mut rng, 1e-11);
    }
}

/// The same for loops of five propagators, whose diagrams, numerators, colour and
/// reduction meet here.
///
/// Blind as well to what pentagons do to finite parts, which is all that is left of a
/// pentagon once its poles are written as those of boxes.
#[test]
fn every_flow_has_the_poles_of_the_colour_charges_with_pentagons() {
    in_parallel(&WITH_PENTAGONS, |seed, name| {
        let mut rng = ChaCha8Rng::seed_from_u64(0x9010 + seed);
        check_poles_of_every_flow(name, &mut rng, 1e-9);
    });
}

fn check_poles_of_every_flow(name: &str, rng: &mut ChaCha8Rng, tolerance: f64) {
    let s = Subprocess::new(name);
    for mu in [91.188_f64, 350.0] {
        let worst = worst_pole_deviation(&s, &s.point(rng), mu * mu, N_F);
        println!("{name:14} mu {mu:7}: {worst:.1e}");
        assert!(worst < tolerance, "{name}: {worst:.1e}");
    }
}

/// The same with only `u` quarks in the loops, where the charges and the coupling's
/// renormalisation take `n_f = 1`: the flavours counted are those of the loop content and
/// nothing else's.
///
/// A flavour enters the bare single pole once through each external gluon and `n` times,
/// with the other sign, through the coupling, so it cancels where there are as many
/// external gluons as powers of `αs`: in `u u~ > z g`, `u u~ > g g` and `u g > u g` no pole
/// of the bare amplitude can tell how many flavours run in the loops.
#[test]
fn the_poles_follow_the_flavours_in_the_loops() {
    let ufo = SM.model();
    let content = LoopContent::new(
        ufo,
        (0..ufo.particles.len()).map(ParticleId::from).filter(|&p| {
            let particle = ufo.particle(p);
            particle.color == 8 || particle.pdg_code == 2
        }),
    );
    let mut rng = ChaCha8Rng::seed_from_u64(0x9003);
    for (name, counts) in [
        ("u u~ > u u~", true),
        ("g g > g g", true),
        ("u u~ > g g", false),
    ] {
        let s = Subprocess::over(&SM, name, &content);
        assert!(s.amplitude.omitted().not_allowed > 0);
        let momenta = s.point(&mut rng);
        assert!(worst_pole_deviation(&s, &momenta, 8100.0, 1) < 1e-11);
        let with_all = worst_pole_deviation(&s, &momenta, 8100.0, N_F);
        assert_eq!(with_all > 1e-2, counts, "{name}: {with_all:.1e}");
    }
}

/// The MS-bar counterterm of the coupling as the table of overlaps
/// [`LoopAmplitude::interfere`] takes: `n δg/g = −n (αs/2π) γ_g/(2ε)` times the Born.
fn coupling_counterterm(s: &Subprocess, born: &BornFlows) -> FlowAmplitudes {
    let factor = -s.n * s.amplitude.unit * Parton::Gluon.gamma(N_F) / 2.0;
    let series = overlaps_with_flows(s, born).into_iter().map(|overlap| {
        Estimate::from(Laurent {
            single_pole: overlap * factor,
            ..Laurent::ZERO
        })
    });
    FlowTable::new(born.n_flows(), series.collect())
}

/// `⟨C_f|M_0(λ)⟩` for every configuration and flow, in the order of a [`FlowTable`].
fn overlaps_with_flows(s: &Subprocess, born: &BornFlows) -> Vec<Complex64> {
    let cf = s.amplitude.born.cf_matrix();
    let n = born.n_flows();
    let overlap = |h: usize, f: usize| -> Complex64 {
        (0..n)
            .map(|g| {
                born.flows(h)[g] * (*cf[f * n + g].numer() as f64 / *cf[f * n + g].denom() as f64)
            })
            .sum()
    };
    let places = (0..born.n_helicities()).flat_map(|h| (0..n).map(move |f| (h, f)));
    places.map(|(h, f)| overlap(h, f)).collect()
}

/// `2 Re⟨M_0|M_1⟩` of the bare loops has the poles `−⟨I⟩ + n γ_g/ε B`, and with the
/// coupling's MS-bar counterterm the poles `−⟨I⟩`, at two points and two scales.
///
/// The operator comes from the compiled Born squared with colour charges, summed over
/// helicities, so this fixes the interference's normalisation: the `2 Re`, the `αs/2π`,
/// the conjugation. Blind to imaginary parts, to a configuration whose Born vanishes and
/// to every finite part.
#[test]
fn the_interference_has_the_poles_of_the_insertion_operator() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9002);
    println!("process, mu: double, -I; bare single, -I, difference, n gamma_g; worst; finite");
    for name in PROCESSES {
        check_poles_of_the_interference(name, &mut rng, 1e-11);
    }
}

/// The same for loops of five propagators, with the same blind spots.
#[test]
fn the_interference_has_the_poles_of_the_insertion_operator_with_pentagons() {
    in_parallel(&WITH_PENTAGONS, |seed, name| {
        let mut rng = ChaCha8Rng::seed_from_u64(0x9020 + seed);
        check_poles_of_the_interference(name, &mut rng, 1e-9);
    });
}

/// Calls `check` with every name and its position.
fn in_parallel(names: &[&'static str], check: impl Fn(u64, &'static str) + Sync) {
    std::thread::scope(|scope| {
        for (number, name) in names.iter().enumerate() {
            let check = &check;
            scope.spawn(move || check(number as u64, name));
        }
    });
}

fn check_poles_of_the_interference(name: &str, rng: &mut ChaCha8Rng, tolerance: f64) {
    let s = Subprocess::new(name);
    for _ in 0..2 {
        let momenta = s.point(rng);
        let (b, correlated) = s.born_squared(&momenta);
        let point = BornPoint {
            pairs: s.charges.pairs(),
            momenta: &momenta,
            born: b,
            correlated: &correlated,
        };
        let casimirs: f64 = (point.pairs.legs().iter())
            .map(|&leg| point.parton(leg).unwrap().casimir())
            .sum();
        let flows = s.amplitude.born_flows(&momenta);
        let counterterm = s
            .amplitude
            .interfere(&flows, &coupling_counterterm(&s, &flows));
        for mu in [91.188_f64, 350.0] {
            let i = point.i_operator(mu * mu, N_F);
            let v = s.amplitude.interference(&momenta, mu * mu).unwrap();
            assert!(v.is_accurate_to(1e-4));
            let n_gamma = s.n * Parton::Gluon.gamma(N_F);
            let [double, single] = poles(v.value);
            let size = i.double_pole.abs().max(i.single_pole.abs()).max(b);
            let errors = [
                double + casimirs * b,
                double + i.double_pole,
                single + i.single_pole - n_gamma * b,
                single + counterterm.value.single_pole + i.single_pole,
            ];
            let worst = worst_of(errors.map(|e| e.abs() / size));
            println!(
                "{name:14} {mu:7}: {:.10} {:.10}; {:.10} {:.10} {:.10} {n_gamma:.10}; {worst:.1e}; {:.6}",
                double / b,
                -i.double_pole / b,
                single / b,
                -i.single_pole / b,
                (single + i.single_pole) / b,
                v.value.finite / b,
            );
            assert!(worst < tolerance, "{name}: {errors:?} of {size}");
        }
    }
}

/// The three ways to the interference agree: numerators added over helicities and
/// diagrams before the integral, diagram by diagram, and flow by flow at each helicity.
/// They differ by less than their bounds claim, and the bounds are not vacuous.
///
/// Blind to anything that enters the numerators before they are weighted.
#[test]
fn the_order_of_summation_does_not_matter() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9004);
    let all = |i: &Interference| [i.value.double_pole, i.value.single_pole, i.value.finite];
    for name in ["u u~ > z g", "u g > u g", "u u~ > u u~", "g g > g g"] {
        let s = Subprocess::new(name);
        let momenta = s.point(&mut rng);
        let at_once = s.amplitude.interference(&momenta, 8100.0).unwrap();
        let by_diagram = s
            .amplitude
            .interference_by_diagram(&momenta, 8100.0)
            .unwrap();
        assert_eq!(by_diagram.len(), s.amplitude.n_diagrams());
        assert!(s.amplitude.topologies.len() < s.amplitude.n_diagrams());
        let born = s.amplitude.born_flows(&momenta);
        let flows = s.amplitude.flow_amplitudes(&momenta, 8100.0).unwrap();
        let by_helicity = s.amplitude.interfere_by_helicity(&born, &flows);
        let whole = s.amplitude.interfere(&born, &flows);
        let size = worst_of(all(&at_once).iter().map(|c| c.abs()));
        for parts in [&by_diagram, &by_helicity, &vec![whole]] {
            let error = at_once.error + parts.iter().map(|p| p.error).sum::<f64>();
            assert!(
                error > 0.0 && error < 1e-4 * size,
                "{name}: {error:.1e} of {size:.1e}"
            );
            for (c, &want) in all(&at_once).iter().enumerate() {
                let sum: f64 = parts.iter().map(|p| all(p)[c]).sum();
                assert!((sum - want).abs() < error, "{name}: {sum} {want} {error}");
                assert!((sum - want).abs() < 1e-10 * size, "{name}: {sum} {want}");
            }
        }
    }
}

/// How many helicity configurations have a Born, only a loop amplitude, and neither.
///
/// Where the Born vanishes and the loops do not, what is left is finite: the pole test
/// above covers those rows. The interference does not see them.
#[test]
fn helicities_without_a_born_can_have_loops() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9005);
    for (name, counts) in [
        ("e+ e- > u u~", [4, 0, 12]),
        ("u u~ > z g", [12, 0, 12]),
        ("u u~ > g g", [4, 4, 8]),
        ("u g > u g", [4, 4, 8]),
        ("g g > g g", [6, 10, 0]),
        ("u u~ > d d~", [4, 0, 12]),
        ("u u~ > u u~", [6, 0, 10]),
    ] {
        let s = Subprocess::new(name);
        let momenta = s.point(&mut rng);
        let born = s.amplitude.born_flows(&momenta);
        let flows = s.amplitude.flow_amplitudes(&momenta, 8100.0).unwrap();
        let with_born = interfering(&born);
        let size = |h: usize| {
            let row = flows.flows(h).iter();
            worst_of(row.map(|a| a.value.finite.norm()))
        };
        let largest = worst_of((0..born.n_helicities()).map(size));
        let mut found = [with_born.len(), 0, 0];
        for h in (0..born.n_helicities()).filter(|h| !with_born.contains(h)) {
            let relative = size(h) / largest;
            if relative > 1e-6 {
                println!("{name}: {:?} {relative:.4}", s.amplitude.helicities()[h]);
                found[1] += 1;
            } else {
                assert!(relative < 1e-11, "{name}: {relative:.1e}");
                found[2] += 1;
            }
        }
        println!("{name}: {found:?}");
        assert_eq!(found, counts, "{name}");
    }
}

/// Each helicity configuration of a quark pair joined to a lepton pair has the analytic
/// form factor's poles, and its finite part once the rational term of the vertex,
/// `−2 C_F`, is added, in both crossings.
///
/// Blind to every loop but the one vertex correction.
#[test]
fn a_quark_line_has_the_form_factor_at_each_helicity() {
    use crate::nlo::dipole::kernels::C_F;
    use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
    let mut rng = ChaCha8Rng::seed_from_u64(0x9006);
    for name in ["e+ e- > u u~", "u u~ > e+ e-", "e- u > e- u"] {
        let s = Subprocess::new(name);
        let provided = QuarkLineProvider.amplitude(&s.born, &SM).unwrap();
        let momenta = s.point(&mut rng);
        let born = s.amplitude.born_flows(&momenta);
        let colour = *s.amplitude.born.cf_matrix()[0].numer() as f64
            / *s.amplitude.born.cf_matrix()[0].denom() as f64;
        for mu2 in [8100.0, 122_500.0] {
            let flows = s.amplitude.flow_amplitudes(&momenta, mu2).unwrap();
            let by_helicity = s.amplitude.interfere_by_helicity(&born, &flows);
            let compared = interfering(&born);
            assert_eq!(compared.len(), 4);
            for h in compared {
                let [jamp] = born.flows(h) else {
                    panic!("one flow");
                };
                let b = jamp.norm_sqr() * colour;
                let want = provided.interference(&momenta, b, mu2);
                let got = by_helicity[h].value;
                for (got, want) in [
                    (got.double_pole, want.double_pole),
                    (got.single_pole, want.single_pole),
                    (got.finite - 2.0 * C_F * b, want.finite),
                ] {
                    assert!(
                        (got - want).abs() < 1e-11 * 20.0 * b,
                        "{name}: {got} {want}"
                    );
                }
            }
        }
    }
}

/// Replaces the polarisation vector of the external gluon `leg` by its momentum, over the
/// energy.
pub(super) fn longitudinal(external: &mut [WaveformSlot<f64>], leg: usize, momenta: &[Momentum]) {
    use crate::helas::repr::lorentz::ComplexVector;
    let WaveformSlot::Vector(gluon) = &mut external[leg] else {
        panic!("leg {leg} is a vector");
    };
    let p = momenta[leg];
    gluon.eps = ComplexVector::new([p.e(), p.px(), p.py(), p.pz()].map(|c| (c / p.e()).into()));
}

/// The loop amplitude with the gluon `leg` [`longitudinal`], in parts with different
/// propagators.
fn longitudinal_loops(
    amplitude: &LoopAmplitude,
    leg: usize,
    momenta: &[Momentum],
    mu2: f64,
) -> Vec<FlowAmplitudes> {
    let external = |walk: &LoopWalk, h: usize| {
        let mut external =
            walk.external_wavefunctions(&amplitude.model, momenta, &amplitude.helicities()[h]);
        longitudinal(&mut external, leg, momenta);
        external
    };
    let rows: Vec<usize> = (0..amplitude.helicities().len()).collect();
    let parts = amplitude.topologies.iter().map(|t| {
        amplitude
            .projected(std::slice::from_ref(t), &rows, momenta, mu2, &external)
            .unwrap()
    });
    parts.collect()
}

/// The largest of the coefficients of the sum of `parts`, over flows and helicity
/// configurations, over the largest sum of their moduli.
fn cancellation(parts: &[FlowAmplitudes]) -> [f64; 3] {
    let mut natural = [0.0_f64; 3];
    let mut left = [0.0_f64; 3];
    for i in 0..parts[0].values.len() {
        let mut moduli = [0.0; 3];
        let mut sum = Laurent::ZERO;
        for part in parts {
            let value = part.values[i].value;
            sum = sum + value;
            for (m, c) in moduli.iter_mut().zip(over(value, 1.0)) {
                *m += c;
            }
        }
        for c in 0..3 {
            natural[c] = worst_of([natural[c], moduli[c]]);
            left[c] = worst_of([left[c], over(sum, 1.0)[c]]);
        }
    }
    std::array::from_fn(|c| left[c] / natural[c])
}

/// The external gluons the Ward identity is tested on.
static LONGITUDINAL: [(&str, usize); 7] = [
    ("u u~ > g g", 2),
    ("u u~ > g g", 3),
    ("u u~ > z g", 3),
    ("u g > u g", 1),
    ("g g > g g", 0),
    ("u u~ > z g g", 3),
    ("g g > z u u~", 0),
];

/// What may be left of a cancellation: more where pentagons take part.
fn left_by_rounding(name: &str) -> f64 {
    if WITH_PENTAGONS.contains(&name) {
        1e-9
    } else {
        1e-11
    }
}

/// The Ward identity of an external gluon, the other external bosons physical: with its
/// momentum for its polarisation vector the poles of the loop sum vanish, in every flow
/// and helicity configuration, against the sum of the moduli over the loops with
/// different propagators.
///
/// Every diagram and its colour take part and no Born does. The finite part does not vanish
/// here: the numerators' rational terms are missing. Blind to a gauge-invariant set of
/// diagrams left out or misnormalised as a whole, a flavour of closed quark loops among
/// them.
#[test]
fn a_longitudinal_gluon_decouples_from_the_poles() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9007);
    for (name, leg) in LONGITUDINAL {
        let s = Subprocess::new(name);
        let momenta = s.point(&mut rng);
        let parts = longitudinal_loops(&s.amplitude, leg, &momenta, 8100.0);
        let [double, single, finite] = cancellation(&parts);
        println!("{name} leg {leg}: double {double:.1e} single {single:.1e} finite {finite:.3e}");
        let tolerance = left_by_rounding(name);
        assert!(double < tolerance && single < tolerance, "{name} leg {leg}");
    }
}

/// MadLoop's poles at its own points, for the massless content here and with the coupling
/// renormalised here: its amplitude also has bottom and top loops, subtracted at zero
/// momentum, which leave no pole behind.
///
/// Blind to what the insertion operator is blind to; the two agree with each other already.
#[test]
fn the_poles_are_madloops() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/madloop_poles.json");
    let text = std::fs::read_to_string(path).unwrap();
    let table: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(table["n_f_massless"], N_F);
    let points = table["points"].as_array().unwrap();
    let mut worst = 0.0_f64;
    let mut names: Vec<&str> = points
        .iter()
        .map(|p| p["process"].as_str().unwrap())
        .collect();
    names.dedup();
    assert_eq!((names.len(), points.len()), (7, 28));
    for name in names {
        let s = Subprocess::new(name);
        for point in points.iter().filter(|p| p["process"] == name) {
            let number = |key: &str| point[key].as_f64().unwrap();
            let momenta: Vec<Momentum> = (point["momenta"].as_array().unwrap().iter())
                .map(|p| {
                    let c = |i: usize| p[i].as_f64().unwrap();
                    Momentum::new(c(0), c(1), c(2), c(3))
                })
                .collect();
            let (b, _) = s.born_squared(&momenta);
            let v = (s.amplitude)
                .interference(&momenta, number("mu_r").powi(2))
                .unwrap();
            let [double, single] = poles(v.value).map(|c| c / b);
            let renormalised = single - s.n * Parton::Gluon.gamma(N_F);
            let error = worst_of([
                (double - number("double_pole")).abs(),
                (renormalised - number("single_pole")).abs(),
            ]);
            println!(
                "{name:14} {:5} {:7}: {double:.9} {renormalised:.9} off {error:.1e}; finite {:.6} MadLoop {:.6}",
                number("sqrt_s"),
                number("mu_r"),
                v.value.finite / b,
                number("finite"),
            );
            worst = worst_of([worst, error]);
        }
    }
    println!("worst {worst:.1e}");
    assert!(worst < 1e-10, "{worst:.1e}");
}

/// What the enumeration refuses is refused here by its reason, and a card without the
/// coupling the normalisation divides by is an error, not a `NaN`.
#[test]
fn other_subprocesses_are_refused() {
    let refusal = |process: &str, model: &EvaluatedModel| {
        let content = LoopContent::massless_coloured(model);
        LoopAmplitude::compile(&born(process), model, &content).unwrap_err()
    };
    assert!(matches!(
        refusal("u u~ > t t~", &SM),
        LoopAmplitudeRefusal::Enumeration(LoopRefusal::MassiveColouredLeg { .. })
    ));
    let mut without = SM.clone();
    without.param_values.remove("aS");
    assert!(matches!(
        refusal("e+ e- > u u~", &without),
        LoopAmplitudeRefusal::NoStrongCoupling
    ));
}

/// Close to the forward direction single integrals lose every digit relative to their own
/// size. They stay in the sum with their bounds, and the bound of the sum is what decides:
/// it stays small for `u g > u g`, whose Born grows there, and says so for `u u~ > d d~`,
/// whose Born does not.
///
/// The poles, which are known, are off by less than the bound in both. Blind to a bound
/// too large by a common factor.
#[test]
fn an_inaccurate_integral_is_judged_by_the_sum() {
    let (e, deviation) = (250.0, 1e-6_f64);
    let (z, x) = (1.0 - deviation, (deviation * (2.0 - deviation)).sqrt());
    let momenta = [
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
        Momentum::new(e, e * x, 0.0, e * z),
        Momentum::new(e, -e * x, 0.0, -e * z),
    ];
    for (name, accurate) in [("u g > u g", true), ("u u~ > d d~", false)] {
        let s = Subprocess::new(name);
        let v = s.amplitude.interference(&momenta, 8100.0).unwrap();
        let by_diagram = s
            .amplitude
            .interference_by_diagram(&momenta, 8100.0)
            .unwrap();
        assert!(by_diagram.iter().any(|d| !d.is_accurate_to(ACCURACY.cut)));
        assert_eq!(v.is_accurate_to(1e-6), accurate, "{name}");
        assert_eq!(v.is_accurate_to(1.0), accurate, "{name}");
        let (b, correlated) = s.born_squared(&momenta);
        let i = BornPoint {
            pairs: s.charges.pairs(),
            momenta: &momenta,
            born: b,
            correlated: &correlated,
        }
        .i_operator(8100.0, N_F);
        let [double, single] = poles(v.value);
        assert!((double + i.double_pole).abs() < v.error, "{name}");
        let n_gamma = s.n * Parton::Gluon.gamma(N_F) * b;
        assert!((single + i.single_pole - n_gamma).abs() < v.error, "{name}");
    }
}

/// Measures how often the bound on the sum exceeds a fraction of the result, on flat phase
/// space without cuts, how far the poles are off there, and the time per point.
#[test]
#[ignore = "a measurement: prints a table and asserts nothing"]
fn how_often_the_sum_is_inaccurate() {
    const POINTS: usize = 400;
    println!("process: fraction with bound > 1e-6, > 1e-4, > 1e-2; with poles off by > 1e-6; worst pole; ms/point");
    // Few enough at once that the times are those of an idle core.
    let measure = |names: &[&'static str]| {
        in_parallel(names, |_, name| {
            let s = Subprocess::new(name);
            let mut rng = ChaCha8Rng::seed_from_u64(0x9008);
            let mut above = [0; 4];
            let mut worst = 0.0_f64;
            let mut time = std::time::Duration::ZERO;
            for _ in 0..POINTS {
                let momenta = s.point(&mut rng);
                let start = std::time::Instant::now();
                let v = s.amplitude.interference(&momenta, 8100.0).unwrap();
                time += start.elapsed();
                for (count, cut) in above.iter_mut().zip([1e-6, 1e-4, 1e-2]) {
                    *count += usize::from(!v.is_accurate_to(cut));
                }
                let (b, correlated) = s.born_squared(&momenta);
                let i = BornPoint {
                    pairs: s.charges.pairs(),
                    momenta: &momenta,
                    born: b,
                    correlated: &correlated,
                }
                .i_operator(8100.0, N_F);
                let [double, single] = poles(v.value);
                let size = i.double_pole.abs().max(i.single_pole.abs());
                let single = single + i.single_pole - s.n * Parton::Gluon.gamma(N_F) * b;
                let off = worst_of([(double + i.double_pole).abs(), single.abs()]) / size;
                above[3] += usize::from(off > 1e-6);
                worst = worst_of([worst, off]);
            }
            let fractions = above.map(|n| n as f64 / POINTS as f64);
            println!(
                "{name:14}: {fractions:?} {worst:.1e} {:.2}",
                1e3 * time.as_secs_f64() / POINTS as f64
            );
        });
    };
    [&PROCESSES[..], &WITH_PENTAGONS]
        .concat()
        .chunks(3)
        .for_each(measure);
}
