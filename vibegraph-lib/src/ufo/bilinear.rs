//! The terms the evaluator roots in place of a two-fermion vertex's own, so that what it
//! computes is what MadGraph's `COUP · L` is.
//!
//! Diagram enumeration binds a vertex `V` by its particles read all-incoming, and
//! MadGraph the same legs read all-outgoing, so MadGraph evaluates the structure of the
//! vertex whose particles are the antiparticles of `V`'s: `V` itself, with each leg in
//! its antiparticle's slot, when its particles are their own conjugate set, and its
//! Hermitian partner otherwise. Call `T` that structure on the slots `V`'s legs are
//! bound to here:
//!
//! * own conjugate set: `V`'s structure with every slot but the spinor ends of its chain
//!   exchanged for the antiparticle's;
//! * otherwise: `γ⁰L†γ⁰` of `V`'s structure `L`, which is the partner's up to the sign
//!   [`UFOModel::bound_coupling`](super::UFOModel::bound_coupling) carries. Its chain is
//!   reversed, `P_L` and `P_R` are exchanged and `γ⁵` is negated; its legs are the ones
//!   `V` names.
//!
//! A line that runs along the vertex's arrow reads `ψ̄ T ψ`, and one that runs against it
//! `ψ̄ (C Tᵀ C⁻¹) ψ`: the chain reversed, `−1` per `γ` and per `σ`. [`evaluated_terms`]
//! writes the terms the rooting (`helas::eval::root_lorentz`) turns into that. What the
//! rooting does with a chain is measured, graph by graph, by the
//! `*_toy_bilinear` rows of `tests/standalone_jamps.rs`:
//!
//! * along the arrow it evaluates the chain in its written order; against it, the chain
//!   in its written order between the two ends' exchanged spinors, which is the reversed
//!   chain of the other reading;
//! * it exchanges the chirality of a projector beside a gamma, which is right for an odd
//!   number of gammas and not for an even one. It never exchanges that of a projector
//!   beside a `Sigma`, and it negates a `γ⁵` only behind two gammas of an off-shell
//!   fermion current read along the arrow;
//! * a diagram's convention sign takes `−1` at a vertex whose chain carries a gamma or a
//!   `Sigma` and is read along the arrow (`root_diagram::vertex_root_signs`), and each
//!   gamma of a line counts `−1` against MadGraph's, whichever way it is read;
//! * momenta are incoming, against MadGraph's outgoing; and a fermion current stores the
//!   momentum along its line, which for a ket is the outgoing one.

use super::lorentz::{LorentzOp as Op, LorentzTerm};

/// How one fermion line meets a two-fermion vertex at one rooting.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineReading<'a> {
    /// The structure's row (bra) slot and column (ket) slot.
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// For a vertex whose particles are their own conjugate set, each slot's
    /// antiparticle's; `None` for any other vertex.
    pub(crate) own_conjugate: Option<&'a [usize]>,
    /// Whether the line runs against the vertex's arrow.
    pub(crate) against_arrow: bool,
    /// The fermion slot an input ket is bound to, if any.
    pub(crate) ket_input: Option<usize>,
    /// Whether the chain is contracted with another through both its Lorentz indices, which
    /// the rooting evaluates as a tensor without exchanging a projector's chirality.
    pub(crate) tensor: bool,
}

/// The terms to root in place of `terms` (see the module documentation), or why the
/// chain has no reading this can write.
///
/// Where the result is `terms` up to a common sign, it is returned in the written order
/// and spelling.
pub(crate) fn evaluated_terms(
    terms: &[LorentzTerm],
    reading: &LineReading,
) -> Result<Vec<LorentzTerm>, String> {
    let mut read = Vec::new();
    for term in terms {
        let lowest = lowest_index(term).min(0);
        let term = with_chirality_at_the_column(term, reading.row, reading.col, lowest)?;
        for part in odd_chain_gamma5_split(term) {
            read.push(evaluated_term(part, reading)?);
        }
    }
    Ok(as_written_if_same(read, terms))
}

