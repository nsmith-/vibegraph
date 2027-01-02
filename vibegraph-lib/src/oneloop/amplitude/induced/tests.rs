//! What the squared loop amplitude is compared with, from the finest to the coarsest:
//!
//! * the closed form of every helicity amplitude of `g g > a a` and its crossing
//!   `g a > g a`, in modulus;
//! * MadLoop's values of each configuration of `g g > a a` and `g g > a g`;
//! * the Ward identities of the external gluons and photons, which also hold where there is
//!   no closed form, and do not see an overall factor or a gauge-invariant set left out;
//! * the scale of the integrals and the strong coupling, on which the dependence is known.

use std::f64::consts::PI;
use std::sync::LazyLock;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::Deserialize;

use super::*;
use crate::oneloop::amplitude::tests::longitudinal;
use crate::oneloop::testing::worst_of;
use crate::phasespace::rambo_massive;
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::SMRestrict;

type Momentum = LorentzVector<f64>;

/// A massless `b`, so five flavours in the loops, and the top left out.
static COUNTERTERMS: LazyLock<LoopModel> = LazyLock::new(|| loop_sm(SMRestrict::NoBMass).unwrap());
static MODEL: LazyLock<EvaluatedModel> =
    LazyLock::new(|| EvaluatedModel::from_model(COUNTERTERMS.model().clone()));

const SQRT_S: f64 = 500.0;

/// The external legs of `process`, without diagrams.
fn legs(process: &str) -> DiagramSet {
    let (initial, outgoing) = process.split_once(" > ").unwrap();
    let in_model = |name: &str| {
        let mut particles = MODEL.model().particles.keys();
        let found = particles.find(|p| p.eq_ignore_ascii_case(name));
        found.expect("a particle of the model").clone()
    };
    let names = |side: &str| side.split(' ').map(in_model).collect::<Vec<_>>();
    let (particles_in, particles_out) = (names(initial), names(outgoing));
    DiagramSet {
        polarizations: vec![None; particles_in.len() + particles_out.len()],
        particles_in,
        particles_out,
        diagrams: Vec::new(),
        mirrored: false,
        squared_orders: None,
        madgraph_symmetry: None,
    }
}

fn orders(qcd: i64, qed: i64) -> BTreeMap<String, i64> {
    BTreeMap::from([("QCD".to_owned(), qcd), ("QED".to_owned(), qed)])
}

fn induced(
    process: &str,
    orders: &BTreeMap<String, i64>,
    model: &EvaluatedModel,
) -> InducedAmplitude {
    let content = LoopContent::massless_coloured(model);
    InducedAmplitude::compile(&legs(process), orders, &COUNTERTERMS, model, &content).unwrap()
}

/// A point of massless momenta at `√s =` [`SQRT_S`].
fn point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    let e = SQRT_S / 2.0;
    let mut momenta = vec![
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ];
    momenta.extend(rambo_massive(SQRT_S, &vec![0.0; n_out], rng));
    momenta
}

/// The modulus of `M⁽¹⁾` of hep-ph/0109078, eq. (OneLoopFunctions), for two gluons and two
/// photons with all momenta and helicities outgoing: `same` is the leg with the same
/// helicity as the first when there are two of each, and `[s, t, u]` are `(k_1 + k_2)²`,
/// `(k_1 + k_4)²` and `(k_1 + k_3)²`.
///
/// The invariant of the pair of equal helicity is singled out, and the function is the same
/// one of it in every channel, on the branches `ln(−x) → ln|x| − iπ θ(x)`.
fn modulus(helicities: [i32; 4], [s, t, u]: [f64; 3]) -> f64 {
    let first = helicities[0];
    let same: Vec<usize> = (1..4).filter(|&l| helicities[l] == first).collect();
    let [same] = same[..] else { return 1.0 };
    let (pair, a, b) = match same {
        1 => (s, t, u),
        2 => (u, t, s),
        _ => (t, u, s),
    };
    let log = |x: f64| Complex64::new(x.abs().ln(), if x > 0.0 { -PI } else { 0.0 });
    let l = log(a) - log(b);
    let bracket = l * l + PI * PI;
    let m = -0.5 * (a * a + b * b) / (pair * pair) * bracket - (a - b) / pair * l - 1.0;
    m.norm()
}

