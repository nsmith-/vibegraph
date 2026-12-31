//! The sectors of a process: which pair of legs each covers, the real
//! subprocess it belongs to, its symmetry factors and the pairs that share its
//! partition of unity.
//!
//! The sum over sectors is organised by Born: a real subprocess that several
//! Borns reach is split among them by its sectors (arXiv:1405.0301, equation
//! `RfromB`). What can be singular in a real subprocess therefore depends on
//! the **whole** list of Borns: a pair takes part in the partition only if
//! merging it gives one of them. The rules are those of
//! `madgraph/fks/fks_common.py` and `madgraph/fks/fks_base.py`.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::nlo::subtraction::{Legs, GLUON};

/// The heaviest quark's PDG code; every quark's code is at most this.
const TOP: i64 = 6;

/// Why a list of Borns has no sectors here.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SectorError {
    /// The maps and the collinear terms need two incoming legs.
    #[error("'{0}' does not have two incoming legs")]
    NotTwoIncoming(Legs),
    /// Everything downstream is that of massless partons.
    #[error("'{legs}': quark {pdg} is not among the massless flavours")]
    MassiveQuark { legs: Legs, pdg: i64 },
}

/// One sector `(i, j)` of a Born process: a representative of every sector
/// that is equal to it by the exchange of identical outgoing legs.
#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    /// The real subprocess: the Born's legs with `j` in the place of the leg
    /// that splits, and `i` appended.
    pub real: Legs,
    /// Position of `j`, in the real subprocess and in the Born, where it is
    /// that of the leg that splits.
    pub j: usize,
    /// PDG code of the Born leg that splits.
    pub mother_pdg: i64,
    /// `ς`: the number of sectors this one stands for. It multiplies the real
    /// term, its counterterms and the collinear remnants (`setfksfactor`,
    /// `fkssymmetryfactor`).
    pub multiplicity: f64,
    /// `N(Born)/N(real)`, with `N` the product of the factorials of the
    /// outgoing multiplicities. It turns the identical-particle factor `1/N`
    /// in a Born matrix element into the real one's, which is what the
    /// counterterms need (`setfksfactor`, `iden_comp`).
    pub identical_ratio: f64,
    /// Every pair of legs of [`Sector::real`] that can be singular, `(i, j)`
    /// included: each once, with the larger, outgoing position second.
    pub singular_pairs: Vec<(usize, usize)>,
}

impl Sector {
    /// Position of `i` in the real subprocess: the last.
    pub fn i(&self) -> usize {
        self.real.pdg().len() - 1
    }

    pub fn i_pdg(&self) -> i64 {
        self.real.pdg()[self.i()]
    }

    pub fn j_pdg(&self) -> i64 {
        self.real.pdg()[self.j]
    }

    /// Whether `j` is incoming.
    pub fn is_initial(&self) -> bool {
        self.j < self.real.n_in()
    }

    /// Whether the matrix element has a soft singularity in this sector.
    pub fn is_soft_singular(&self) -> bool {
        self.i_pdg() == GLUON
    }

    /// Whether `i` and `j` are both outgoing gluons, whose exchange the
    /// partition has to resolve.
    pub fn is_final_gluon_pair(&self) -> bool {
        !self.is_initial() && self.i_pdg() == GLUON && self.j_pdg() == GLUON
    }
}

/// A Born process and its sectors.
#[derive(Clone, Debug, PartialEq)]
pub struct BornSectors {
    pub born: Legs,
    pub sectors: Vec<Sector>,
}

/// The sectors of each of `borns`, in the order given.
///
/// `borns` is the full list a process stands for, both beam orderings
/// included, each with a diagram at the Born's coupling orders; a real
/// subprocess reached from it then has one too. `massless_quarks` are the
/// positive PDG codes of the flavours a gluon splits into. Legs that are
/// neither quarks nor gluons are taken to carry no colour.
///
/// Sectors that differ by the exchange of identical legs are represented by one
/// (`find_reals_to_integrate`): the splitting of the last such Born leg where
/// `i` is a gluon, of the first where `i` is an antiquark.
///
/// # Errors
///
/// A Born without two incoming legs, or with a quark that is not massless.
pub fn sectors(borns: &[Legs], massless_quarks: &[i64]) -> Result<Vec<BornSectors>, SectorError> {
    for legs in borns {
        if legs.n_in() != 2 {
            return Err(SectorError::NotTwoIncoming(legs.clone()));
        }
        if let Some(&pdg) = legs
            .pdg()
            .iter()
            .find(|&&pdg| is_quark(pdg) && !massless_quarks.contains(&pdg.abs()))
        {
            return Err(SectorError::MassiveQuark {
                legs: legs.clone(),
                pdg,
            });
        }
    }
    let requested: BTreeSet<_> = borns.iter().map(process_key).collect();
    Ok(borns
        .iter()
        .map(|born| BornSectors {
            born: born.clone(),
            sectors: born_sectors(born, massless_quarks, &requested),
        })
        .collect())
}

fn is_quark(pdg: i64) -> bool {
    (1..=TOP).contains(&pdg.abs())
}