/// One fermion line through a contact of four or more fermions.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactLine {
    /// The structure's row (bra) slot and column (ket) slot of the line's chain.
    pub(crate) row: usize,
    pub(crate) col: usize,
    /// Whether the line runs against the vertex's arrow.
    pub(crate) against_arrow: bool,
}

/// The terms to root in place of `terms`, those of a contact of four or more fermions
/// passed by `lines`: each chain read as [`evaluated_terms`] reads the one of a
/// two-fermion vertex. `own_conjugate` is that of [`LineReading`].
///
/// Where the vertex is its own conjugate set, `T` has every leg in its antiparticle's
/// slot, so a chain from `r` to `c` belongs to the line between the antiparticles' slots:
/// another line, where the structure joins one pair's fermion to another's.
///
/// No term here reads a momentum: the caller refuses those.
pub(crate) fn evaluated_contact_terms(
    terms: &[LorentzTerm],
    lines: &[ContactLine],
    own_conjugate: Option<&[usize]>,
) -> Result<Vec<LorentzTerm>, String> {
    let mut read = Vec::new();
    for term in terms {
        let mut rest = term.clone();
        rest.ops.retain(|op| op.spinor_pair().is_none());
        if let Some(slots) = own_conjugate {
            exchange_slots(&mut rest, slots);
        }
        let mut parts = vec![rest];
        let mut on_chains = 0;
        let mut lowest = lowest_index(term).min(0);
        for line in lines {
            // The chain of `term` this line reads.
            let (row, col) = match own_conjugate {
                Some(slots) => (slots[line.col], slots[line.row]),
                None => (line.row, line.col),
            };
            let chain = chain_between(term, row, col)?;
            on_chains += chain.len();
            let mut ops: Vec<Op> = chain.iter().map(|&k| term.ops[k].clone()).collect();
            for op in &mut ops {
                if let Some((i, j)) = op.spinor_pair_mut() {
                    for (index, from, to) in [(i, row, line.row), (j, col, line.col)] {
                        if *index == from as isize {
                            *index = to as isize;
                        }
                    }
                }
            }
            let alone = with_chirality_at_the_column(
                &LorentzTerm { coeff: 1.0, ops },
                line.row,
                line.col,
                lowest,
            )?;
            lowest = lowest.min(lowest_index(&alone));
            let summed: Vec<isize> = (chain.iter())
                .flat_map(|&k| match term.ops[k] {
                    Op::Gamma { mu, .. } => vec![mu],
                    Op::Sigma { mu, nu, .. } => vec![mu, nu],
                    _ => vec![],
                })
                .collect();
            let met_by_chains = |mu: isize| {
                mu < 0
                    && term.ops.iter().enumerate().any(|(k, op)| {
                        !chain.contains(&k)
                            && match *op {
                                Op::Gamma { mu: m, .. } => m == mu,
                                Op::Sigma { mu: m, nu, .. } => m == mu || nu == mu,
                                _ => false,
                            }
                    })
            };
            let tensor = summed.len() == 2 && summed.iter().all(|&mu| met_by_chains(mu));
            if summed.len() > 1 && !tensor {
                return Err("a chain of two gammas not summed with another chain's".into());
            }
            let reading = LineReading {
                row: line.row,
                col: line.col,
                own_conjugate,
                against_arrow: line.against_arrow,
                ket_input: None,
                tensor,
            };
            let mut joined = Vec::new();
            for half in odd_chain_gamma5_split(alone) {
                let half = evaluated_term(half, &reading)?;
                for part in &parts {
                    joined.push(LorentzTerm {
                        coeff: part.coeff * half.coeff,
                        ops: part.ops.iter().chain(&half.ops).cloned().collect(),
                    });
                }
            }
            parts = joined;
        }
        if on_chains != term.ops.iter().filter(|op| op.on_spinor_chain()).count() {
            return Err("it has a spinor operator off the chains of its fermion legs".into());
        }
        read.extend(parts);
    }
    Ok(as_written_if_same(read, terms))
}

