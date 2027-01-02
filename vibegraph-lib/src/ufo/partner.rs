//! Normal forms in which a two-fermion vertex's terms are compared with those of its
//! Hermitian partner, whatever spelling, slot order or dummy names each is written in.

use std::collections::BTreeMap;

use super::color::{ColorAtom, ColorExpr};
use super::lorentz::{LorentzOp as Op, LorentzStructure};

/// A two-fermion structure's terms summed by what they are made of: the slot of the
/// chain's row end, the chain's `Gamma`s and `Sigma`s in order, the factors off the chain,
/// and whether a `γ⁵` closes it; each with its coefficient in units of `1e-9`.
pub(super) type ChainForm = Vec<((Option<isize>, Vec<String>, Vec<String>, bool), i64)>;

/// The normal form of a two-fermion Lorentz structure on the slots `slots` gives its own,
/// or, with `image` set, of its image `γ⁰L†γ⁰` with every momentum reversed (see
/// [`UFOModel::conjugate_couplings`](super::UFOModel::conjugate_couplings)), and the sign
/// taken out of it.
///
/// Every Lorentz index is named by what it meets, a metric is contracted away, and the
/// chiral factors (`P_L`, `P_R`, `γ⁵`) are commuted to the column end and expanded on `1`
/// and `γ⁵`. Equal structures written in different term orders, dummy names or projector
/// placements have equal normal forms, and so do a structure and its negative. `None` for
/// a structure with other than two fermion slots, a `C`, or a spinor operator off the
/// chain.
pub(super) fn chain_form(
    structure: &LorentzStructure,
    slots: &[usize],
    image: bool,
) -> Option<(ChainForm, i8)> {
    let fermions: Vec<isize> = (0..structure.spins.len())
        .filter(|&s| structure.spins[s] == 2)
        .map(|s| s as isize)
        .collect();
    let &[a, b] = fermions.as_slice() else {
        return None;
    };
    let conjugate = image;
    let slot = |s: isize| slots[s as usize] as isize;
    let mut form = BTreeMap::new();
    for term in &structure.expr {
        let ops = metrics_contracted(&term.ops);
        // The row slot is the fermion slot an operator holds as its first index.
        let row = ops
            .iter()
            .filter_map(Op::spinor_pair)
            .find_map(|(i, _)| [a, b].contains(&i).then_some(i))?;
        let col = if row == a { b } else { a };
        // The chain from the row; the image reads it from the column.
        let mut walked: Vec<usize> = Vec::new();
        let (start, end) = if conjugate { (col, row) } else { (row, col) };
        let mut cursor = start;
        while cursor != end {
            let (k, (i, j)) = ops
                .iter()
                .enumerate()
                .filter(|(k, _)| !walked.contains(k))
                .find_map(|(k, op)| {
                    op.spinor_pair()
                        .filter(|&(i, j)| i == cursor || j == cursor)
                        .map(|e| (k, e))
                })?;
            walked.push(k);
            cursor = if i == cursor { j } else { i };
        }
        // What the index `mu` of operator `k` meets: an external slot, a momentum, or
        // another operator's index, numbered in the order the names are asked for.
        let mut dummies: Vec<isize> = Vec::new();
        let mut name = |k: usize, mu: isize| -> String {
            if mu >= 0 {
                return format!("E{}", slot(mu));
            }
            let momentum = ops.iter().enumerate().find_map(|(other, op)| match *op {
                Op::P { mu: m, leg } if m == mu && other != k => Some(leg),
                _ => None,
            });
            if let Some(leg) = momentum {
                return format!("P{}", slot(leg));
            }
            let n = dummies.iter().position(|&d| d == mu).unwrap_or_else(|| {
                dummies.push(mu);
                dummies.len() - 1
            });
            format!("D{n}")
        };
        // Chiral factor `(x + y γ⁵) / scale`, moved to the column end: through a gamma
        // `γ⁵` changes sign, through a `Sigma` not.
        let (mut x, mut y) = (1i64, 0i64);
        let mut scale = 1i64;
        let mut negative = false;
        let mut carriers: Vec<String> = Vec::new();
        for (pos, &k) in walked.iter().enumerate() {
            let gammas_after = walked[pos + 1..]
                .iter()
                .filter(|&&q| matches!(ops[q], Op::Gamma { .. }))
                .count() as i64;
            let flip = if gammas_after % 2 == 0 { 1 } else { -1 };
            let factor = match ops[k] {
                Op::Gamma { mu, .. } => {
                    carriers.push(format!("G{}", name(k, mu)));
                    None
                }
                Op::Sigma { mu, nu, .. } => {
                    let mut pair = [name(k, mu), name(k, nu)];
                    negative ^= sort_parity(&mut pair);
                    carriers.push(format!("S{}", pair.join(",")));
                    None
                }
                Op::Identity { .. } => None,
                // γ⁰P_L†γ⁰ = P_R and γ⁰γ⁵†γ⁰ = −γ⁵ under conjugation.
                Op::ProjM { .. } => Some((if conjugate { (1, 1) } else { (1, -1) }, 2)),
                Op::ProjP { .. } => Some((if conjugate { (1, -1) } else { (1, 1) }, 2)),
                Op::Gamma5 { .. } => Some((if conjugate { (0, -1) } else { (0, 1) }, 1)),
                _ => return None,
            };
            if let Some(((p, q), halves)) = factor {
                let q = q * flip;
                (x, y) = (x * p + y * q, x * q + y * p);
                scale *= halves;
            }
        }
        let mut factors: Vec<String> = Vec::new();
        for (k, op) in ops.iter().enumerate() {
            match *op {
                Op::P { mu, leg } => {
                    negative ^= conjugate;
                    let met = name(k, mu);
                    if met.starts_with('E') {
                        factors.push(format!("{met}:P{}", slot(leg)));
                    } else if met.starts_with('P') {
                        // Each of the two momenta names the other.
                        let mut pair = [met, format!("P{}", slot(leg))];
                        pair.sort();
                        factors.push(pair.join("."));
                    }
                }
                Op::Metric { mu, nu } => {
                    let mut pair = [name(k, mu), name(k, nu)];
                    pair.sort();
                    factors.push(format!("M{}", pair.join(",")));
                }
                Op::Epsilon { mu, nu, rho, sigma } => {
                    let mut args = [mu, nu, rho, sigma].map(|m| name(k, m));
                    negative ^= sort_parity(&mut args);
                    factors.push(format!("e{}", args.join(",")));
                }
                Op::C { .. } => return None,
                _ if !walked.contains(&k) => return None,
                _ => {}
            }
        }
        factors.sort();
        let coeff = if negative { -term.coeff } else { term.coeff };
        for (g5, part) in [(false, x), (true, y)] {
            if part == 0 {
                continue;
            }
            let value = coeff * part as f64 / scale as f64;
            // `CΓᵀC⁻¹ = Γ` for a chain of chiral factors alone, so either end is its row.
            let row = (!carriers.is_empty()).then_some(slot(start));
            let key = (row, carriers.clone(), factors.clone(), g5);
            *form.entry(key).or_insert(0i64) += (value * 1e9).round() as i64;
        }
    }
    form.retain(|_, v| *v != 0);
    let negative = form.values().next().is_some_and(|&v| v < 0);
    if negative {
        form.values_mut().for_each(|v| *v = -*v);
    }
    Some((form.into_iter().collect(), if negative { -1 } else { 1 }))
}

