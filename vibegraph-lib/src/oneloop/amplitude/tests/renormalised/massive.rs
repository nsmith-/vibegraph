//! Closed loops of massive quarks: the bottom and the top of `loop_sm`.
//!
//! What is compared is, from the finest to the coarsest: the poles and the whole of a quark
//! bubble per flow and helicity, as complex numbers; the Ward identity; the limits of a heavy
//! and of a light quark; and MadLoop's interference at its own points.

use super::*;

/// Of every quark, the bottom and the top with their masses.
fn every() -> LoopContent {
    LoopContent::every_coloured(LOOP_SM.model())
}

/// The quarks of these names, the gluon and the ghost.
fn with_quarks(names: &[&str]) -> LoopContent {
    let ufo = LOOP_SM.model();
    let allowed = ["G", "gh"].iter().chain(names);
    LoopContent::new(ufo, allowed.map(|name| ufo.particle_id(name).unwrap()))
}

/// The model with these values in place of the masses of the bottom and the top.
fn with_masses(bottom: f64, top: f64) -> EvaluatedModel {
    let mut model = LOOP_SM.clone();
    for (name, mass) in [("MB", bottom), ("MT", top)] {
        let old = model.param_values.insert(name.into(), mass.into());
        assert!(old.is_some(), "{name}");
    }
    model
}

fn amplitude(name: &str, model: &EvaluatedModel, content: &LoopContent) -> RenormalisedAmplitude {
    RenormalisedAmplitude::compile(&born(name), &COUNTERTERMS, model, content).unwrap()
}

/// The powers of `αs` in the squared Born, and the external gluons.
fn strong_order_and_gluons(name: &str) -> (f64, f64) {
    let set = born(name);
    let orders = set.diagrams[0].coupling_orders(LOOP_SM.model());
    let gluon =
        |l: &&crate::diagrams::diagram::Leg| LOOP_SM.model().particle(l.particle).color == 8;
    let gluons = set.diagrams[0].legs.iter().filter(gluon).count();
    (
        orders.get("QCD").copied().unwrap_or(0) as f64,
        gluons as f64,
    )
}

/// A table with every entry of `a` less that of `b`.
fn difference(a: &FlowAmplitudes, b: &FlowAmplitudes) -> Vec<Laurent> {
    let entries = a.values.iter().zip(&b.values);
    entries.map(|(a, b)| a.value - b.value).collect()
}

/// The largest coefficient of some series.
fn size(series: &[Laurent]) -> f64 {
    worst_of(series.iter().flat_map(|&s| over(s, 1.0)))
}

/// Massive loops leave no pole: with them the poles are those of the four massless flavours,
/// per flow and helicity as complex numbers, at two scales.
///
/// Without the counterterms they are not: a massive flavour's loops have the pole
/// `(n_g − n) 2/3 T_R/ε` times the Born, for `n_g` external gluons and a squared Born of
/// order `αs^n`, which the coupling's constant and half the gluons' `δZ` take away. So a
/// `½δZ` left out, counted twice or added without the Born shows wherever there is an external
/// gluon.
///
/// Blind to every finite part: to the mass terms of boxes and triangles, and to the scale in
/// the counterterms' logarithms.
#[test]
fn massive_loops_leave_no_pole() {
    let names: Vec<&str> = (PROCESSES.iter().copied())
        .chain(["u u~ > z z", "u u~ > w+ w- g"])
        .chain(WITH_PENTAGONS)
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&name) = names.get(n) else { break };
                let mut rng = ChaCha8Rng::seed_from_u64(0x9201 + n as u64);
                let s = subprocess_with(name, &every());
                let whole = renormalised(name, &every());
                let (order, gluons) = strong_order_and_gluons(name);
                let momenta = s.point(&mut rng);
                for mu in [91.188_f64, 350.0] {
                    let flows = whole.flow_amplitudes(&momenta, mu * mu).unwrap();
                    let linear = worst_deviation(&s, &flows, &momenta, mu * mu, N_F, 0.0);
                    println!("{name:14} mu {mu:7}: {linear:.1e}");
                    assert!(linear < left_by_rounding(name), "{name}: {linear:.1e}");
                }
                // The poles the provider measures its errors by have the massless flavours alone.
                let exact = whole.exact_poles(&momenta, 8100.0).unwrap();
                let found = whole.interference(&momenta, 8100.0).unwrap().value;
                let size = exact[0].abs().max(exact[1].abs());
                for (found, exact) in [found.double_pole, found.single_pole].iter().zip(exact) {
                    assert!(
                        (found - exact).abs() < 1e-9 * size,
                        "{name}: {found} {exact}"
                    );
                }
                // The bare loops of the two massive flavours, over the Born.
                let born = whole.loops().born_flows(&momenta);
                let of = |content: &LoopContent| {
                    let loops = subprocess_with(name, content).amplitude;
                    loops
                        .interference(&momenta, 8100.0)
                        .unwrap()
                        .value
                        .single_pole
                };
                let massless = LoopContent::massless_coloured(&LOOP_SM);
                let bare = (of(&every()) - of(&massless)) / whole.born_squared(&born);
                let expected = (gluons - order) * 2.0 / 3.0;
                assert!((bare - expected).abs() < 1e-7, "{name}: {bare} {expected}");
            });
        }
    });
}