/// `read`, or `terms` in its written order and spelling where the two are the same up to a
/// common sign, which is kept.
fn as_written_if_same(read: Vec<LorentzTerm>, terms: &[LorentzTerm]) -> Vec<LorentzTerm> {
    let same_ops = |a: &[Op], b: &[Op]| {
        a.len() == b.len() && {
            let mut rest: Vec<&Op> = a.iter().collect();
            b.iter().all(|op| {
                rest.iter()
                    .position(|r| *r == op)
                    .map(|k| rest.swap_remove(k))
                    .is_some()
            })
        }
    };
    for sign in [1.0, -1.0] {
        let mut rest: Vec<&LorentzTerm> = read.iter().collect();
        let same = terms.iter().all(|t| {
            rest.iter()
                .position(|r| same_ops(&r.ops, &t.ops) && r.coeff == sign * t.coeff)
                .map(|k| rest.swap_remove(k))
                .is_some()
        });
        if same && rest.is_empty() {
            let mut out = terms.to_vec();
            for term in &mut out {
                term.coeff *= sign;
            }
            return out;
        }
    }
    read
}

/// The reading of one term whose chirality stands at the column end, a `Gamma5` only
/// behind an even number of gammas.
fn evaluated_term(mut term: LorentzTerm, reading: &LineReading) -> Result<LorentzTerm, String> {
    let chain = spinor_chain(&term, reading.row, reading.col)?;
    let carriers: Vec<usize> = chain
        .iter()
        .copied()
        .filter(|&k| matches!(term.ops[k], Op::Gamma { .. } | Op::Sigma { .. }))
        .collect();
    let gammas = carriers
        .iter()
        .filter(|&&k| matches!(term.ops[k], Op::Gamma { .. }))
        .count();
    let sigmas = carriers.len() - gammas;
    if sigmas > 0 && carriers.len() > 1 {
        return Err("a Sigma beside another gamma or Sigma on one fermion chain".to_string());
    }
    let momenta = term
        .ops
        .iter()
        .filter(|op| matches!(op, Op::P { .. }))
        .count();
    let odd = |n: usize| n % 2 == 1;
    let charged = reading.own_conjugate.is_none();

    let mut negative = false;
    // Outgoing momenta against incoming ones. The partner's sign already counts them.
    negative ^= !charged && odd(momenta);
    negative ^= if reading.against_arrow {
        odd(sigmas)
    } else {
        !carriers.is_empty() && !odd(gammas)
    };

    // `T` on this vertex's slots: its chain, chirality at the column end.
    let exchange_chirality = charged && !odd(gammas);
    let mut reverse_chain = charged;
    if let Some(slots) = reading.own_conjugate {
        exchange_slots(&mut term, slots);
    }
    // The chain the rooting turns into the line's reading of `T`.
    reverse_chain ^= reading.against_arrow;
    let even_gammas = gammas > 0 && !odd(gammas);
    let projector_exchange = exchange_chirality ^ (even_gammas && !reading.tensor);
    for op in &mut term.ops {
        *op = match *op {
            Op::ProjM { i, j } if projector_exchange => Op::ProjP { i, j },
            Op::ProjP { i, j } if projector_exchange => Op::ProjM { i, j },
            Op::Gamma5 { i, j } => {
                negative ^= exchange_chirality;
                Op::Gamma5 { i, j }
            }
            _ => continue,
        };
    }
    if reverse_chain && gammas > 1 {
        let mus: Vec<isize> = carriers
            .iter()
            .filter_map(|&k| match term.ops[k] {
                Op::Gamma { mu, .. } => Some(mu),
                _ => None,
            })
            .collect();
        for (&k, &reversed) in carriers.iter().zip(mus.iter().rev()) {
            if let Op::Gamma { mu, .. } = &mut term.ops[k] {
                *mu = reversed;
            }
        }
    }

    if let Some(ket) = reading.ket_input {
        let along_the_line = term
            .ops
            .iter()
            .filter(|op| matches!(op, Op::P { leg, .. } if *leg == ket as isize))
            .count();
        negative ^= odd(along_the_line);
    }
    if negative {
        term.coeff = -term.coeff;
    }
    Ok(term)
}

