//! Higgs bosons from gluons and quarks through the top loop, which is massive and has a
//! Yukawa coupling, compared with
//!
//! * the closed form of the triangle of `g g > h`;
//! * MadLoop's complex amplitudes per helicity configuration and colour structure;
//! * zero, with a gluon's polarisation replaced by its momentum;
//! * the tree-level squares of the effective vertex `(αs/12πv) h G G`, for a heavy top.

use super::*;
use crate::helas::color::tensor::TensorKind;

/// The model at the parameters of the bank, with these masses of the top and the Higgs.
/// Neither of them has a width, and the Yukawa coupling is that of the top's mass.
fn model_with(top: f64, higgs: f64) -> EvaluatedModel {
    let mut model = MODEL.clone();
    for (name, value) in [
        ("aS", 0.118),
        ("aEWM1", 132.507),
        ("Gf", 1.16639e-5),
        ("MZ", 91.188),
        ("MT", top),
        ("ymt", top),
        ("MH", higgs),
        ("WT", 0.0),
        ("WH", 0.0),
    ] {
        model.recompute(name, value.into()).unwrap();
    }
    model
}

const TOP: f64 = 173.2;
const HIGGS: f64 = 125.0;

/// The vacuum expectation value at the parameters of [`model_with`].
fn v() -> f64 {
    (2f64.sqrt() * 1.16639e-5).sqrt().recip()
}

fn top_induced(process: &str, model: &EvaluatedModel) -> InducedAmplitude {
    let external = process.split(' ').filter(|name| *name != ">");
    let higgses = external.clone().filter(|name| *name == "h").count() as i64;
    let orders = orders(external.count() as i64 - higgses, higgses);
    let content = LoopContent::every_coloured(model.model());
    InducedAmplitude::compile(&legs(process), &orders, &COUNTERTERMS, model, &content).unwrap()
}

/// The form factor of the triangle, which is one for a heavy top: `3/2 τ (1 + (1−τ) f(τ))`
/// with `τ = 4m_t²/m_h²`.
fn form_factor(top: f64, higgs: f64) -> Complex64 {
    let tau = 4.0 * (top / higgs).powi(2);
    let f = if tau >= 1.0 {
        Complex64::from(tau.sqrt().recip().asin().powi(2))
    } else {
        let root = (1.0 - tau).sqrt();
        let log = Complex64::new(((1.0 + root) / (1.0 - root)).ln(), -PI);
        -0.25 * log * log
    };
    1.5 * tau * (1.0 + (1.0 - tau) * f)
}

#[derive(Deserialize)]
struct Table {
    processes: Vec<TableProcess>,
}

#[derive(Deserialize)]
struct TableProcess {
    process: String,
    average_and_symmetry_factor: f64,
    diagrams: BTreeMap<String, usize>,
    colour_structures: Vec<String>,
    points: Vec<TablePoint>,
}

#[derive(Deserialize)]
struct TablePoint {
    m_h: Option<f64>,
    momenta: Vec<[f64; 4]>,
    squared_summed: f64,
    helicities: Vec<TableRow>,
}

#[derive(Deserialize)]
struct TableRow {
    h: Vec<i32>,
    squared: f64,
    flows: Vec<[f64; 2]>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/oneloop/madloop_higgs_top_loop.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
});

fn table(process: &str) -> &'static TableProcess {
    let found = TABLE.processes.iter().find(|p| p.process == process);
    let found = found.unwrap();
    assert_eq!(found.points.len(), 30);
    found
}

fn momenta_of(point: &TablePoint) -> Vec<Momentum> {
    (point.momenta.iter())
        .map(|&[e, x, y, z]| Momentum::new(e, x, y, z))
        .collect()
}

/// `Tr(1,2)` or `T(1,4,2)` as a colour structure.
fn structure(name: &str) -> ImmutableString {
    let (kind, labels) = name.trim_end_matches(')').split_once('(').unwrap();
    let kind = match kind {
        "Tr" => TensorKind::Tr,
        "T" => TensorKind::T,
        other => panic!("{other}"),
    };
    vec![(
        kind,
        labels.split(',').map(|l| l.parse().unwrap()).collect(),
    )]
}

/// How far a process is from the table, each the largest over its points.
#[derive(Debug, Default)]
struct Deviation {
    /// Of the complex amplitudes, relative to the norm of the amplitude over all
    /// configurations and colours, over [`rounding`].
    of_bound: f64,
    /// The same without the bound.
    linear: f64,
    /// Of `Σ|A|²`.
    summed: f64,
    /// Of one configuration's `Σ_colours |A|²`, for those above a millionth of the sum.
    row: f64,
    /// Points without a value of the sum.
    absent: usize,
}