/// `∫₀¹ dx x(1−x) ln(1 − x(1−x) r − i0)` for `r = p²/m²` outside `[0, 4]`.
fn subtracted_bubble(r: f64) -> Complex64 {
    assert!(!(0.0..=4.0).contains(&r));
    let beta = (1.0 - 4.0 / r).sqrt();
    let log = Complex64::new(
        ((1.0 + beta) / (1.0 - beta)).abs().ln(),
        if r > 0.0 { -PI } else { 0.0 },
    );
    log * ((1.0 + 2.0 / r) * beta / 6.0) - 5.0 / 18.0 - 2.0 / (3.0 * r)
}

/// In the scattering of two quarks of different flavour a closed quark loop is the vacuum
/// polarisation of the one gluon exchanged. Subtracted at zero momentum, that of a massive
/// quark multiplies the Born amplitude by
///
/// ```text
/// αs/π · ∫₀¹ dx x(1−x) ln(1 − x(1−x) p²/m² − i0),
/// ```
///
/// for a time-like and a space-like `p²`, as a complex number per flow and helicity, at two
/// scales, on which it does not depend.
///
/// The one comparison with a closed form that has the finite parts of the mass terms, their
/// rational term and the finite part of the coupling's counterterm with its scale. Blind to
/// loops of more than two propagators and to the external gluons' `δZ`.
#[test]
fn a_massive_bubble_is_the_subtracted_vacuum_polarisation() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9202);
    let alpha_s = LOOP_SM.alpha_s().unwrap();
    let light = LoopContent::massless_coloured(&LOOP_SM);
    for (name, exchanged) in [("u u~ > d d~", 1), ("u d > u d", 2)] {
        let s = subprocess(name);
        let momenta = s.point(&mut rng);
        let p2 = match exchanged {
            1 => (momenta[0] + momenta[1]).m2(),
            _ => {
                let same = s.born.particles_out.iter().position(|p| *p == "u").unwrap();
                (momenta[0] - momenta[2 + same]).m2()
            }
        };
        let factor: Complex64 = [4.7, 173.0]
            .map(|m: f64| subtracted_bubble(p2 / (m * m)))
            .iter()
            .sum::<Complex64>()
            * (alpha_s / PI);
        for mu2 in [8100.0, 122_500.0] {
            let with = renormalised(name, &every());
            let without = renormalised(name, &light);
            let at = |a: &RenormalisedAmplitude| a.flow_amplitudes(&momenta, mu2).unwrap();
            let massive = difference(&at(&with), &at(&without));
            let jamps = with.loops().born_flows(&momenta);
            let expected: Vec<Laurent> = overlaps_with_flows(&s, &jamps)
                .into_iter()
                .map(|overlap| Laurent {
                    finite: overlap * factor,
                    ..Laurent::ZERO
                })
                .collect();
            let off: Vec<Laurent> = massive
                .iter()
                .zip(&expected)
                .map(|(&a, &b)| a - b)
                .collect();
            let error = size(&off) / size(&expected);
            println!("{name} p2 {p2:.1} mu2 {mu2}: factor {factor:.6}, off {error:.1e}");
            assert!(error < 1e-10, "{name}: {error:.1e}");
        }
    }
}

/// At a fixed `αs`, which does not run with the massive quarks, what their loops add does not
/// depend on the renormalisation scale: the logarithm in the bare loops' ultraviolet pole
/// cancels against those of the coupling's counterterm and of the external gluons' `δZ`.
///
/// Sees the scale handed to the counterterms, and `½δZ`, in the finite part. Blind to a term
/// without a logarithm of the scale, and where there are as many external gluons as powers of
/// `αs` (`u u~ > z g`) to both, as they cancel each other there.
#[test]
fn what_massive_loops_add_does_not_depend_on_the_scale() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9203);
    let light = LoopContent::massless_coloured(&LOOP_SM);
    for name in ["u u~ > z g", "u g > u g", "g g > g g", "u u~ > u u~"] {
        let momenta = subprocess(name).point(&mut rng);
        let (with, without) = (renormalised(name, &every()), renormalised(name, &light));
        let of = |mu2: f64| {
            let at = |a: &RenormalisedAmplitude| a.flow_amplitudes(&momenta, mu2).unwrap();
            difference(&at(&with), &at(&without))
        };
        let (low, high) = (of(100.0), of(1e6));
        let born = with.loops().born_flows(&momenta);
        let born = worst_of(born.values.iter().map(|j| j.norm()));
        let scale = born * LOOP_SM.alpha_s().unwrap() / (2.0 * PI);
        let off: Vec<Laurent> = low.iter().zip(&high).map(|(&a, &b)| a - b).collect();
        let error = size(&off) / scale;
        println!("{name}: {:.3e}, off {error:.1e}", size(&low) / scale);
        assert!(error < 1e-8, "{name}: {error:.1e}");
    }
}