/// `term` with a `Gamma5` beside an odd number of gammas written `P_R − P_L`, whose
/// chirality the rooting exchanges as the reading needs; any other term as it is.
fn odd_chain_gamma5_split(term: LorentzTerm) -> Vec<LorentzTerm> {
    let gammas = term
        .ops
        .iter()
        .filter(|op| matches!(op, Op::Gamma { .. }))
        .count();
    let five = term
        .ops
        .iter()
        .position(|op| matches!(op, Op::Gamma5 { .. }));
    let Some(Op::Gamma5 { i, j }) = five
        .map(|k| term.ops[k].clone())
        .filter(|_| gammas % 2 == 1)
    else {
        return vec![term];
    };
    let half = |op: Op, sign: f64| {
        let mut half = term.clone();
        half.ops[five.unwrap_or_default()] = op;
        half.coeff *= sign;
        half
    };
    vec![
        half(Op::ProjP { i, j }, 1.0),
        half(Op::ProjM { i, j }, -1.0),
    ]
}

/// Every external index of `term` but the spinor ends of its chain exchanged for
/// `slots` of it.
fn exchange_slots(term: &mut LorentzTerm, slots: &[usize]) {
    let swap = |k: &mut isize| {
        if *k >= 0 {
            if let Some(&to) = slots.get(*k as usize) {
                *k = to as isize;
            }
        }
    };
    for op in &mut term.ops {
        match op {
            Op::Gamma { mu, .. } => swap(mu),
            Op::Sigma { mu, nu, .. } | Op::Metric { mu, nu } => {
                swap(mu);
                swap(nu);
            }
            Op::P { mu, leg } => {
                swap(mu);
                swap(leg);
            }
            Op::Epsilon { mu, nu, rho, sigma } => {
                swap(mu);
                swap(nu);
                swap(rho);
                swap(sigma);
            }
            _ => {}
        }
    }
}

/// The operators of `term`'s spinor chain from the `row` slot to the `col` slot, which
/// hold every spinor operator of it.
fn spinor_chain(term: &LorentzTerm, row: usize, col: usize) -> Result<Vec<usize>, String> {
    let walked = chain_between(term, row, col)?;
    if term.ops.iter().filter(|op| op.on_spinor_chain()).count() != walked.len() {
        return Err("it has a spinor operator off the chain of its fermion legs".into());
    }
    Ok(walked)
}

/// The operators of `term`'s spinor chain from the `row` slot to the `col` slot.
fn chain_between(term: &LorentzTerm, row: usize, col: usize) -> Result<Vec<usize>, String> {
    let mut walked: Vec<usize> = Vec::new();
    let mut cursor = row as isize;
    while cursor != col as isize {
        let next = term.ops.iter().enumerate().find_map(|(k, op)| {
            let (i, j) = op.spinor_pair()?;
            (i == cursor && !walked.contains(&k)).then_some((k, j))
        });
        let Some((k, j)) = next else {
            return Err("its spinor chain does not run from one fermion leg to the other".into());
        };
        walked.push(k);
        cursor = j;
    }
    Ok(walked)
}

/// The lowest index `term` uses.
fn lowest_index(term: &LorentzTerm) -> isize {
    term.ops
        .iter()
        .flat_map(|op| match *op {
            Op::Gamma { mu, i, j } => vec![mu, i, j],
            Op::Sigma { mu, nu, i, j } => vec![mu, nu, i, j],
            Op::Metric { mu, nu } => vec![mu, nu],
            Op::P { mu, .. } => vec![mu],
            Op::Epsilon { mu, nu, rho, sigma } => vec![mu, nu, rho, sigma],
            Op::Identity { i, j }
            | Op::ProjM { i, j }
            | Op::ProjP { i, j }
            | Op::Gamma5 { i, j }
            | Op::C { i, j } => vec![i, j],
        })
        .min()
        .unwrap_or(0)
}