/// What rounding may leave of an amplitude of two partons, a Higgs and one parton, relative
/// to its norm. As for the massless box, the reduction divides by a Gram determinant
/// that is `2x` of its terms, with `x = p_T²/ŝ`, once per rank; the rank of a box with one
/// Yukawa vertex is three, for the trace needs one mass.
fn rounding(momenta: &[Momentum], rank: i32) -> f64 {
    if momenta.len() < 4 {
        return 1e-10;
    }
    1e-10 + 10.0 * f64::EPSILON * transverse(momenta).powi(-rank)
}

/// Every complex amplitude of `process` against the table.
///
/// MadLoop's amplitude is this one times one phase, the same for every point, helicity
/// configuration and colour structure: both sides use the wavefunctions of HELAS. It is
/// measured once, from the largest amplitude of the first point, and has to be `i` or `-i`.
///
/// With three outgoing particles it is one phase for each pair of incoming helicities at each
/// point. MadLoop adjusts the momenta it is given in their last digits (`ImprovePSPoint`),
/// which leaves an incoming gluon a transverse momentum of a few roundings and turns its
/// helicity states about the beam by whatever angle that has.
fn against_the_table(process: &str) -> Deviation {
    let table = table(process);
    // Two Yukawa vertices leave the trace of the box all four powers of its momentum.
    let rank = if process == "g g > h h" { 4 } else { 3 };
    let mut phase = None;
    let mut worst = Deviation::default();
    let whole = top_induced(process, &model_with(TOP, HIGGS));
    assert_eq!(whole.n_diagrams(), table.diagrams["loop"], "{process}");
    let external = whole.external_particles();
    let identical = if external.len() > 3 && external[2] == external[3] || external.len() > 4 {
        2.0
    } else {
        1.0
    };
    assert_eq!(
        identical / whole.average(),
        table.average_and_symmetry_factor
    );
    let product: Vec<Vec<f64>> = (whole.basis.iter())
        .map(|ours| {
            let with = |name: &String| {
                let q = try_cf_entry(ours, &structure(name)).unwrap();
                *q.numer() as f64 / *q.denom() as f64
            };
            table.colour_structures.iter().map(with).collect()
        })
        .collect();
    for point in &table.points {
        let other = point
            .m_h
            .map(|m_h| top_induced(process, &model_with(TOP, m_h)));
        let amplitude = other.as_ref().unwrap_or(&whole);
        let momenta = momenta_of(point);
        let found = amplitude.flow_amplitudes(&momenta, 1e4).unwrap();
        let norm = point.squared_summed.sqrt();
        assert_eq!(point.helicities.len(), amplitude.helicities().len());
        // Overlaps with the structures here, of the amplitude there.
        let expected: Vec<Vec<Complex64>> = (amplitude.helicities().iter())
            .map(|h| {
                let row = point.helicities.iter().find(|row| row.h == *h).unwrap();
                let flows = row.flows.iter().map(|&[re, im]| Complex64::new(re, im));
                let flows: Vec<_> = flows.collect();
                let overlap = |line: &Vec<f64>| line.iter().zip(&flows).map(|(c, a)| a * c).sum();
                product.iter().map(overlap).collect()
            })
            .collect();
        let pairs = |h: usize| {
            let found = found.flows(h).iter().map(|a| a.value.finite);
            found.zip(expected[h].iter().copied())
        };
        let measured = |rows: &[usize]| {
            let pairs = rows.iter().flat_map(|&h| pairs(h));
            let (found, expected) = pairs
                .max_by(|a, b| a.1.norm().total_cmp(&b.1.norm()))
                .unwrap();
            let ratio = expected / found;
            ratio / ratio.norm()
        };
        let mut blocks: Vec<Vec<usize>> = vec![(0..expected.len()).collect()];
        if momenta.len() > 4 {
            let of = |h: usize| &amplitude.helicities()[h][..2];
            blocks = (0..expected.len())
                .map(|first| {
                    (0..expected.len())
                        .filter(|&h| of(h) == of(first))
                        .collect()
                })
                .collect();
            blocks.dedup();
            let phases: Vec<_> = blocks.iter().map(|rows| measured(rows)).collect();
            assert_eq!(phases.len(), 4);
            // The turns of a configuration and of its opposite cancel.
            for (one, opposite) in [(0, 3), (1, 2)] {
                let square = phases[one] * phases[opposite];
                assert!((square + 1.0).norm() < 1e-6, "{process}: {phases:?}");
            }
        }
        let linear = worst_of(blocks.iter().flat_map(|rows| {
            let phase = if blocks.len() > 1 {
                measured(rows)
            } else {
                *phase.get_or_insert_with(|| measured(rows))
            };
            let pairs = rows.iter().flat_map(|&h| pairs(h));
            pairs.map(move |(a, b)| (a * phase - b).norm() / norm)
        }));
        worst.linear = worst.linear.max(linear);
        worst.of_bound = worst_of([worst.of_bound, linear / rounding(&momenta, rank)]);
        match amplitude.squared_by_helicity(&momenta) {
            Ok(squared) => {
                let sum = squared.iter().sum::<f64>() / point.squared_summed - 1.0;
                worst.summed = worst_of([worst.summed, sum.abs()]);
                let rows = squared.iter().zip(amplitude.helicities());
                let off = rows.filter_map(|(value, h)| {
                    let row = point.helicities.iter().find(|row| row.h == *h).unwrap();
                    (row.squared > 1e-6 * point.squared_summed)
                        .then(|| (value / row.squared - 1.0).abs())
                });
                worst.row = worst_of(off.chain([worst.row]));
            }
            Err(InducedPointError::Inaccurate { .. }) => worst.absent += 1,
            Err(other) => panic!("{process}: {other}"),
        }
    }
    println!("{process}: {phase:.3?} times ours, {worst:?}");
    if let Some(phase) = phase {
        assert!((phase * phase + 1.0).norm() < 1e-9, "{process}: {phase}");
    }
    worst
}