/// What the quarks `quarks` add, per flow and helicity, to the amplitude without `b` and `t`,
/// over `αs/2π` and the largest flow of the Born; and the Born's overlaps over the latter.
fn added(
    name: &str,
    momenta: &[Momentum],
    mu2: f64,
    model: &EvaluatedModel,
    quarks: &[&str],
) -> (Vec<Laurent>, Vec<Complex64>) {
    let light = ["u", "d", "c", "s"];
    let of = |content: &LoopContent| {
        let whole = amplitude(name, model, content);
        let flows = whole.flow_amplitudes(momenta, mu2).unwrap();
        (flows, whole.loops().born_flows(momenta))
    };
    let (with, born) = of(&with_quarks(&[&light, quarks].concat()));
    let (without, _) = of(&with_quarks(&light));
    let overlaps = overlaps_with_flows(&subprocess(name), &born);
    let scale = worst_of(overlaps.iter().map(|o| o.norm()));
    let unit = LOOP_SM.alpha_s().unwrap() / (2.0 * PI) * scale;
    let added = difference(&with, &without);
    (
        added.iter().map(|&a| a * (1.0 / unit)).collect(),
        overlaps.iter().map(|o| o / scale).collect(),
    )
}

/// The processes the limits are taken on: a `Z` on the massive loop, and two to four gluons.
/// In the second and the third the massive loops reach only helicity configurations without
/// a Born.
const LIMITS: [&str; 4] = ["u u~ > z g", "u u~ > g g", "u g > u g", "g g > g g"];

/// A doublet much heavier than the energy decouples: what its loops add, per flow and
/// helicity, falls with the square of the masses, which stay in a fixed ratio.
///
/// This holds for a complete doublet: the axial part of a single quark's triangle does not
/// decouple. The two masses differ because with equal ones nothing at all is left for a `Z` on
/// the loop. It sees a finite constant wrong in any one of the massive rational terms,
/// counterterms and loops. Blind to what falls with the mass itself.
#[test]
fn a_heavy_doublet_decouples() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9204);
    for name in LIMITS {
        let momenta = subprocess(name).point(&mut rng);
        let at = |m: f64| {
            let model = with_masses(m, 2.0 * m);
            size(&added(name, &momenta, 8100.0, &model, &["b", "t"]).0)
        };
        let found = [1500.0, 3000.0, 6000.0].map(at);
        let falls = [found[0] / found[1], found[1] / found[2]];
        println!("{name}: {found:?}, by {falls:?}");
        assert!(found[0] < 0.2, "{name}: {found:?}");
        assert!((falls[0] - 4.0).abs() < 0.2, "{name}: {falls:?}");
        assert!((falls[1] - 4.0).abs() < 0.05, "{name}: {falls:?}");
    }
}

/// A quark much lighter than every invariant is one more massless flavour, per flow and
/// helicity, up to the logarithms of its mass that the definitions of `αs` and of the external
/// gluon leave: `αs/2π (n_g − n)/6 · ln(m²/μ²)` times the Born amplitude, with `αs` decoupled
/// from the massive quark and running with the massless one, and with the massless quark's
/// collinear pole in the place of `δZ` of a gluon.
///
/// Blind to a term that vanishes with the mass.
#[test]
fn a_light_quark_is_one_more_massless_flavour() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9205);
    let mu2 = 8100.0;
    for name in LIMITS {
        let momenta = subprocess(name).point(&mut rng);
        let (order, gluons) = strong_order_and_gluons(name);
        let at = |m: f64| added(name, &momenta, mu2, &with_masses(m, 173.0), &["b"]);
        let (massless, _) = at(0.0);
        let left = [4.0, 1.0].map(|m: f64| {
            let logarithms = (gluons - order) / 6.0 * (m * m / mu2).ln();
            let (massive, born) = at(m);
            let finite = (massive.iter().zip(&massless).zip(&born))
                .map(|((a, b), born)| (a.finite - b.finite - born * logarithms).norm());
            worst_of(finite)
        });
        println!("{name}: massless {:.3}, left {left:?}", size(&massless));
        assert!(left[0] < 2e-2, "{name}: {left:?}");
        assert!(left[1] < 0.2 * left[0], "{name}: {left:?}");
    }
}