/// The printed forms of hep-ph/0109078 in the channel of its process, `s > 0 > t, u`: what
/// [`modulus`] continues into one function.
#[test]
fn the_one_function_is_each_of_the_printed_ones() {
    let (s, t) = (1.0f64, -0.3f64);
    let u = -s - t;
    let same_sign = |t: f64, u: f64| {
        let l = (t / u).ln();
        -0.5 * (t * t + u * u) / (s * s) * (l * l + PI * PI) - (t - u) / s * l - 1.0
    };
    let opposite = |t: f64, u: f64| {
        let l = (-t / s).ln();
        let ratio = (t * t + s * s) / (u * u);
        Complex64::new(
            -0.5 * ratio * l * l - (t - s) / u * l - 1.0,
            -PI * (ratio * l + (t - s) / u),
        )
    };
    let close = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-13, "{a} {b}");
    close(modulus([-1, -1, 1, 1], [s, t, u]), same_sign(t, u).abs());
    close(modulus([-1, 1, -1, 1], [s, t, u]), opposite(t, u).norm());
    close(modulus([1, -1, -1, 1], [s, t, u]), opposite(u, t).norm());
}

/// `Σ_colours |A(λ)|²` for two gluons and two photons, where `A = 4πα · αs/2π · 2δ^{ab}
/// ΣQ² M⁽¹⁾`, and `incoming` of the legs are the process's.
pub(crate) fn closed_form(helicities: &[i32], momenta: &[Momentum], model: &EvaluatedModel) -> f64 {
    let alpha = model.param_values["ee"].re.powi(2) / (4.0 * PI);
    let charges = 3.0 / 9.0 + 2.0 * 4.0 / 9.0;
    let factor = 4.0 * alpha * model.alpha_s().unwrap() * charges;
    let outgoing = |l: usize| if l < 2 { -helicities[l] } else { helicities[l] };
    let invariant = |l: usize| {
        let sign = if l == 1 { 1.0 } else { -1.0 };
        let (p, q) = (&momenta[0], &momenta[l]);
        let dot = p.e() * q.e() - p.px() * q.px() - p.py() * q.py() - p.pz() * q.pz();
        2.0 * sign * dot
    };
    let m = modulus(
        std::array::from_fn(outgoing),
        [invariant(1), invariant(3), invariant(2)],
    );
    8.0 * (factor * m).powi(2)
}

fn worst_against_the_closed_form(amplitude: &InducedAmplitude, momenta: &[Momentum]) -> f64 {
    let squared = amplitude.squared_by_helicity(momenta).unwrap();
    let pairs = squared.iter().zip(amplitude.helicities());
    worst_of(
        pairs.map(|(value, h)| (value / closed_form(h, momenta, amplitude.model()) - 1.0).abs()),
    )
}

/// What rounding may leave of a squared amplitude at a massless `2 → 2` point, relative to it.
///
/// The Gram determinant of the three offset momenta of a box is `2ŝt̂û`, which relative to the
/// size `ŝ³` of its terms is `2x`, with `x = t̂û/ŝ² = p_T²/ŝ`. The reduction divides by it once
/// for each rank, and each time the rounding error left by the cancellation may grow by `1/x`.
/// A quark box has rank four, so `ε` becomes `ε x⁻⁴`. The factor 10 is for the number of terms,
/// and `10⁻¹⁰` for what does not cancel in `x`.
fn rounding(momenta: &[Momentum]) -> f64 {
    1e-10 + 10.0 * f64::EPSILON * transverse(momenta).powi(-4)
}

/// `p_T²/ŝ` of the first outgoing leg, in the frame where the incoming momenta cancel.
fn transverse(momenta: &[Momentum]) -> f64 {
    let p = &momenta[2];
    (p.px().powi(2) + p.py().powi(2)) / (4.0 * momenta[0].e().powi(2))
}