/// `g g > h` has the closed form of the triangle for Higgs masses from 10 GeV to 5 TeV, and
/// is MadLoop's, as a complex number per helicity configuration.
///
/// Fixes the Yukawa coupling, the colour factor, the rational term and the sign of the
/// absorptive part above `2m_t`. Blind to boxes, and to the average over the incoming states.
#[test]
fn two_gluons_make_a_higgs_by_the_closed_form_of_the_triangle() {
    for point in &table("g g > h").points {
        let higgs = point.m_h.unwrap();
        let model = model_with(TOP, higgs);
        let amplitude = top_induced("g g > h", &model);
        let coupling = 0.118 * higgs * higgs / (6.0 * PI * v());
        let form = form_factor(TOP, higgs);
        let momenta = momenta_of(point);
        let found = amplitude.squared(&momenta).unwrap();
        let expected = 16.0 * coupling.powi(2) * form.norm_sqr();
        assert!((found / expected - 1.0).abs() < 1e-10, "{higgs}: {found}");
        // Twice the coefficient of Tr(1,2), whose square over colours is two.
        let flows = amplitude.flow_amplitudes(&momenta, 1e4).unwrap();
        let equal = (amplitude.helicities().iter()).position(|h| h[0] == -1 && h[1] == -1);
        let ours = flows.flows(equal.unwrap())[0].value.finite;
        let ratio = ours / (form * coupling);
        let unit = ratio / ratio.norm();
        assert!(
            (unit.powi(2).im).abs() < 1e-10,
            "the phase {unit} of {higgs} GeV is not the one of the form factor"
        );
    }
    let off = against_the_table("g g > h");
    assert!(off.of_bound < 1.0 && off.absent == 0, "{off:?}");
}

/// The amplitudes of Higgs and jet, as complex numbers per helicity configuration and colour
/// structure, are MadLoop's at 30 points each from threshold to several TeV.
///
/// One sign is left free for each process, over all of its points. Blind to it, and to
/// what the comparison shares: the model's Feynman rules and rational terms.
#[test]
fn a_higgs_and_a_parton_are_the_ones_of_madloop() {
    for process in ["g g > h g", "g u > h u", "u u~ > h g"] {
        let off = against_the_table(process);
        assert!(off.of_bound < 1.0, "{process}: {off:?}");
        assert!(off.absent <= 1, "{process}: {off:?}");
    }
}

/// The poles cancel between the diagrams, and the amplitude vanishes with a gluon's
/// polarisation replaced by its momentum, which it does not without the rational terms.
///
/// Blind to an overall factor.
#[test]
fn a_higgs_from_the_top_loop_is_finite_and_transverse() {
    let model = model_with(TOP, HIGGS);
    for (process, gluons) in [
        ("g g > h g", &[0usize, 1, 3][..]),
        ("g u > h u", &[0]),
        ("u u~ > h g", &[3]),
    ] {
        let amplitude = top_induced(process, &model);
        let momenta = momenta_of(&table(process).points[10]);
        let flows = amplitude.flow_amplitudes(&momenta, 1e4).unwrap();
        let size = norm(&amplitude, &flows);
        let pole = |a: &Estimate| a.value.single_pole.norm() + a.value.double_pole.norm();
        let poles = worst_of(flows.values.iter().map(pole)) / size;
        println!("{process}: poles {poles:.1e}");
        assert!(poles < 1e-10, "{process}: {poles:e}");
        for &leg in gluons {
            let alter = |external: &mut [WaveformSlot<f64>]| longitudinal(external, leg, &momenta);
            let whole = amplitude.altered_flow_amplitudes(&momenta, 1e4, &alter);
            let loops = amplitude.loop_flows(&momenta, 1e4, &alter).unwrap();
            let loops = FlowTable::new(amplitude.n_flows(), loops);
            let left = norm(&amplitude, &whole.unwrap()) / size;
            let without = norm(&amplitude, &loops) / size;
            println!("{process} leg {leg}: {left:.1e}, without the rational terms {without:.1e}");
            assert!(left < 1e-9 && without > 1e-2, "{process} leg {leg}");
        }
    }
}