/// The Ward identity of an external gluon with the massive loops in the amplitude, in all
/// three coefficients.
///
/// Every flavour is transverse by itself, so what this sees is the consistency of one
/// flavour's loops with its own rational terms and counterterms, mass terms included. Blind to
/// a gauge-invariant error and to `δZ`, which multiplies the Born and with it vanishes here.
#[test]
fn a_longitudinal_gluon_decouples_from_massive_loops() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9206);
    for (name, leg) in LONGITUDINAL {
        let whole = renormalised(name, &every());
        let momenta = subprocess(name).point(&mut rng);
        let mut parts = longitudinal_loops(whole.loops(), leg, &momenta, 8100.0);
        let alter = |external: &mut [WaveformSlot<f64>]| longitudinal(external, leg, &momenta);
        // The Born with this leg longitudinal, which the wavefunction constants multiply.
        let transverse = whole.loops().born_flows(&momenta);
        let born = FlowTable::new(
            transverse.n_flows,
            vec![Complex64::ZERO; transverse.values.len()],
        );
        let counterterms = whole.altered_counterterm_flows(&momenta, &born, 8100.0, &alter);
        parts.push(counterterms.unwrap());
        let left = cancellation(&parts);
        println!("{name} leg {leg}: {left:?}");
        assert!(
            left.iter().all(|&c| c < left_by_rounding(name)),
            "{name} leg {leg}: {left:?}"
        );
    }
}

#[derive(Deserialize)]
struct PoleTable {
    points: Vec<PolePoint>,
}

#[derive(Deserialize)]
struct PolePoint {
    process: String,
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    double_pole: f64,
    single_pole: f64,
    finite: f64,
}

/// The largest deviation from the interference of MadLoop accepted with massive loops, set by
/// `g g > g g`, where the finite parts differ by `1e-9`. That is MadLoop's: its values at two
/// scales miss the dependence on the scale that the poles fix by `5e-9`, where these miss it by
/// `1e-13`. Every other process agrees to `2e-12`.
const MADLOOP_HEAVY_TOLERANCE: f64 = 5e-9;

/// The renormalised amplitude with bottom and top loops has MadLoop's poles and its finite
/// part, at the 28 points of `validation/nlo/madloop_poles.json`, which has both quarks in the
/// loops; and the provider gives the same.
///
/// The three processes without a closed loop hold the rest in place. Blind to a single
/// helicity configuration and to everything the interference does not see.
#[test]
fn with_massive_loops_the_interference_is_madloops() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/madloop_poles.json");
    let table: PoleTable = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let engine = OneLoopProvider::with_quark_loops(COUNTERTERMS.clone(), QuarkLoops::Every);
    let mut names: Vec<&str> = table.points.iter().map(|p| &p.process[..]).collect();
    names.dedup();
    assert_eq!((names.len(), table.points.len()), (7, 28));
    let mut worst = [0.0_f64; 3];
    for name in names {
        let provided = engine.amplitude(&born(name), &LOOP_SM).unwrap();
        for point in table.points.iter().filter(|p| p.process == name) {
            let momenta: Vec<Momentum> = (point.momenta.iter())
                .map(|p| Momentum::new(p[0], p[1], p[2], p[3]))
                .collect();
            let v = provided.interference(&momenta, 1.0, point.mu_r * point.mu_r);
            let want = [point.double_pole, point.single_pole, point.finite];
            let scale = want.iter().fold(1.0_f64, |m, c| m.max(c.abs()));
            let got = [v.double_pole, v.single_pole, v.finite];
            let errors: [f64; 3] = std::array::from_fn(|i| (got[i] - want[i]).abs() / scale);
            println!("{name:14} mu {:7}: {got:?} off {errors:?}", point.mu_r);
            worst = std::array::from_fn(|i| worst_of([worst[i], errors[i]]));
        }
    }
    println!("worst {worst:?}");
    assert!(
        worst.iter().all(|&w| w < MADLOOP_HEAVY_TOLERANCE),
        "{worst:?}"
    );
}

#[derive(Deserialize)]
struct HeavyTable {
    alpha_s: f64,
    processes: Vec<HeavyProcess>,
}

#[derive(Deserialize)]
struct HeavyProcess {
    process: String,
    points: Vec<HeavyPoint>,
}

#[derive(Deserialize)]
struct HeavyPoint {
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    born_summed: f64,
    variants: std::collections::BTreeMap<String, HeavyValues>,
}