/// `ops` with every `Metric` that holds a summed index contracted into the operator at
/// the index's other end.
fn metrics_contracted(ops: &[Op]) -> Vec<Op> {
    let mut ops = ops.to_vec();
    while let Some((at, from, to)) = ops.iter().enumerate().find_map(|(k, op)| match *op {
        Op::Metric { mu, nu } if mu < 0 && mu != nu => Some((k, mu, nu)),
        Op::Metric { mu, nu } if nu < 0 && mu != nu => Some((k, nu, mu)),
        _ => None,
    }) {
        ops.remove(at);
        for op in &mut ops {
            match op {
                Op::Gamma { mu, .. } | Op::P { mu, .. } => rename(mu, from, to),
                Op::Sigma { mu, nu, .. } | Op::Metric { mu, nu } => {
                    rename(mu, from, to);
                    rename(nu, from, to);
                }
                Op::Epsilon { mu, nu, rho, sigma } => {
                    for index in [mu, nu, rho, sigma] {
                        rename(index, from, to);
                    }
                }
                _ => {}
            }
        }
    }
    ops
}

fn rename(index: &mut isize, from: isize, to: isize) {
    if *index == from {
        *index = to;
    }
}

/// Sorts `names` and returns whether the permutation is odd.
fn sort_parity(names: &mut [String]) -> bool {
    let mut odd = false;
    for end in (1..names.len()).rev() {
        for k in 0..end {
            if names[k] > names[k + 1] {
                names.swap(k, k + 1);
                odd = !odd;
            }
        }
    }
    odd
}