/// Every helicity configuration of `g g > a a` and `g a > g a` has the modulus of its closed
/// form, over the whole range of angles.
///
/// Blind to the phase of each configuration, which no squared amplitude has, and to masses in
/// the loop, which are absent here.
#[test]
fn two_gluons_and_two_photons_have_the_closed_forms_of_the_massless_box() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9201);
    for process in ["g g > a a", "g a > g a"] {
        let amplitude = induced(process, &orders(2, 2), &MODEL);
        assert_eq!(amplitude.helicities().len(), 16);
        assert_eq!(amplitude.n_flows(), 1, "{process}");
        // Six orders of the legs round the loop, in both directions of the quark one of
        // them fixed, for five flavours.
        assert_eq!(amplitude.n_diagrams(), 30);
        let worst = worst_of((0..20).map(|_| {
            let momenta = point(2, &mut rng);
            worst_against_the_closed_form(&amplitude, &momenta) / rounding(&momenta)
        }));
        println!("{process}: {worst:.1e} of the tolerance from the closed form");
        assert!(worst < 1.0, "{process}: {worst}");
    }
}

/// The norm of a table over colours and helicities, in its finite part.
fn norm(amplitude: &InducedAmplitude, table: &FlowAmplitudes) -> f64 {
    let rows = (0..table.n_helicities()).map(|h| table.flows(h));
    rows.map(|row| amplitude.colour_sum(row, |a| a.value.finite))
        .sum::<f64>()
        .sqrt()
}

/// With a polarisation vector replaced by its momentum the amplitude vanishes, and without
/// the rational terms it does not.
///
/// Blind to an overall factor and to a set of diagrams left out that is gauge invariant with
/// its rational terms, such as a flavour or one direction of the quark line with half of them.
#[test]
fn longitudinal_bosons_decouple() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9202);
    for (process, orders, leg) in [
        ("g g > a a", orders(2, 2), 0),
        ("g g > a a", orders(2, 2), 3),
        ("g g > a g", orders(3, 1), 1),
        ("g g > a g", orders(3, 1), 2),
    ] {
        let amplitude = induced(process, &orders, &MODEL);
        let momenta = point(2, &mut rng);
        let mu2 = 8100.0;
        let size = norm(
            &amplitude,
            &amplitude.flow_amplitudes(&momenta, mu2).unwrap(),
        );
        let alter = |external: &mut [WaveformSlot<f64>]| longitudinal(external, leg, &momenta);
        let whole = amplitude
            .altered_flow_amplitudes(&momenta, mu2, &alter)
            .unwrap();
        let loops = FlowTable::new(
            amplitude.n_flows(),
            amplitude.loop_flows(&momenta, mu2, &alter).unwrap(),
        );
        let left = norm(&amplitude, &whole) / size;
        let without = norm(&amplitude, &loops) / size;
        println!("{process} leg {leg}: {left:.1e}, without the rational terms {without:.1e}");
        assert!(left < 1e-9 && without > 1e-2, "{process} leg {leg}");
    }
}

/// The amplitude has no poles and does not depend on the scale of its integrals, though the
/// integrals of each topology do both.
#[test]
fn the_poles_and_the_scale_cancel_between_the_topologies() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9203);
    for (process, orders) in [("g g > a a", orders(2, 2)), ("g g > a g", orders(3, 1))] {
        let amplitude = induced(process, &orders, &MODEL);
        let momenta = point(2, &mut rng);
        let near = amplitude.squared_by_helicity_at(&momenta, 1e2).unwrap();
        let far = amplitude.squared_by_helicity_at(&momenta, 1e6).unwrap();
        let change = worst_of(near.iter().zip(&far).map(|(a, b)| (a / b - 1.0).abs()));
        let flows = amplitude.flow_amplitudes(&momenta, 1e4).unwrap();
        let size = norm(&amplitude, &flows);
        let pole = worst_of(
            flows
                .values
                .iter()
                .map(|a| a.value.single_pole.norm() + a.value.double_pole.norm()),
        ) / size;
        let of_topologies = (amplitude.topologies.iter()).map(|t| {
            let one = InducedAmplitude::compile(
                &legs(process),
                &orders,
                &COUNTERTERMS,
                &MODEL,
                &LoopContent::massless_coloured(&MODEL),
            )
            .map(|whole| InducedAmplitude {
                topologies: vec![t.clone()],
                ..whole
            })
            .unwrap();
            let loops = one.loop_flows(&momenta, 1e4, &|_| {}).unwrap();
            worst_of(loops.iter().map(|a| a.value.single_pole.norm())) / size
        });
        let each = of_topologies.fold(0.0, f64::max);
        println!("{process}: scale {change:.1e}, poles {pole:.1e}, of one topology {each:.1e}");
        assert!(change < 1e-9 && pole < 1e-10 && each > 1e-3, "{process}");
    }
}