/// `Σ_colours,spins |A|²` at tree level with the vertex `(αs/12πv) h G G`, from `s`, `t`, `u`
/// of the legs in the order of the process, all with incoming momenta.
///
/// The factors are those of the soft and the collinear limit, where the squares become
/// `4 (αs/3πv)² m_h⁴` of `g g > h` times `4 C_A g² s/(tu)` and the splitting function of a
/// quark to a gluon.
fn effective(process: &str, momenta: &[Momentum]) -> f64 {
    let s = (momenta[0] + momenta[1]).m2();
    let t = (momenta[0] - momenta[3]).m2();
    let u = (momenta[1] - momenta[3]).m2();
    let vertex = 0.118 / (3.0 * PI * v());
    let common = 4.0 * PI * 0.118 * vertex * vertex;
    let sum = |powers: &[f64]| powers.iter().map(|x| x.powi(4)).sum::<f64>();
    common
        * match process {
            "g g > h g" => 24.0 * sum(&[s, t, u, HIGGS * HIGGS]) / (s * t * u),
            "u u~ > h g" => 4.0 * (t * t + u * u) / s,
            // The quark is the legs 1 and 3, whose invariant is u.
            "g u > h u" => -4.0 * (s * s + t * t) / u,
            other => panic!("{other}"),
        }
}

/// For a heavy top the summed squares tend to those of the effective vertex, the difference
/// falling as `1/m_t²`.
///
/// Fixes the normalisation of the amplitudes without another program: the couplings, the
/// colour and the factors of the loop. Blind to everything that vanishes with `1/m_t`.
#[test]
fn a_heavy_top_leaves_the_effective_vertex() {
    for process in ["g g > h g", "g u > h u", "u u~ > h g"] {
        let momenta = momenta_of(&table(process).points[4]);
        let off = [1500.0, 3000.0, 6000.0].map(|top| {
            let amplitude = top_induced(process, &model_with(top, HIGGS));
            amplitude.squared(&momenta).unwrap() / effective(process, &momenta) - 1.0
        });
        let falls = [off[0] / off[1], off[1] / off[2]];
        println!("{process}: {off:?}, falling by {falls:.3?}");
        assert!(off[2].abs() < 2e-3, "{process}: {off:?}");
        assert!(
            falls.iter().all(|f| (f - 4.0).abs() < 0.2),
            "{process}: {falls:?}"
        );
    }
}

/// Two Yukawa vertices, and a loop of five propagators: the same comparison for the two
/// processes of the table that no cross section here needs.
#[test]
fn two_higgses_are_the_ones_of_madloop() {
    let off = against_the_table("g g > h h");
    // One point has 50 GeV of transverse momentum at 3.5 TeV, and there no digit is left.
    assert!(off.of_bound < 1.0 && off.absent <= 1, "{off:?}");
    assert!(off.summed < 1e-5, "{off:?}");
}

#[test]
fn a_higgs_and_two_gluons_are_the_ones_of_madloop() {
    let off = against_the_table("g g > h g g");
    assert!(off.linear < 1e-6 && off.absent <= 1, "{off:?}");
}

/// What a point of each subprocess costs. Prints and holds no bound: for a build with
/// optimisation.
#[test]
#[ignore = "a timing, to be run by name in an optimised build"]
fn the_cost_of_a_point_with_the_top() {
    let model = model_with(TOP, HIGGS);
    for process in [
        "g g > h g",
        "g u > h u",
        "u u~ > h g",
        "g g > h h",
        "g g > h g g",
    ] {
        let amplitude = top_induced(process, &model);
        let points: Vec<_> = table(process).points.iter().map(momenta_of).collect();
        let start = std::time::Instant::now();
        for p in &points {
            std::hint::black_box(amplitude.squared(p).ok());
        }
        println!(
            "{process}: {} diagrams, {} topologies: {:.0} us a point",
            amplitude.n_diagrams(),
            amplitude.n_topologies(),
            start.elapsed().as_secs_f64() / points.len() as f64 * 1e6
        );
    }
}