/// What identifies a process whatever the order of its outgoing legs.
type ProcessKey = (Vec<i64>, Vec<i64>);

fn process_key(legs: &Legs) -> ProcessKey {
    let (incoming, outgoing) = legs.pdg().split_at(legs.n_in());
    let mut outgoing = outgoing.to_vec();
    outgoing.sort_unstable();
    (incoming.to_vec(), outgoing)
}

/// The pairs `(j, i)` an outgoing `mother` splits into: a gluon is `i`, and so
/// is the antiquark of a pair (`ij_final`).
fn final_splittings(mother: i64, massless_quarks: &[i64]) -> Vec<(i64, i64)> {
    if mother == GLUON {
        let pairs = massless_quarks.iter().map(|&q| (q, -q));
        std::iter::once((GLUON, GLUON)).chain(pairs).collect()
    } else if is_quark(mother) {
        vec![(mother, GLUON)]
    } else {
        Vec::new()
    }
}

/// The pairs `(j, i)` of an incoming parton `j` that emits `i` and enters the
/// Born process as `mother` (`split_leg`).
fn initial_splittings(mother: i64, massless_quarks: &[i64]) -> Vec<(i64, i64)> {
    if mother == GLUON {
        let quarks = massless_quarks.iter().flat_map(|&q| [(q, q), (-q, -q)]);
        std::iter::once((GLUON, GLUON)).chain(quarks).collect()
    } else if is_quark(mother) {
        vec![(mother, GLUON), (GLUON, -mother)]
    } else {
        Vec::new()
    }
}

/// The parton that splits into the outgoing `a` and `b`, if a QCD vertex has
/// one.
fn merge_final(a: i64, b: i64) -> Option<i64> {
    match (a, b) {
        (GLUON, other) | (other, GLUON) if other == GLUON || is_quark(other) => Some(other),
        _ if is_quark(a) && a == -b => Some(GLUON),
        _ => None,
    }
}

/// The parton that goes on after the incoming `a` emits `i`.
fn merge_initial(a: i64, i: i64) -> Option<i64> {
    merge_final(a, if i == GLUON { i } else { -i })
}

/// Every pair of legs whose merging gives a process in `requested`
/// (`find_fks_j_from_i`).
fn singular_pairs(real: &Legs, requested: &BTreeSet<ProcessKey>) -> Vec<(usize, usize)> {
    let pdg = real.pdg();
    let n_in = real.n_in();
    let mut pairs = Vec::new();
    for i in n_in..pdg.len() {
        for l in 0..i {
            let mother = if l < n_in {
                merge_initial(pdg[l], pdg[i])
            } else {
                merge_final(pdg[l], pdg[i])
            };
            let Some(mother) = mother else { continue };
            let mut born = pdg.to_vec();
            born[l] = mother;
            born.remove(i);
            let (incoming, outgoing) = born.split_at(n_in);
            if requested.contains(&process_key(&Legs::new(incoming, outgoing))) {
                pairs.push((l, i));
            }
        }
    }
    pairs
}

/// `Π (multiplicity)!` over the outgoing legs.
fn identical_factor(legs: &Legs) -> f64 {
    let mut seen: BTreeMap<i64, f64> = BTreeMap::new();
    legs.pdg()[legs.n_in()..]
        .iter()
        .map(|&pdg| {
            let count = seen.entry(pdg).or_insert(0.0);
            *count += 1.0;
            *count
        })
        .product()
}

fn born_sectors(
    born: &Legs,
    massless_quarks: &[i64],
    requested: &BTreeSet<ProcessKey>,
) -> Vec<Sector> {
    let n_in = born.n_in();
    let mut sectors: Vec<Sector> = Vec::new();
    for (leg, &mother_pdg) in born.pdg().iter().enumerate() {
        let incoming = leg < n_in;
        let splittings = if incoming {
            initial_splittings(mother_pdg, massless_quarks)
        } else {
            final_splittings(mother_pdg, massless_quarks)
        };
        for (j_pdg, i_pdg) in splittings {
            let mut pdg = born.pdg().to_vec();
            pdg[leg] = j_pdg;
            pdg.push(i_pdg);
            let real = Legs::new(&pdg[..n_in], &pdg[n_in..]);
            let outgoing = |code: i64| pdg[n_in..].iter().filter(|&&p| p == code).count() as f64;
            let partners = if incoming {
                1.0
            } else {
                outgoing(j_pdg) - f64::from(i_pdg == j_pdg)
            };
            let sector = Sector {
                j: leg,
                mother_pdg,
                multiplicity: outgoing(i_pdg) * partners,
                identical_ratio: identical_factor(born) / identical_factor(&real),
                singular_pairs: singular_pairs(&real, requested),
                real,
            };
            let equivalent = sectors.iter_mut().find(|other| {
                !incoming
                    && !other.is_initial()
                    && other.mother_pdg == mother_pdg
                    && other.j_pdg() == j_pdg
                    && other.i_pdg() == i_pdg
            });
            match equivalent {
                Some(earlier) if i_pdg == GLUON => *earlier = sector,
                Some(_) => {}
                None => sectors.push(sector),
            }
        }
    }
    sectors
}

#[cfg(test)]
mod tests;
