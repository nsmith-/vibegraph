//! The concrete subprocesses a process line's legs expand to, one per distinct
//! particle content.
//!
//! Each leg takes each of its particles independently, so a line describes the
//! product of its incoming legs' assignments with its outgoing legs', and two
//! candidates are the same subprocess when each side has the same unordered
//! content. That condition is one on each side separately: a candidate is the
//! first of its content in the product's order exactly when its incoming half is
//! the first of its content among the incoming assignments and its outgoing half
//! among the outgoing ones. So each side is expanded and deduplicated on its own
//! ([`Side`]), and the product is walked over the survivors only
//! (`p p > l+ vl j j j j`: 66 × 9 009 pairs for 15 944 049 candidates), in the
//! order the whole product would reach them.

use std::collections::HashMap;

use super::resolve::ResolveError;
use super::{concrete_polarization, LegPolarization};
use crate::ufo::particles::ParticleId;
use crate::ufo::UFOModel;

/// One particle choice of one leg.
#[derive(Clone, Copy)]
enum Choice {
    /// The leg's identity: an index into the side's distinct
    /// (particle, helicities) pairs.
    Leg(usize),
    /// A polarized leg with no helicity left on this particle.
    Dropped,
    /// A polarization this particle refuses.
    Refused,
}

/// One concrete assignment of one side's legs, the first of its content.
pub(super) struct Combination {
    /// Its place in product order, from 0.
    pub(super) index: usize,
    pub(super) names: Vec<String>,
    /// Per leg, a polarized leg's helicities on its particle.
    pub(super) polarizations: Vec<Option<Vec<i32>>>,
    /// The particles' electric charges, summed in leg order.
    pub(super) charge: f64,
    /// The model's ids of the particles, or `None` if it does not know one.
    pub(super) ids: Option<Vec<ParticleId>>,
    /// Whether a later combination is this one with its two legs exchanged, and
    /// a different state from it: on the incoming side, the other beam ordering.
    pub(super) exchanged: bool,
}

/// One side of a process line: its leg combinations in product order, last leg
/// fastest, with each content's first one kept.
pub(super) struct Side {
    /// How many combinations the legs' particles make.
    pub(super) total: usize,
    /// How many have a polarized leg left without a helicity.
    pub(super) dropped: usize,
    /// The first combination of each content, in product order.
    pub(super) kept: Vec<Combination>,
    /// The refusal of the first combination with a refused polarization. The
    /// expansion stops there, so `kept` holds the combinations before it.
    pub(super) refused: Option<ResolveError>,
}

impl Side {
    /// The combinations of `slots`, each leg's particles in the order the line
    /// lists them, with `polarizations` as the line wrote them, leg for leg.
    pub(super) fn expand(
        slots: &[Vec<String>],
        polarizations: &[Option<LegPolarization>],
        model: &UFOModel,
    ) -> Self {
        // Leg identities are numbered as they appear, so a combination's content
        // is its sorted numbers and comparing two costs no string.
        let mut legs: Vec<(&str, Option<Vec<i32>>)> = Vec::new();
        let choices: Vec<Vec<Choice>> = slots
            .iter()
            .zip(polarizations)
            .map(|(names, pol)| {
                names
                    .iter()
                    .map(|name| {
                        let pol = match pol {
                            None => None,
                            Some(pol) => match concrete_polarization(model, name, pol) {
                                Ok(Some(helicities)) => Some(helicities),
                                Ok(None) => return Choice::Dropped,
                                Err(_) => return Choice::Refused,
                            },
                        };
                        let leg = (name.as_str(), pol);
                        Choice::Leg(legs.iter().position(|l| *l == leg).unwrap_or_else(|| {
                            legs.push(leg);
                            legs.len() - 1
                        }))
                    })
                    .collect()
            })
            .collect();

        let total = slots.iter().map(Vec::len).product();
        let mut side = Side {
            total,
            dropped: 0,
            kept: Vec::new(),
            refused: None,
        };
        let mut first_of: HashMap<Vec<usize>, usize> = HashMap::new();
        // The combination reached: each leg's position in its list, and its legs.
        let mut at = vec![0usize; slots.len()];
        let mut combination = Vec::with_capacity(slots.len());
        let mut content = Vec::with_capacity(slots.len());
        let mut kept_legs: Vec<Vec<usize>> = Vec::new();
        'combinations: for index in 0..total {
            if index > 0 {
                for (digit, names) in at.iter_mut().zip(slots).rev() {
                    *digit += 1;
                    if *digit < names.len() {
                        break;
                    }
                    *digit = 0;
                }
            }
            combination.clear();
            for (slot, &k) in at.iter().enumerate() {
                match choices[slot][k] {
                    Choice::Leg(leg) => combination.push(leg),
                    Choice::Dropped => {
                        side.dropped += 1;
                        continue 'combinations;
                    }
                    Choice::Refused => {
                        let pol = polarizations[slot].as_ref().expect("a polarized leg");
                        let refusal = concrete_polarization(model, &slots[slot][k], pol)
                            .expect_err("the polarization was refused above");
                        side.refused = Some(refusal);
                        return side;
                    }
                }
            }
            content.clear();
            content.extend_from_slice(&combination);
            content.sort_unstable();
            if let Some(&first) = first_of.get(content.as_slice()) {
                if let (&[a, b], &[fa, fb]) = (&combination[..], &kept_legs[first][..]) {
                    side.kept[first].exchanged |= (a, b) == (fb, fa) && a != b;
                }
                continue;
            }
            first_of.insert(content.clone(), side.kept.len());
            kept_legs.push(combination.clone());
            let names = || combination.iter().map(|&leg| legs[leg].0);
            side.kept.push(Combination {
                index,
                charge: names()
                    .map(|n| model.particles.get(n).map_or(0.0, |p| p.charge))
                    .sum(),
                ids: names().map(|n| model.particle_id(n)).collect(),
                names: names().map(str::to_owned).collect(),
                polarizations: combination.iter().map(|&l| legs[l].1.clone()).collect(),
                exchanged: false,
            });
        }
        side
    }
}