#[derive(Deserialize)]
struct HeavyValues {
    helicities: Vec<HeavyRow>,
}

#[derive(Deserialize)]
struct HeavyRow {
    h: Vec<i32>,
    born: f64,
    double_pole: f64,
    single_pole: f64,
    finite: f64,
}

/// At each helicity configuration with a Born, the renormalised amplitude with every quark in
/// the loops is MadLoop's in both poles and the finite part: with a massive bottom and top,
/// and with a massive top beside five massless flavours; and so is the decoupled one at the
/// same points. They go up to 5 TeV in the partonic energy.
///
/// With a lepton pair it sees the axial triangle and box off the `Z` peak and their
/// interference with the photon. Blind to an imaginary part, to a phase the amplitude shares
/// with its Born, and to the configurations without a Born. Each of these processes has as
/// many external gluons as powers of `αs`, so the logarithms of the scale and the finite parts
/// of the massive counterterms cancel in the sum: [`with_massive_loops_the_interference_is_madloops`]
/// has `g g > g g` for them.
///
/// A row is held to `1e-9` of the whole Born of its point and to `1e-7` of its own. The worst
/// are `1e-10` and `2e-8`, both in `g g > e+ e- u u~` at one point and the second in a row with
/// `7e-4` of the Born: rounding in the reduction of pentagons, which the decoupled amplitude
/// has there too.
#[test]
fn with_massive_loops_every_helicity_is_madloops() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/oneloop/madloop_heavy_loops.json");
    let table: HeavyTable = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(table.processes.len(), 7);
    let massless_b = without_b_mass();
    let variants = [
        ("massive_b_t", &*COUNTERTERMS, QuarkLoops::Every),
        ("massive_t", &massless_b, QuarkLoops::Every),
        ("nf4", &*COUNTERTERMS, QuarkLoops::MasslessOnly),
    ];
    let compare = |p: &HeavyProcess, (variant, loops, quarks): (&str, &LoopModel, QuarkLoops)| {
        let mut model = EvaluatedModel::from_model(loops.model().clone());
        model.set_alpha_s(table.alpha_s).unwrap();
        let engine = OneLoopProvider::with_quark_loops(loops.clone(), quarks);
        let whole = engine
            .admit(&trees(&p.process, loops.model()), &model)
            .unwrap();
        // Relative to the row's own Born, and to that of the point.
        let (mut of_row, mut of_sum) = ([0.0_f64; 3], [0.0_f64; 3]);
        assert_eq!(p.points.len(), 20, "{}", p.process);
        for point in &p.points {
            let momenta: Vec<Momentum> = (point.momenta.iter())
                .map(|p| Momentum::new(p[0], p[1], p[2], p[3]))
                .collect();
            let flows = whole.loops().born_flows(&momenta);
            let summed = whole.born_squared(&flows);
            assert!((summed / point.born_summed - 1.0).abs() < 1e-10);
            let found = whole
                .interference_by_helicity(&momenta, point.mu_r.powi(2))
                .unwrap();
            let rows = &point.variants[variant].helicities;
            assert_eq!(rows.len(), interfering(&flows).len());
            for row in rows {
                let configuration = whole.loops().helicities().iter().position(|h| *h == row.h);
                let value = found[configuration.unwrap()].value;
                let want = [row.double_pole, row.single_pole, row.finite];
                let size = want.iter().fold(1.0_f64, |m, c| m.max(c.abs()));
                let found = [value.double_pole, value.single_pole, value.finite];
                let off = |i: usize| (found[i] / row.born - want[i]).abs() / size;
                let share = row.born / point.born_summed;
                of_row = std::array::from_fn(|i| worst_of([of_row[i], off(i)]));
                of_sum = std::array::from_fn(|i| worst_of([of_sum[i], off(i) * share]));
            }
        }
        println!(
            "{:17} {variant}: {of_row:?}, by share of the Born {of_sum:?}",
            p.process
        );
        (of_row, of_sum)
    };
    let worst = std::sync::Mutex::new([0.0_f64; 2]);
    let jobs: Vec<_> = (table.processes.iter().rev())
        .flat_map(|p| variants.map(|v| (p, v)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&(p, variant)) = jobs.get(n) else {
                    break;
                };
                let (of_row, of_sum) = compare(p, variant);
                let mut worst = worst.lock().unwrap();
                worst[0] = worst_of(of_row.into_iter().chain([worst[0]]));
                worst[1] = worst_of(of_sum.into_iter().chain([worst[1]]));
            });
        }
    });
    let worst = worst.into_inner().unwrap();
    println!("worst {worst:?}");
    assert!(worst[0] < 1e-7 && worst[1] < 1e-9, "{worst:?}");
}

#[derive(Deserialize)]
struct TopTable {
    alpha_s: f64,
    processes: Vec<TopProcess>,
}