/// `term` with the chiral factors of a chain carrying a gamma or a `Sigma` gathered into
/// at most one, next to the column slot. A term already in that form is returned as it is.
/// The rewritten chain's spinor indices are below `lowest`.
fn with_chirality_at_the_column(
    term: &LorentzTerm,
    row: usize,
    col: usize,
    lowest: isize,
) -> Result<LorentzTerm, String> {
    let chain = spinor_chain(term, row, col)?;
    let carrier = |k: usize| matches!(term.ops[k], Op::Gamma { .. } | Op::Sigma { .. });
    let chiral = |k: usize| !carrier(k) && !matches!(term.ops[k], Op::Identity { .. });
    let n_carriers = chain.iter().filter(|&&k| carrier(k)).count();
    let n_chiral = chain.iter().filter(|&&k| chiral(k)).count();
    if n_carriers == 0 || n_chiral == 0 || (n_chiral == 1 && chiral(chain[chain.len() - 1])) {
        return Ok(term.clone());
    }
    // `(x + y γ⁵) / 2^halves`, each factor moved through the gammas after it.
    let (mut x, mut y, mut scale) = (1.0f64, 0.0f64, 1.0f64);
    for (at, &k) in chain.iter().enumerate() {
        let (p, q, half) = match term.ops[k] {
            Op::ProjM { .. } => (1.0, -1.0, 0.5),
            Op::ProjP { .. } => (1.0, 1.0, 0.5),
            Op::Gamma5 { .. } => (0.0, 1.0, 1.0),
            _ => continue,
        };
        let after = chain[at + 1..]
            .iter()
            .filter(|&&m| matches!(term.ops[m], Op::Gamma { .. }))
            .count();
        let q = if after % 2 == 1 { -q } else { q };
        (x, y) = (x * p + y * q, x * q + y * p);
        scale *= half;
    }
    let mut out = LorentzTerm {
        coeff: term.coeff * scale,
        ops: (0..term.ops.len())
            .filter(|k| !chain.contains(k))
            .map(|k| term.ops[k].clone())
            .collect(),
    };
    let carriers: Vec<usize> = chain.iter().copied().filter(|&k| carrier(k)).collect();
    let ends_in_chirality = y != 0.0;
    let mut at = row as isize;
    for (n, &k) in carriers.iter().enumerate() {
        let to = if n + 1 == carriers.len() && !ends_in_chirality {
            col as isize
        } else {
            lowest - 1 - n as isize
        };
        out.ops.push(match term.ops[k] {
            Op::Gamma { mu, .. } => Op::Gamma { mu, i: at, j: to },
            Op::Sigma { mu, nu, .. } => Op::Sigma {
                mu,
                nu,
                i: at,
                j: to,
            },
            _ => unreachable!("a carrier is a Gamma or a Sigma"),
        });
        at = to;
    }
    let (i, j) = (at, col as isize);
    if x == 0.0 && y == 0.0 {
        out.coeff = 0.0;
    } else if !ends_in_chirality {
        out.coeff *= x;
    } else if x == 0.0 {
        out.coeff *= y;
        out.ops.push(Op::Gamma5 { i, j });
    } else if x == y {
        out.coeff *= 2.0 * x;
        out.ops.push(Op::ProjP { i, j });
    } else {
        // A product of projectors and `γ⁵` is `1`, `±γ⁵` or a multiple of one projector.
        out.coeff *= 2.0 * x;
        out.ops.push(Op::ProjM { i, j });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `[γ^μ γ_μ]_{21} 1_{43}` and `[γ^μ γ^ν]_{21} [γ_μ γ_ν]_{43}`: the first chain is no
    /// tensor, whose reading no row against MadGraph holds, and is refused by name.
    #[test]
    fn a_contact_chain_of_two_gammas_is_read_only_against_another_chain() {
        let gamma = |mu, i, j| Op::Gamma { mu, i, j };
        let line = |row, col| ContactLine {
            row,
            col,
            against_arrow: false,
        };
        let read = |ops: Vec<Op>| {
            let term = LorentzTerm { coeff: 1.0, ops };
            evaluated_contact_terms(&[term], &[line(1, 0), line(3, 2)], None)
        };
        let alone = read(vec![
            gamma(-1, 1, -3),
            gamma(-1, -3, 0),
            Op::Identity { i: 3, j: 2 },
        ]);
        assert!(
            alone.as_ref().is_err_and(|why| why.contains("two gammas")),
            "{alone:?}"
        );
        let tensor = read(vec![
            gamma(-1, 1, -3),
            gamma(-2, -3, 0),
            gamma(-1, 3, -4),
            gamma(-2, -4, 2),
        ]);
        assert_eq!(tensor.unwrap().len(), 1);
    }
}
