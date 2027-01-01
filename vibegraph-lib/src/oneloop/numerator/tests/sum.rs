//! The sum done inside the walk, against the walks added up.

use std::sync::Arc;

use super::*;
use crate::oneloop::numerator::sum::WalkSum;

/// The external legs at each loop vertex, sorted, and the lines round the loop: the
/// diagrams that agree in them can be summed in one passage.
type Shape = (Vec<Vec<usize>>, String);

fn by_shape(process: &str, model: &EvaluatedModel) -> (Vec<Leg>, Vec<Vec<Arc<LoopWalk>>>) {
    shaped(loops(process, model), model)
}

fn shaped(
    diagrams: Vec<LoopDiagram>,
    model: &EvaluatedModel,
) -> (Vec<Leg>, Vec<Vec<Arc<LoopWalk>>>) {
    let mut shapes: BTreeMap<Shape, Vec<Arc<LoopWalk>>> = BTreeMap::new();
    for diagram in &diagrams {
        let walk = LoopWalk::compile(diagram, model).unwrap();
        let mut legs = walk.entering.clone();
        legs.iter_mut().for_each(|l| l.sort_unstable());
        let shape = (legs, format!("{:?}", walk.lines()));
        shapes.entry(shape).or_default().push(Arc::new(walk));
    }
    (diagrams[0].legs().to_vec(), shapes.into_values().collect())
}

/// The sum with independent random complex weights for every configuration, diagram and
/// chain is the sum of the [`LoopWalk::evaluate`] numerators with those weights,
/// coefficient by coefficient, for every loop of the census and for massive ones. A second sum over a part of
/// the configurations reuses the steps of the first. Both with the steps' tables and with
/// steps from the kernels.
///
/// Every pair of steps taken for the same and every merged partial product enters with
/// weights that do not know of it, so a false one shows, and so does a wrong entry of a
/// table. Blind to steps that are the same
/// and were not recognised, which cost time only, and to everything inside a vertex, which
/// the two share.
#[test]
fn the_sum_in_the_walk_is_the_sum_of_the_walks() {
    let model = model();
    let mut rng = ChaCha8Rng::seed_from_u64(0x9018);
    let mut worst = 0.0f64;
    let massive = WITH_MASSIVE_LOOPS.map(|p| (p, massive_loops(p, &model)));
    let cases = PROCESSES.iter().map(|&p| (p, loops(p, &model)));
    for (process, diagrams) in cases.chain(massive) {
        let (legs, shapes) = shaped(diagrams, &model);
        let momenta = point(&legs, &model, &mut rng);
        let helicities = shuffled_helicities(&legs, &model, &mut rng);
        let (all, some): (Vec<usize>, Vec<usize>) = (
            (0..helicities.len()).collect(),
            (0..helicities.len()).step_by(3).collect(),
        );
        let mut most = 0;
        for walks in shapes {
            most = most.max(walks.len());
            let tabulated = WalkSum::compile(walks.clone(), &helicities, &model);
            assert!(tabulated.rank() <= walks[0].lines().len());
            for sum in [tabulated.clone(), tabulated.without_tables()] {
                let bound = sum.bind(&model, &momenta, &all, &|walk, h| {
                    walk.external_wavefunctions(&model, &momenta, &helicities[h])
                });
                for rows in [&all, &some] {
                    let mut weight = BTreeMap::new();
                    let mut expected = Numerator::zero(sum.rank());
                    let mut size = 0.0f64;
                    for &h in rows {
                        for (d, walk) in walks.iter().enumerate() {
                            let integrand = walk.evaluate(&model, &momenta, &helicities[h]);
                            for (c, numerator) in integrand.numerators.iter().enumerate() {
                                let w = Complex64::new(rng.random(), rng.random());
                                weight.insert((h, d, c), w);
                                expected.add_scaled(w, numerator);
                                // Degrees differ in dimension: compare at a momentum of 100.
                                size += largest_term(numerator);
                            }
                        }
                    }
                    let got = bound.sum(rows, |h, d, c| weight[&(h, d, c)]);
                    let mut difference = got;
                    difference.add_scaled(-Complex64::ONE, &expected);
                    let error = largest_term(&difference) / size;
                    if size == 0.0 {
                        assert_eq!(largest_term(&got), 0.0);
                        continue;
                    }
                    assert!(error < 1e-12, "{process}: {error:.1e}");
                    worst = worst_of([worst, error]);
                }
            }
        }
        println!("{process}: up to {most} diagrams in a sum");
    }
    println!("worst {worst:.1e}");
}

/// The largest term of the polynomial at a loop momentum with components of 100 GeV.
fn largest_term(numerator: &Numerator) -> f64 {
    let monomials = affine::monomials(numerator.rank());
    let size = |m: &Vec<usize>| numerator.coefficient(m).norm() * 100f64.powi(m.len() as i32);
    worst_of(monomials.iter().map(size))
}

/// Flavours of a closed quark loop with the same couplings are walked once, and a gluon
/// attached to a box has a step for each of its helicities.
#[test]
fn equal_steps_are_taken_once() {
    let model = model();
    let (legs, shapes) = by_shape("g g > g g", &model);
    let helicities: Vec<Vec<i32>> = (0..16)
        .map(|h| {
            (0..4)
                .map(|leg| if h >> leg & 1 == 1 { 1 } else { -1 })
                .collect()
        })
        .collect();
    assert_eq!(legs.len(), 4);
    let mut quark_boxes = 0;
    for walks in shapes {
        let quarks = walks[0]
            .lines()
            .iter()
            .all(|l| matches!(l, Line::Quark { .. }));
        let sum = WalkSum::compile(walks.clone(), &helicities, &model);
        if walks[0].lines().len() == 4 {
            assert_eq!(sum.steps(), [2; 4], "{:?}", walks[0].lines());
            if quarks {
                assert!(walks.len().is_multiple_of(MASSLESS_FLAVOURS as usize));
                quark_boxes += 1;
            }
        }
    }
    assert!(quark_boxes > 0);
}