#[cfg(test)]
mod tests {
    use itertools::Itertools;

    use super::*;
    use crate::ufo::sm::{sm_model, SMRestrict};

    /// A leg: its particles, and the helicity codes it is restricted to.
    type Slot<'a> = (&'a str, Option<&'a [i64]>);

    fn side(slots: &[Slot], model: &UFOModel) -> Side {
        let names: Vec<Vec<String>> = slots.iter().map(|(n, _)| split(n)).collect();
        let pols: Vec<_> = slots.iter().map(|(_, codes)| polarization(codes)).collect();
        Side::expand(&names, &pols, model)
    }

    fn split(names: &str) -> Vec<String> {
        names.split_whitespace().map(str::to_owned).collect()
    }

    fn polarization(codes: &Option<&[i64]>) -> Option<LegPolarization> {
        codes.map(|codes| LegPolarization {
            text: "leg".to_owned(),
            codes: codes.to_vec(),
        })
    }

    type Content = Vec<(String, Option<Vec<i32>>)>;

    /// A subprocess of a line: its place among the candidates, its legs with
    /// their helicities, and whether the line also holds its exchanged beams.
    type Subprocess = (usize, Content, Content, bool);

    /// The subprocesses of `initial > final_state`, with the number of dropped
    /// candidates, by walking every candidate of the whole product and keeping
    /// the first of each pair of contents.
    fn walk_whole_product(
        initial: &[Slot],
        final_state: &[Slot],
        model: &UFOModel,
    ) -> (Vec<Subprocess>, usize) {
        let n_in = initial.len();
        let slots: Vec<Slot> = [initial, final_state].concat();
        let mut dropped = 0;
        let mut out: Vec<Subprocess> = Vec::new();
        let product = slots
            .iter()
            .map(|(names, _)| split(names))
            .multi_cartesian_product();
        'candidates: for (index, names) in product.enumerate() {
            let mut legs: Content = Vec::new();
            for (name, (_, codes)) in names.into_iter().zip(&slots) {
                let helicities = match polarization(codes) {
                    None => None,
                    Some(pol) => match concrete_polarization(model, &name, &pol).unwrap() {
                        Some(h) => Some(h),
                        None => {
                            dropped += 1;
                            continue 'candidates;
                        }
                    },
                };
                legs.push((name, helicities));
            }
            let fin = legs.split_off(n_in);
            let sorted = |legs: &Content| legs.iter().cloned().sorted().collect::<Content>();
            let earlier = out
                .iter_mut()
                .find(|(_, i, f, _)| sorted(i) == sorted(&legs) && sorted(f) == sorted(&fin));
            match earlier {
                None => out.push((index, legs, fin, false)),
                Some((_, first, _, mirrored)) => {
                    *mirrored |= n_in == 2 && legs != *first;
                }
            }
        }
        (out, dropped)
    }

    /// The product of the two sides' survivors is the whole product walked
    /// candidate by candidate and deduplicated on both contents: the same
    /// subprocesses at the same places in the same order, each in the leg order
    /// its first candidate has, the same beams marked as mirrored, and the same
    /// number of candidates dropped for a polarization with no helicity. The
    /// slots draw on lists that intersect, differ and are ordered differently,
    /// repeat a particle, and mix polarized legs with unpolarized ones.
    ///
    /// It cannot see what the walk does with a pair afterwards (the charge and
    /// conserved-number filters).
    #[test]
    fn deduplicating_each_side_is_deduplicating_the_product() {
        let model = sm_model(SMRestrict::NoBMass);
        let lines: &[(&[Slot], &[Slot])] = &[
            (
                &[("g u d u~", None), ("d g u~ s", None)],
                &[("u g d", None), ("d u s g", None), ("g u", None)],
            ),
            (
                &[("u u~", None), ("u~", None)],
                &[("Z", Some(&[0])), ("Z a g", None), ("Z", Some(&[-1, 1]))],
            ),
            (
                &[("u Z", None), ("u~ Z", None)],
                &[("g Z", Some(&[0])), ("W+ Z g", None), ("Z g", Some(&[0]))],
            ),
            (
                &[("u u d", None), ("u d u", None)],
                &[("g", None), ("g g", None)],
            ),
            (&[("t", None)], &[("b b", None), ("W+", Some(&[0, 1]))]),
        ];
        let mut mirrored = 0;
        let mut dropped_anywhere = 0;
        for (initial, final_state) in lines {
            let (whole, dropped) = walk_whole_product(initial, final_state, &model);
            let (i, f) = (side(initial, &model), side(final_state, &model));
            let legs = |c: &Combination| -> Content {
                let names = c.names.iter().cloned();
                names.zip(c.polarizations.iter().cloned()).collect()
            };
            let product: Vec<Subprocess> = itertools::iproduct!(&i.kept, &f.kept)
                .map(|(i, out)| {
                    let index = i.index * f.total + out.index;
                    (index, legs(i), legs(out), i.exchanged)
                })
                .collect();
            assert_eq!(product, whole, "{initial:?} > {final_state:?}");
            let polarized = (i.total - i.dropped) * (f.total - f.dropped);
            assert_eq!(i.total * f.total - polarized, dropped);
            mirrored += whole.iter().filter(|s| s.3).count();
            dropped_anywhere += dropped;
        }
        assert!(mirrored > 0 && dropped_anywhere > 0);
    }

    /// An expansion stops at the first refused polarization, in product order,
    /// and keeps the combinations before it. A dropped leg left of a refused one
    /// drops the combination first.
    #[test]
    fn a_refused_polarization_ends_the_expansion() {
        let model = sm_model(SMRestrict::NoBMass);
        let refused = side(&[("Z W+ H", Some(&[0])), ("g u", None)], &model);
        assert!(refused.refused.is_none(), "{:?}", refused.refused);
        let refused = side(&[("g u", None), ("Z t W+", Some(&[0]))], &model);
        let names: Vec<_> = refused.kept.iter().map(|c| c.names.join(" ")).collect();
        assert_eq!(names, ["g Z"]);
        let why = refused
            .refused
            .expect("a top has no helicity 0")
            .to_string();
        assert!(why.contains('t'), "{why}");
        let dropped_first = side(&[("g", Some(&[0])), ("t", Some(&[0]))], &model);
        assert!(dropped_first.refused.is_none() && dropped_first.dropped == 1);
    }

    /// A refused polarization refuses the process line, whichever side it is on
    /// and whatever the line holds before it: `{00T}` on a photon is its two
    /// helicities, since a massless boson has no helicity 0, and on a `Z` it
    /// lists helicity 0 twice.
    #[test]
    fn a_refused_polarization_refuses_the_line() {
        let model = sm_model(SMRestrict::Default);
        for line in ["u u~ > v{00T} g", "v{00T} g > u u~"] {
            for (bosons, refused) in [("a", false), ("a z", true), ("z a", true)] {
                let text = format!("define v = {bosons}\ngenerate {line}");
                let card = crate::diagrams::parse_proc_card(&text, &Default::default()).unwrap();
                let sets = crate::diagrams::generate_from_proc_card(&card, &model);
                let why = sets.err().map(|e| e.to_string());
                let polarization = why.as_ref().map(|w| w.contains("listed twice"));
                assert_eq!(polarization, refused.then_some(true), "{text}: {why:?}");
            }
        }
    }
}