#[derive(Deserialize)]
struct TopProcess {
    process: String,
    points: Vec<TopPoint>,
}

#[derive(Deserialize)]
struct TopPoint {
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    born_summed: f64,
    helicities: Vec<HeavyRow>,
}

/// `loop_sm` with a massless bottom, every quark in the loops: the counterterms, the model
/// and the provider.
fn five_flavours() -> (EvaluatedModel, OneLoopProvider) {
    let loops = without_b_mass();
    let model = EvaluatedModel::from_model(loops.model().clone());
    (
        model,
        OneLoopProvider::with_quark_loops(loops, QuarkLoops::Every),
    )
}

/// With five massless flavours and the top, each helicity configuration is MadLoop's at two
/// scales: in `u u~ > d d~` and `g g > g g`, whose finite parts hold the logarithms and the
/// constants of the top's counterterms and the flavours the coupling runs with, which cancel
/// in every process of [`with_massive_loops_every_helicity_is_madloops`]; and with a massless
/// bottom outside, where the bottom and the top are on the closed loop too.
///
/// `b b~ > e+ e-` has no closed loop, and is there for the bottom as an external leg. Blind to
/// an imaginary part and to the configurations without a Born.
#[test]
fn with_five_flavours_and_the_top_every_helicity_is_madloops() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/oneloop/madloop_top_loops.json");
    let table: TopTable = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (mut model, engine) = five_flavours();
    model.set_alpha_s(table.alpha_s).unwrap();
    assert_eq!(table.processes.len(), 5);
    let mut worst = 0.0_f64;
    for p in &table.processes {
        let whole = engine
            .admit(&trees(&p.process, model.model()), &model)
            .unwrap();
        assert_eq!(p.points.len(), 8, "{}", p.process);
        let mut of_process = 0.0_f64;
        for point in &p.points {
            let momenta: Vec<Momentum> = (point.momenta.iter())
                .map(|p| Momentum::new(p[0], p[1], p[2], p[3]))
                .collect();
            let flows = whole.loops().born_flows(&momenta);
            assert!((whole.born_squared(&flows) / point.born_summed - 1.0).abs() < 1e-10);
            let found = whole
                .interference_by_helicity(&momenta, point.mu_r.powi(2))
                .unwrap();
            assert_eq!(point.helicities.len(), interfering(&flows).len());
            for row in &point.helicities {
                let configuration = whole.loops().helicities().iter().position(|h| *h == row.h);
                let value = found[configuration.unwrap()].value;
                let want = [row.double_pole, row.single_pole, row.finite];
                let size = want.iter().fold(1.0_f64, |m, c| m.max(c.abs()));
                let found = [value.double_pole, value.single_pole, value.finite];
                for (found, want) in found.iter().zip(want) {
                    of_process = worst_of([of_process, (found / row.born - want).abs() / size]);
                }
            }
        }
        println!("{:15}: {of_process:.1e}", p.process);
        worst = worst_of([worst, of_process]);
    }
    assert!(worst < MADLOOP_HEAVY_TOLERANCE, "{worst:.1e}");
}

/// The coupling runs with the five massless flavours and not with the top: between two
/// scales at a fixed `αs` the finite part moves by
///
/// ```text
/// L (c₁ + n (11/2 − n_l/3)) + L²/2 c₂,   L = ln(μ₂²/μ₁²),
/// ```
///
/// for a squared Born of order `αs^n`, the poles `c₂` and `c₁` at `μ₁`, and `n_l = 5`. That is
/// the scheme of an `αs` from a five-flavour density set above the bottom threshold.
///
/// A sixth flavour would move it by `n L/3` more. Blind to what does not depend on the scale.
#[test]
fn the_coupling_runs_with_five_flavours_beside_the_top() {
    let (model, engine) = five_flavours();
    let mut rng = ChaCha8Rng::seed_from_u64(0x9209);
    for (name, n) in [
        ("u u~ > d d~", 2.0),
        ("g g > g g", 2.0),
        ("g b > e+ e- b", 1.0),
    ] {
        let whole = engine.admit(&trees(name, model.model()), &model).unwrap();
        let momenta =
            Subprocess::over(&model, name, &LoopContent::massless_coloured(&model)).point(&mut rng);
        let born = whole.born_squared(&whole.loops().born_flows(&momenta));
        let at = |mu: f64| whole.interference(&momenta, mu * mu).unwrap().value;
        let (low, high) = (at(91.188), at(350.0));
        let log = 2.0 * (350.0_f64 / 91.188).ln();
        let shift = |flavours: f64| {
            let running = n * (11.0 / 2.0 - flavours / 3.0);
            let poles = [low.single_pole / born, low.double_pole / born];
            log * (poles[0] + running) + 0.5 * log * log * poles[1]
        };
        let moved = (high.finite - low.finite) / born;
        println!("{name}: {moved}, {} with five", shift(5.0));
        assert!(
            (moved - shift(5.0)).abs() < 1e-8 * moved.abs().max(1.0),
            "{name}"
        );
        assert!((moved - shift(6.0)).abs() > 0.1, "{name}");
    }
}

