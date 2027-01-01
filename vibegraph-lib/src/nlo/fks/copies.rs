//! Borns that differ by the names of their flavours only.
//!
//! Where two massless flavours couple alike, exchanging them everywhere maps a process
//! onto itself: its Borns, the sectors of each, and every amplitude. Of the Borns such
//! exchanges take into each other one has to be evaluated, with the parton densities
//! summed over the rest: `u g → u e⁺e⁻` stands for `c g → c e⁺e⁻` too.
//!
//! Which exchanges are symmetries is read off the Borns' squared amplitudes at a few
//! points. That covers the real processes and the loops as well: the gluons do not see
//! flavour, and what else the partons couple to appears in the Borns of both flavours,
//! since an exchange that moves no Born is not used.

use std::collections::BTreeMap;
use std::sync::Arc;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::subtraction::{particle_and_mass, CorrelatedBorn, Legs, SubtractionError};
use crate::phasespace::rambo::rambo_massive;
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

/// The heaviest quark's PDG code.
const QUARKS: usize = 6;

/// A renaming of the quarks; antiquarks go with them, and no other particle moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlavourMap([i64; QUARKS + 1]);

impl FlavourMap {
    pub const IDENTITY: Self = Self([0, 1, 2, 3, 4, 5, 6]);

    /// The renaming of the parton `pdg`.
    pub fn apply(&self, pdg: i64) -> i64 {
        match self.0.get(pdg.unsigned_abs() as usize) {
            Some(&to) => to * pdg.signum(),
            None => pdg,
        }
    }

    pub fn incoming(&self, incoming: [i64; 2]) -> [i64; 2] {
        incoming.map(|pdg| self.apply(pdg))
    }

    fn legs(&self, legs: &Legs) -> Legs {
        let pdg: Vec<i64> = legs.pdg().iter().map(|&pdg| self.apply(pdg)).collect();
        let (incoming, outgoing) = pdg.split_at(legs.n_in());
        Legs::new(incoming, outgoing)
    }

    /// This map with `a` and `b` exchanged after it.
    fn then_exchange(&self, (a, b): (i64, i64)) -> Self {
        Self(self.0.map(|to| match to {
            to if to == a => b,
            to if to == b => a,
            to => to,
        }))
    }
}

/// A Born that is evaluated, with the maps that take it to every Born it stands for, the
/// identity first.
#[derive(Clone, Debug, PartialEq)]
pub struct Copies {
    pub born: Legs,
    pub maps: Vec<FlavourMap>,
}

/// `legs` up to the order of the outgoing ones.
fn key(legs: &Legs) -> Legs {
    let (incoming, outgoing) = legs.pdg().split_at(legs.n_in());
    let mut outgoing = outgoing.to_vec();
    outgoing.sort_unstable();
    Legs::new(incoming, &outgoing)
}

/// The points at which amplitudes are compared, and how closely they have to agree.
const POINTS: usize = 3;
const TOLERANCE: f64 = 1e-9;

/// The Borns `all`, each a compiled one, grouped by the exchanges of two of `quarks`
/// under which all their squared amplitudes stay the same.
pub(super) fn copies(
    all: &[(Legs, Arc<CorrelatedBorn>)],
    quarks: &[i64],
    evaluated: &EvaluatedModel,
) -> Result<Vec<Copies>, SubtractionError> {
    let index: BTreeMap<Vec<i64>, usize> = (all.iter().enumerate())
        .map(|(n, (legs, _))| (key(legs).pdg().to_vec(), n))
        .collect();
    let find = |legs: &Legs| index.get(key(legs).pdg()).copied();
    let amplitudes: Vec<_> = all
        .iter()
        .map(|(_, born)| BoundAmplitude::bind(born.evaluator(), evaluated))
        .collect();

    // Points for each Born, in the order of its own legs.
    let mut rng = ChaCha8Rng::seed_from_u64(0xF1A7);
    let mut scratch = ScratchSpace::default();
    let mut exchanges = Vec::new();
    for (n, &a) in quarks.iter().enumerate() {
        for &b in &quarks[n + 1..] {
            let map = FlavourMap::IDENTITY.then_exchange((a, b));
            let mut moves = false;
            let mut holds = true;
            for ((legs, _), amplitude) in all.iter().zip(&amplitudes) {
                let mapped = map.legs(legs);
                if mapped == *legs {
                    continue;
                }
                moves = true;
                let Some(other) = find(&mapped) else {
                    holds = false;
                    break;
                };
                let order = matching(&mapped, &all[other].0);
                let masses = legs.pdg()[2..]
                    .iter()
                    .map(|&pdg| Ok(particle_and_mass(pdg, evaluated)?.1))
                    .collect::<Result<Vec<f64>, SubtractionError>>()?;
                holds = (0..POINTS).all(|k| {
                    let sqrt_s = masses.iter().sum::<f64>() + 150.0 * (k + 1) as f64;
                    let half = 0.5 * sqrt_s;
                    let mut momenta = vec![
                        Momentum::new(half, 0.0, 0.0, half),
                        Momentum::new(half, 0.0, 0.0, -half),
                    ];
                    momenta.extend(rambo_massive(sqrt_s, &masses, &mut rng));
                    let here = amplitude.eval_m2(&momenta, &mut scratch);
                    let there: Vec<_> = order.iter().map(|&leg| momenta[leg]).collect();
                    let there = amplitudes[other].eval_m2(&there, &mut scratch);
                    (here - there).abs() <= TOLERANCE * here.abs()
                });
                if !holds {
                    break;
                }
            }
            if moves && holds {
                exchanges.push((a, b));
            }
        }
    }

    let mut taken = vec![false; all.len()];
    let mut found = Vec::new();
    for (n, (legs, _)) in all.iter().enumerate() {
        if std::mem::replace(&mut taken[n], true) {
            continue;
        }
        let mut maps = vec![FlavourMap::IDENTITY];
        let mut next = 0;
        while let Some(&map) = maps.get(next) {
            next += 1;
            for &exchange in &exchanges {
                let map = map.then_exchange(exchange);
                let other = find(&map.legs(legs)).expect("the exchanges keep the process");
                if !std::mem::replace(&mut taken[other], true) {
                    maps.push(map);
                }
            }
        }
        found.push(Copies {
            born: legs.clone(),
            maps,
        });
    }
    Ok(found)
}

/// For every leg of `to` the position of the same particle in `from`, two orders of one
/// process.
fn matching(from: &Legs, to: &Legs) -> Vec<usize> {
    let mut free: Vec<bool> = vec![true; from.pdg().len()];
    (to.pdg().iter().enumerate())
        .map(|(n, pdg)| {
            let candidates = if n < 2 { n..n + 1 } else { 2..free.len() };
            let position = candidates
                .into_iter()
                .find(|&k| free[k] && from.pdg()[k] == *pdg)
                .expect("two orders of the same legs");
            free[position] = false;
            position
        })
        .collect()
}