/// At the coupling orders of `u u~ > a a` with a gluon in the loop there is a tree, and the
/// one-loop amplitude is not finite. It has no squared amplitude, and no number is given.
#[test]
fn an_amplitude_with_a_tree_is_not_finite_and_has_no_value() {
    let amplitude = induced("u u~ > a a", &orders(2, 2), &MODEL);
    let momenta = point(2, &mut ChaCha8Rng::seed_from_u64(0x9204));
    let error = amplitude.squared(&momenta).unwrap_err();
    assert!(
        matches!(error, InducedPointError::Divergent { poles, .. } if poles > 0.1),
        "{error}"
    );
}

/// `Σ|A|²` goes as the strong coupling to the power the amplitude states.
#[test]
fn the_squared_amplitude_goes_as_the_stated_power_of_the_coupling() {
    let momenta = point(2, &mut ChaCha8Rng::seed_from_u64(0x9205));
    let mut stronger = MODEL.clone();
    let ratio = 1.7;
    stronger
        .set_alpha_s(ratio * MODEL.alpha_s().unwrap())
        .unwrap();
    for (process, orders, power) in [
        ("g g > a a", orders(2, 2), 2),
        ("g g > a g", orders(3, 1), 3),
    ] {
        let at = |model| induced(process, &orders, model);
        let (amplitude, other) = (at(&MODEL), at(&stronger));
        assert_eq!(amplitude.alpha_s_power(), power);
        let found = other.squared(&momenta).unwrap() / amplitude.squared(&momenta).unwrap();
        let expected = ratio.powi(power as i32);
        assert!(
            (found / expected - 1.0).abs() < 1e-9,
            "{process}: {found} {expected}"
        );
    }
}

/// The two directions of the quark line give the same amplitude where the number of vector
/// couplings is even, so that one of them alone is half.
#[test]
fn the_two_directions_of_a_quark_line_with_four_vectors_are_equal() {
    let content = LoopContent::massless_coloured(&MODEL);
    let orders = orders(2, 2);
    let process = legs("g g > a a");
    let all = enumerate_induced(&process, &orders, MODEL.model(), &content).unwrap();
    let momenta = point(2, &mut ChaCha8Rng::seed_from_u64(0x9206));
    let loops_of = |keep: &dyn Fn(&LoopDiagram) -> bool| {
        let diagrams: Vec<_> = all.diagrams.iter().filter(|d| keep(d)).cloned().collect();
        let count = diagrams.len();
        let set = LoopDiagramSet {
            diagrams,
            omitted: all.omitted.clone(),
        };
        let amplitude =
            InducedAmplitude::of_diagrams(&process, 2, &COUNTERTERMS, &MODEL, &content, set)
                .unwrap();
        (count, amplitude.loop_flows(&momenta, 1e4, &|_| {}).unwrap())
    };
    // The reversed loop meets the legs in the opposite order, so of the two neighbours of
    // leg 0 the first is the lower in one direction and the higher in the other.
    let forward = |d: &LoopDiagram| {
        let order = legs_by_vertex(d);
        order[1] < order[3]
    };
    let (n_all, whole) = loops_of(&|_| true);
    let (n_half, half) = loops_of(&forward);
    assert_eq!(n_all, 2 * n_half);
    let size = worst_of(whole.iter().map(|a| a.value.finite.norm()));
    let off = worst_of(
        whole
            .iter()
            .zip(&half)
            .map(|(w, h)| (w.value.finite - 2.0 * h.value.finite).norm() / size),
    );
    assert!(off < 1e-10, "{off}");
}