/// With a CKM matrix, under `loop_sm-ckm_no_b_mass`, the loops do not know which flavours the
/// `W` joins: `V/B` is that of a unit matrix, helicity by helicity, for the pairs within a
/// generation and across two, and the Born goes as `|V_ij|²`. Without a `W` nothing changes.
///
/// Sees a vertex or a counterterm the restriction drops, or couples with an element of the
/// matrix it should not. Blind to the values of the matrix.
#[test]
fn a_ckm_matrix_is_a_factor_of_the_born() {
    let (unit, engine) = five_flavours();
    let loops = loop_sm(SMRestrict::CkmNoBMass).unwrap();
    let mixed = EvaluatedModel::from_model(loops.model().clone());
    let engine_mixed = OneLoopProvider::with_quark_loops(loops, QuarkLoops::Every);
    let mut rng = ChaCha8Rng::seed_from_u64(0x920a);
    let momenta = Subprocess::over(
        &unit,
        "u d~ > e+ ve g",
        &LoopContent::massless_coloured(&unit),
    )
    .point(&mut rng);
    let at = |name: &str, model: &EvaluatedModel, engine: &OneLoopProvider| {
        let whole = engine.admit(&trees(name, model.model()), model).unwrap();
        let born = whole.born_squared(&whole.loops().born_flows(&momenta));
        let found = whole.interference_by_helicity(&momenta, 8100.0).unwrap();
        let ratios: Vec<f64> = found.iter().map(|v| v.value.finite / born).collect();
        (born, ratios)
    };
    let element = |name: &str| mixed.param_values[name].norm_sqr();
    for (name, like, factor) in [
        ("u d~ > e+ ve g", "u d~ > e+ ve g", element("CKM1x1")),
        ("u s~ > e+ ve g", "u d~ > e+ ve g", element("CKM1x2")),
        ("c d~ > e+ ve g", "u d~ > e+ ve g", element("CKM2x1")),
        ("c b~ > e+ ve g", "u d~ > e+ ve g", element("CKM2x3")),
        ("u u~ > e+ e- g", "u u~ > e+ e- g", 1.0),
        ("b b~ > e+ e- g", "b b~ > e+ e- g", 1.0),
    ] {
        let (born, found) = at(name, &mixed, &engine_mixed);
        let (born_unit, want) = at(like, &unit, &engine);
        println!(
            "{name}: Born {:e} of a unit matrix's, |V|^2 {factor:e}",
            born / born_unit
        );
        assert!(
            factor > 1e-6 && (born / born_unit / factor - 1.0).abs() < 1e-10,
            "{name}"
        );
        let off = worst_of(found.iter().zip(&want).map(|(a, b)| (a - b).abs()));
        assert!(off < 1e-8, "{name}: {off:.1e}");
        assert!(want.iter().any(|v| v.abs() > 1.0));
    }
}

/// The provider has the massive loops when asked for them and not else, and with them a
/// massless bottom has its partner, so that a `Z` on a closed loop is not refused.
#[test]
fn the_provider_has_the_quark_loops_it_is_asked_for() {
    let massless_b = without_b_mass();
    let model = EvaluatedModel::from_model(massless_b.model().clone());
    let set = trees("u u~ > z g", model.model());
    let of = |quarks| OneLoopProvider::with_quark_loops(massless_b.clone(), quarks);
    assert!(matches!(
        of(QuarkLoops::MasslessOnly).admit(&set, &model),
        Err(LoopAmplitudeRefusal::AxialAnomaly { .. })
    ));
    let complete = of(QuarkLoops::Every).admit(&set, &model).unwrap();
    let triangles = |whole: &RenormalisedAmplitude| whole.loops().n_diagrams();
    let light = of(QuarkLoops::MasslessOnly);
    let set = born("u u~ > z g");
    let count = |engine: &OneLoopProvider| triangles(&engine.admit(&set, &LOOP_SM).unwrap());
    let engine = OneLoopProvider::new(COUNTERTERMS.clone());
    let all = OneLoopProvider::with_quark_loops(COUNTERTERMS.clone(), QuarkLoops::Every);
    // Two directions for each of the bottom and the top.
    assert_eq!(count(&all), count(&engine) + 4);
    assert_eq!(triangles(&complete), count(&all));
    assert!(light.admit(&set, &LOOP_SM).is_err(), "another model");

    let refused = all.admit(&born("u u~ > t t~"), &LOOP_SM).unwrap_err();
    assert!(matches!(
        refused,
        LoopAmplitudeRefusal::Enumeration(LoopRefusal::MassiveColouredLeg { .. })
    ));
}