/// The normal form of a colour structure on the slots `slots` gives its own, or, with
/// `image` set, of its Hermitian conjugate (`T → T†`, `Epsilon ↔ EpsilonBar`,
/// `K6 ↔ K6Bar`), and the sign taken out of it. Of the namings of the summed indices, the
/// one whose text sorts first is taken; a structure with more than four keeps its own.
pub(super) fn colour_form(expr: &ColorExpr, slots: &[usize], image: bool) -> (String, i8) {
    let mut dummies: Vec<i32> = Vec::new();
    for atom in &expr.atoms {
        for index in atom_indices(atom) {
            if index < 0 && !dummies.contains(&index) {
                dummies.push(index);
            }
        }
    }
    let n = dummies.len();
    let orders = if n <= 4 {
        itertools::Itertools::permutations(0..n, n).collect()
    } else {
        vec![(0..n).collect::<Vec<_>>()]
    };
    orders
        .into_iter()
        .map(|order| {
            let name = |index: i32| match dummies.iter().position(|&d| d == index) {
                Some(k) => format!("d{}", order[k]),
                None => format!("{}", slots[index as usize - 1]),
            };
            let mut negative = false;
            let mut atoms: Vec<String> = expr
                .atoms
                .iter()
                .map(|atom| colour_atom_form(atom, &name, image, &mut negative))
                .collect();
            atoms.sort();
            let text = format!("{}*{}", expr.coeff, atoms.join("*"));
            (text, if negative { -1 } else { 1 })
        })
        .min()
        .unwrap_or_default()
}

fn atom_indices(atom: &ColorAtom) -> Vec<i32> {
    match atom {
        ColorAtom::T(adjoint, i, j) | ColorAtom::T6(adjoint, i, j) => {
            adjoint.iter().copied().chain([*i, *j]).collect()
        }
        ColorAtom::Tr(adjoint) => adjoint.clone(),
        ColorAtom::F(a, b, c)
        | ColorAtom::D(a, b, c)
        | ColorAtom::Epsilon(a, b, c)
        | ColorAtom::EpsilonBar(a, b, c)
        | ColorAtom::K6(a, b, c)
        | ColorAtom::K6Bar(a, b, c) => vec![*a, *b, *c],
    }
}

fn colour_atom_form(
    atom: &ColorAtom,
    name: &impl Fn(i32) -> String,
    image: bool,
    negative: &mut bool,
) -> String {
    let chain = |head: &str, adjoint: &[i32], i: i32, j: i32| {
        let mut names: Vec<String> = adjoint.iter().map(|&a| name(a)).collect();
        let (i, j) = if image {
            names.reverse();
            (j, i)
        } else {
            (i, j)
        };
        names.extend([name(i), name(j)]);
        format!("{head}({})", names.join(","))
    };
    let mut three = |head: &str, indices: [i32; 3], antisymmetric: bool| {
        let mut names = indices.map(name);
        *negative ^= sort_parity(&mut names) && antisymmetric;
        format!("{head}({})", names.join(","))
    };
    let sextet = |head: &str, m: i32, i: i32, j: i32| {
        let mut pair = [name(i), name(j)];
        pair.sort();
        format!("{head}({},{})", name(m), pair.join(","))
    };
    match *atom {
        ColorAtom::T(ref adjoint, i, j) => chain("T", adjoint, i, j),
        ColorAtom::T6(ref adjoint, i, j) => chain("T6", adjoint, i, j),
        ColorAtom::Tr(ref adjoint) => {
            let mut names: Vec<String> = adjoint.iter().map(|&a| name(a)).collect();
            if image {
                names.reverse();
            }
            format!("Tr({})", names.join(","))
        }
        ColorAtom::F(a, b, c) => three("f", [a, b, c], true),
        ColorAtom::D(a, b, c) => three("d", [a, b, c], false),
        ColorAtom::Epsilon(a, b, c) => three(
            if image { "EpsilonBar" } else { "Epsilon" },
            [a, b, c],
            true,
        ),
        ColorAtom::EpsilonBar(a, b, c) => three(
            if image { "Epsilon" } else { "EpsilonBar" },
            [a, b, c],
            true,
        ),
        ColorAtom::K6(m, i, j) => sextet(if image { "K6Bar" } else { "K6" }, m, i, j),
        ColorAtom::K6Bar(m, i, j) => sextet(if image { "K6" } else { "K6Bar" }, m, i, j),
    }
}