/// The counted helicities and colours of two gluons, and of two photons in their place.
#[test]
fn the_average_counts_the_states_of_the_incoming_legs() {
    let average = |process| induced(process, &orders(2, 2), &MODEL).average();
    assert_eq!(average("g g > a a"), 1.0 / 256.0);
    assert_eq!(average("g a > g a"), 1.0 / 32.0);
}

/// MadLoop's points of `g g > a a`.
#[derive(Deserialize)]
struct Bank {
    processes: Vec<BankProcess>,
}

#[derive(Deserialize)]
struct BankProcess {
    generated_as: String,
    points: Vec<BankPoint>,
}

#[derive(Deserialize)]
struct BankPoint {
    momenta: Vec<[f64; 4]>,
    squared_summed: f64,
    helicities: Vec<BankRow>,
}

#[derive(Deserialize)]
struct BankRow {
    h: Vec<i32>,
    squared: f64,
}

/// Every helicity configuration of `g g > a a` with five massless flavours at MadLoop's points,
/// from 50 GeV to 5 TeV and down to `p_T = √s/50`.
///
/// Blind to the average over the incoming states and to the symmetry factor, which are in
/// neither side, and to the phase of each configuration.
#[test]
fn two_gluons_and_two_photons_are_the_ones_of_madloop() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/oneloop/madloop_gg_aa.json"
    );
    let bank: Bank = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut massless = bank.processes.iter().filter(|process| {
        process
            .generated_as
            .contains("no_b_mass; generate g g > a a / t ")
    });
    let points = &massless.next().unwrap().points;
    assert_eq!(points.len(), 30);
    let amplitude = induced("g g > a a", &orders(2, 2), &MODEL);
    let (mut worst, mut of_bound, mut absent) = (0.0f64, 0.0f64, 0);
    for point in points {
        let momenta: Vec<_> = (point.momenta.iter())
            .map(|&[e, x, y, z]| Momentum::new(e, x, y, z))
            .collect();
        let squared = match amplitude.squared_by_helicity(&momenta) {
            Ok(squared) => squared,
            Err(InducedPointError::Inaccurate { .. }) if transverse(&momenta) < 1e-3 => {
                absent += 1;
                continue;
            }
            Err(other) => panic!("{other}"),
        };
        let row = |h: &Vec<i32>| point.helicities.iter().find(|row| row.h == *h).unwrap();
        assert_eq!(point.helicities.len(), squared.len());
        let sum = squared.iter().sum::<f64>() / point.squared_summed - 1.0;
        let off = worst_of(
            (amplitude.helicities().iter().zip(&squared))
                .map(|(h, value)| (value / row(h).squared - 1.0).abs())
                .chain([sum.abs()]),
        );
        worst = worst.max(off);
        of_bound = of_bound.max(off / rounding(&momenta));
    }
    println!("g g > a a: {worst:.1e} from MadLoop, {of_bound:.2} of the bound");
    assert!(of_bound < 1.0, "{worst:e}, {of_bound}");
    assert!(absent <= 1, "{absent} points without a value");
}

/// Every helicity configuration of `g g > a g` at two points, as MadLoop has it in quadruple
/// precision: MadGraph5_aMC@NLO 3.7.1, `import model loop_sm-no_b_mass`,
/// `generate g g > a g / t [sqrvirt=QCD]`, at the default parameters.
///
/// Its value of one configuration is over the 64 colours of the incoming gluons. The process
/// has no closed form here, and its two colour structures are where the directions of the
/// quark line differ. Blind to the phase of each configuration.
#[test]
fn a_photon_and_three_gluons_are_the_ones_of_madloop() {
    let directions = [[90.0, 120.0, 200.0], [-160.0, 120.0, -150.0]];
    // With the first gluon of negative helicity, in the order of the others' (−,−,−),
    // (−,−,+), (−,+,−), …; parity gives the rest.
    let expected: [[f64; 8]; 2] = [
        [
            3.186401082434269e-05,
            1.1481098552724968e-06,
            1.1481098552724968e-06,
            1.1481098552724961e-06,
            1.1481098552724955e-06,
            3.336182134706909e-05,
            5.593527437125574e-08,
            1.1481098552724955e-06,
        ],
        [
            2.003437562434437e-05,
            1.1481098552724968e-06,
            1.1481098552724968e-06,
            1.148109855272496e-06,
            1.148109855272495e-06,
            2.5136045375441175e-07,
            1.4643309230580966e-05,
            1.148109855272495e-06,
        ],
    ];
    let amplitude = induced("g g > a g", &orders(3, 1), &MODEL);
    for ([x, y, z], expected) in directions.into_iter().zip(expected) {
        let momenta = [
            Momentum::new(250.0, 0.0, 0.0, 250.0),
            Momentum::new(250.0, 0.0, 0.0, -250.0),
            Momentum::new(250.0, x, y, z),
            Momentum::new(250.0, -x, -y, -z),
        ];
        let squared = amplitude.squared_by_helicity(&momenta).unwrap();
        let rows = squared.iter().zip(amplitude.helicities());
        let worst = worst_of(rows.map(|(value, h)| {
            let place = (1..4).fold(0, |n, l| 2 * n + usize::from(h[l] != h[0]));
            (value / 64.0 / expected[place] - 1.0).abs()
        }));
        println!("g g > a g: {worst:.1e} from MadLoop");
        assert!(worst < rounding(&momenta), "{worst:e}");
    }
}