/// What the loops of the bottom and the top are in `p p > e+ e- j`: per channel, at a lepton
/// pair of a given mass and a jet of a given transverse momentum at 90° in the partonic frame,
/// integrated over the directions of the leptons. Those enter the integrand to second degree,
/// so the six directions along the axes integrate it exactly.
#[test]
#[ignore = "a measurement: prints a table and asserts nothing"]
fn how_large_the_massive_loops_are_beside_a_jet() {
    let unit = LOOP_SM.alpha_s().unwrap() / (2.0 * PI);
    let light = LoopContent::massless_coloured(&LOOP_SM);
    println!("process, m_ll, pT, sqrt(s): V(b, t)/V - 1, of it b alone; (V(b, t) - V) as/2pi/B");
    for name in [
        "u u~ > e+ e- g",
        "d d~ > e+ e- g",
        "g u > e+ e- u",
        "g d > e+ e- d",
    ] {
        let every = renormalised(name, &every());
        let bottom = renormalised(name, &with_quarks(&["u", "d", "c", "s", "b"]));
        let none = renormalised(name, &light);
        for (m_ll, pt) in [
            (60.0_f64, 30.0_f64),
            (91.188, 20.0),
            (91.188, 50.0),
            (91.188, 100.0),
            (91.188, 200.0),
            (91.188, 500.0),
            (91.188, 1500.0),
            (400.0, 100.0),
        ] {
            let energy = pt.hypot(m_ll);
            let e = 0.5 * (pt + energy);
            let mut sums = [0.0; 4];
            for direction in 0..6 {
                let mut n = [0.0; 3];
                n[direction / 2] = if direction % 2 == 0 { 1.0 } else { -1.0 };
                let pair = [0.5, -0.5].map(|sign| {
                    let [x, y, z] = n.map(|c| sign * m_ll * c);
                    Momentum::new(0.5 * m_ll, x, y, z)
                });
                let (gamma, boost) = (energy / m_ll, pt / m_ll);
                let boosted = pair.iter().map(|p| {
                    let (e, x) = (
                        gamma * p.e() + boost * p.px(),
                        gamma * p.px() + boost * p.e(),
                    );
                    Momentum::new(e, x, p.py(), p.pz())
                });
                let mut momenta = vec![
                    Momentum::new(e, 0.0, 0.0, e),
                    Momentum::new(e, 0.0, 0.0, -e),
                ];
                momenta.extend(boosted);
                momenta.push(Momentum::new(pt, -pt, 0.0, 0.0));
                let of = |whole: &RenormalisedAmplitude| {
                    whole
                        .interference(&momenta, m_ll * m_ll)
                        .unwrap()
                        .value
                        .finite
                };
                sums[0] += none.born_squared(&none.loops().born_flows(&momenta));
                for (sum, whole) in sums[1..].iter_mut().zip([&none, &bottom, &every]) {
                    *sum += of(whole);
                }
            }
            let [born, without, with_bottom, with] = sums;
            println!(
                "{name}, {m_ll}, {pt}, {:.0}: {:.2e}, {:.2e}; {:.2e} (V/B {:.3})",
                2.0 * e,
                with / without - 1.0,
                with_bottom / without - 1.0,
                (with - without) / born * unit,
                without / born,
            );
        }
    }
}

/// What the massive loops cost.
#[test]
#[ignore = "a measurement: prints a table and asserts nothing"]
fn how_long_the_massive_loops_take() {
    const POINTS: usize = 5;
    let light = LoopContent::massless_coloured(&LOOP_SM);
    println!("process: ms/point without, with; the bound with");
    for name in PROCESSES.iter().chain(&WITH_PENTAGONS) {
        let mut rng = ChaCha8Rng::seed_from_u64(0x9208);
        let s = subprocess(name);
        let points: Vec<_> = (0..POINTS).map(|_| s.point(&mut rng)).collect();
        let [(without, _), (with, bound)] = [&light, &every()].map(|content| {
            let whole = renormalised(name, content);
            let start = std::time::Instant::now();
            let bounds = points.iter().map(|p| {
                let found = whole.interference(p, 8100.0).unwrap();
                found.error / found.value.finite.abs()
            });
            let bound = worst_of(bounds);
            (start.elapsed().as_secs_f64() * 1e3 / POINTS as f64, bound)
        });
        println!("{name:14}: {without:.3}, {with:.3}; {bound:.1e}");
    }
}