/// What a point costs. Prints and holds no bound: for a build with optimisation.
#[test]
#[ignore = "a timing, to be run by name in an optimised build"]
fn the_cost_of_a_point() {
    for (process, orders) in [
        ("g g > a a", orders(2, 2)),
        ("g g > a g", orders(3, 1)),
        ("g g > g g", orders(4, 0)),
    ] {
        let amplitude = induced(process, &orders, &MODEL);
        let mut rng = ChaCha8Rng::seed_from_u64(0x9207);
        let points: Vec<_> = (0..20).map(|_| point(2, &mut rng)).collect();
        let each = |f: &dyn Fn(&[Momentum])| {
            let start = std::time::Instant::now();
            points.iter().for_each(|p| f(p));
            start.elapsed().as_secs_f64() / points.len() as f64 * 1e6
        };
        let loops = each(&|p| drop(amplitude.loop_flows(p, 1e4, &|_| {}).unwrap()));
        let whole = each(&|p| drop(amplitude.flow_amplitudes(p, 1e4).unwrap()));
        println!(
            "{process}: {} diagrams, {} topologies, {} flows: {loops:.0} us in the loops, \
             {whole:.0} us a point",
            amplitude.n_diagrams(),
            amplitude.n_topologies(),
            amplitude.n_flows(),
        );
    }
}

/// Towards the beam, where the rounding bound is far above the error, the value is given and
/// right to the accuracy it claims, or not given. It is given down to `p_T²/ŝ = 10⁻³`.
#[test]
fn a_value_near_the_beam_is_accurate_or_absent() {
    let amplitude = induced("g g > a a", &orders(2, 2), &MODEL);
    let e = SQRT_S / 2.0;
    for transverse in [1e-2f64, 1e-3, 3e-4, 1e-4, 3e-5, 1e-5, 1e-6, 1e-8] {
        for azimuth in [0.3f64, 2.5] {
            let sine = 2.0 * transverse.sqrt();
            let p = [
                sine * azimuth.cos(),
                sine * azimuth.sin(),
                (1.0 - sine * sine).sqrt(),
            ]
            .map(|x| e * x);
            let momenta = [
                Momentum::new(e, 0.0, 0.0, e),
                Momentum::new(e, 0.0, 0.0, -e),
                Momentum::new(e, p[0], p[1], p[2]),
                Momentum::new(e, -p[0], -p[1], -p[2]),
            ];
            let exact = amplitude.helicities().iter();
            let exact: f64 = exact.map(|h| closed_form(h, &momenta, &MODEL)).sum();
            let found = amplitude.squared(&momenta).map(|m| (m / exact - 1.0).abs());
            println!("{transverse:.0e} {azimuth}: {found:?}");
            match found {
                Ok(off) => assert!(off < CUT, "{transverse}: {off}"),
                Err(InducedPointError::Inaccurate { .. }) => assert!(transverse < 1e-3),
                Err(other) => panic!("{other}"),
            }
        }
    }
}

mod top_loop;
