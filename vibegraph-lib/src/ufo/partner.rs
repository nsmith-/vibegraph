//! Normal forms in which a vertex's terms are compared with those of its
//! Hermitian partner, whatever spelling, slot order or dummy names each is written in.

use std::collections::BTreeMap;

use super::color::{ColorAtom, ColorExpr};
use super::lorentz::{compute_spin_map, LorentzOp as Op, LorentzStructure};

/// A structure's terms summed by what they are made of, each with its coefficient in units
/// of `1e-9`.
pub(super) type ChainForm = Vec<(TermForm, i64)>;

/// What a term is made of: its chains, by their row slots, and the factors off them.
type TermForm = (Vec<Chain>, Vec<String>);

/// A fermion chain: its ends, row first, or in slot order where it carries no gamma and
/// reads the same from either (`CΓᵀC⁻¹ = Γ`); its `Gamma`s and `Sigma`s in order; and
/// whether a `γ⁵` closes it.
type Chain = ((isize, isize), Vec<String>, bool);

/// The normal form of a Lorentz structure on the slots `slots` gives its own, or, with
/// `image` set, of its image `γ⁰L†γ⁰` with every momentum reversed (see
/// [`UFOModel::conjugate_couplings`](super::UFOModel::conjugate_couplings)), and the sign
/// taken out of it.
///
/// Every Lorentz index is named by what it meets, a metric is contracted away, and the
/// chiral factors (`P_L`, `P_R`, `γ⁵`) of each chain are commuted to its column end and
/// expanded on `1` and `γ⁵`. Equal structures written in different term orders, dummy names
/// or projector placements have equal normal forms, and so do a structure and its negative.
/// `None` for a structure with a `C`, or with a spinor operator off the chains that join its
/// fermions.
///
/// A tensor index of a spin-2 leg (see [`on_slot`]) is carried like any other, so that
/// such a vertex pairs with its partner and the evaluator is what refuses it, for its spin.
pub(super) fn chain_form(
    structure: &LorentzStructure,
    slots: &[usize],
    image: bool,
) -> Option<(ChainForm, i8)> {
    let is_fermion = |s: isize| {
        usize::try_from(s).is_ok_and(|s| structure.spins.get(s).is_some_and(|&spin| spin == 2))
    };
    let fermions = structure.spins.iter().filter(|&&spin| spin == 2).count();
    let slot = |s: isize| on_slot(slots, s);
    let mut form = BTreeMap::new();
    for term in &structure.expr {
        let ops = metrics_contracted(&term.ops);
        // Each chain from the row slot, which an operator holds as its first index, to its
        // column; the image reads it from the column.
        let mut chains: Vec<(isize, isize, Vec<usize>)> = Vec::new();
        let rows = ops
            .iter()
            .filter_map(Op::spinor_pair)
            .filter_map(|(i, _)| is_fermion(i).then_some(i));
        for row in rows {
            let mut walked: Vec<usize> = Vec::new();
            let mut cursor = row;
            while walked.is_empty() || !is_fermion(cursor) {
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
            let (start, end) = if image {
                walked.reverse();
                (cursor, row)
            } else {
                (row, cursor)
            };
            chains.push((slot(start), slot(end), walked));
        }
        chains.sort();
        let on_chains = chains
            .iter()
            .map(|(.., walked)| walked.len())
            .sum::<usize>();
        if 2 * chains.len() != fermions
            || on_chains != ops.iter().filter(|op| op.on_spinor_chain()).count()
        {
            return None;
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
        let mut negative = false;
        // The products of one part, on `1` or on `γ⁵`, of every chain read so far.
        let mut parts: Vec<(Vec<Chain>, f64)> = vec![(Vec::new(), term.coeff)];
        for (start, end, walked) in &chains {
            // Chiral factor `(x + y γ⁵) / scale`, moved to the column end: through a gamma
            // `γ⁵` changes sign, through a `Sigma` not.
            let (mut x, mut y) = (1i64, 0i64);
            let mut scale = 1i64;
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
                    Op::ProjM { .. } => Some((if image { (1, 1) } else { (1, -1) }, 2)),
                    Op::ProjP { .. } => Some((if image { (1, -1) } else { (1, 1) }, 2)),
                    Op::Gamma5 { .. } => Some((if image { (0, -1) } else { (0, 1) }, 1)),
                    _ => return None,
                };
                if let Some(((p, q), halves)) = factor {
                    let q = q * flip;
                    (x, y) = (x * p + y * q, x * q + y * p);
                    scale *= halves;
                }
            }
            let ends = if carriers.is_empty() {
                (*start.min(end), *start.max(end))
            } else {
                (*start, *end)
            };
            parts = parts
                .iter()
                .flat_map(|(read, coeff)| {
                    [(false, x), (true, y)].map(|(g5, part)| {
                        let mut read = read.clone();
                        read.push((ends, carriers.clone(), g5));
                        (read, coeff * part as f64 / scale as f64)
                    })
                })
                .filter(|(_, coeff)| *coeff != 0.0)
                .collect();
        }
        let mut factors: Vec<String> = Vec::new();
        for (k, op) in ops.iter().enumerate() {
            match *op {
                Op::P { mu, leg } => {
                    negative ^= image;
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
                _ => {}
            }
        }
        factors.sort();
        for (mut read, coeff) in parts {
            read.sort();
            let value = if negative { -coeff } else { coeff };
            *form.entry((read, factors.clone())).or_insert(0i64) += (value * 1e9).round() as i64;
        }
    }
    form.retain(|_, v| *v != 0);
    let negative = form.values().next().is_some_and(|&v| v < 0);
    if negative {
        form.values_mut().for_each(|v| *v = -*v);
    }
    Some((form.into_iter().collect(), if negative { -1 } else { 1 }))
}

/// The image `γ⁰L†γ⁰` of a structure, with every momentum reversed, on the slots `slots`
/// gives its own, times `weight`: each chain reversed, `P_L` and `P_R`
/// exchanged, `γ⁵` negated, and `−1` per momentum. It is its own inverse.
///
/// Where two particles or two antiparticles meet, reversing the chain leaves it ending on
/// one of the slots `rows` it should start from. A chain of chiral factors reads the same from
/// either end (`CΓᵀC⁻¹ = Γ`). One with a `γ` or `σ` does not, and `None` is returned for it:
/// the order such a vertex's two fermions are read in is not fixed by the UFO file, and
/// MadGraph's own amplitude changes chirality with the order the process names them in. Also
/// `None` for a structure with a `C`.
pub(super) fn image(
    structure: &LorentzStructure,
    slots: &[usize],
    rows: &[usize],
    weight: f64,
) -> Option<LorentzStructure> {
    let to = |k: isize| if k >= 0 { on_slot(slots, k) } else { k };
    let mut out = structure.clone();
    for (s, &spin) in structure.spins.iter().enumerate() {
        out.spins[slots[s]] = spin;
    }
    for term in &mut out.expr {
        term.coeff *= weight;
        for op in &mut term.ops {
            *op = match *op {
                Op::Gamma { mu, i, j } => Op::Gamma {
                    mu: to(mu),
                    i: to(j),
                    j: to(i),
                },
                Op::Sigma { mu, nu, i, j } => Op::Sigma {
                    mu: to(mu),
                    nu: to(nu),
                    i: to(j),
                    j: to(i),
                },
                Op::Identity { i, j } => Op::Identity { i: to(j), j: to(i) },
                Op::ProjM { i, j } => Op::ProjP { i: to(j), j: to(i) },
                Op::ProjP { i, j } => Op::ProjM { i: to(j), j: to(i) },
                Op::Gamma5 { i, j } => {
                    term.coeff = -term.coeff;
                    Op::Gamma5 { i: to(j), j: to(i) }
                }
                Op::P { mu, leg } => {
                    term.coeff = -term.coeff;
                    Op::P {
                        mu: to(mu),
                        leg: to(leg),
                    }
                }
                Op::Metric { mu, nu } => Op::Metric {
                    mu: to(mu),
                    nu: to(nu),
                },
                Op::Epsilon { mu, nu, rho, sigma } => Op::Epsilon {
                    mu: to(mu),
                    nu: to(nu),
                    rho: to(rho),
                    sigma: to(sigma),
                },
                Op::C { .. } => return None,
            };
        }
        let ends = |op: &Op| {
            op.spinor_pair()
                .is_some_and(|(_, j)| usize::try_from(j).is_ok_and(|j| rows.contains(&j)))
        };
        let last: Vec<usize> = (0..term.ops.len())
            .filter(|&k| ends(&term.ops[k]))
            .collect();
        for last in last {
            // The whole chain is read before any of it is turned.
            let mut chain = vec![last];
            let mut cursor = term.ops[last].spinor_pair()?.0;
            while let Some(k) = (0..term.ops.len()).find(|&k| {
                !chain.contains(&k) && term.ops[k].spinor_pair().is_some_and(|(_, j)| j == cursor)
            }) {
                chain.push(k);
                cursor = term.ops[k].spinor_pair()?.0;
            }
            for k in chain {
                if matches!(term.ops[k], Op::Gamma { .. } | Op::Sigma { .. }) {
                    return None;
                }
                let (i, j) = term.ops[k].spinor_pair_mut()?;
                std::mem::swap(i, j);
            }
        }
    }
    out.spin_map = compute_spin_map(&out.expr, out.spins.len()).ok()?;
    Some(out)
}

/// The external index `index` on the slot `slots` gives its own. UFO writes the two tensor
/// indices of a spin-2 leg as `1000` and `2000` more than its slot.
fn on_slot(slots: &[usize], index: isize) -> isize {
    let index = index as usize;
    (index / 1000 * 1000 + slots[index % 1000]) as isize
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ufo::lorentz::LorentzTerm;

    /// A spin-2 leg's two tensor indices are read as belonging to its slot, in a structure
    /// and in its image alike: a graviton contact `h^{μν} V_μ ψ̄ γ_ν P_L χ` is paired with
    /// its partner like any other vertex, and it is the evaluator that refuses it.
    #[test]
    fn a_spin_two_legs_tensor_indices_follow_its_slot() {
        let contact = |row, col, vector, graviton: isize| LorentzStructure {
            name: "FFVT".into(),
            python_name: "FFVT".into(),
            structure: String::new(),
            spin_map: Vec::new(),
            spins: vec![2, 2, 3, 5],
            expr: vec![LorentzTerm {
                coeff: 1.0,
                ops: vec![
                    Op::Metric {
                        mu: vector,
                        nu: 1000 + graviton,
                    },
                    Op::Gamma {
                        mu: 2000 + graviton,
                        i: row,
                        j: -1,
                    },
                    Op::ProjM { i: -1, j: col },
                ],
            }],
        };
        let own = contact(1, 0, 2, 3);
        let slots = [1, 0, 2, 3];
        let form = |s: &LorentzStructure, slots: &[usize], image| chain_form(s, slots, image);
        assert!(form(&own, &[0, 1, 2, 3], false).is_some());
        assert_eq!(
            form(&own, &slots, true),
            form(
                &image(&own, &slots, &[1], 1.0).unwrap(),
                &[0, 1, 2, 3],
                false
            )
        );
        let moved = form(&own, &[0, 1, 3, 2], false);
        assert_eq!(moved, form(&contact(1, 0, 3, 2), &[0, 1, 2, 3], false));
        assert_ne!(moved, form(&own, &[0, 1, 2, 3], false));
    }

    /// A chain without a gamma is the same written from either end, one with a gamma is not:
    /// `P_R(2,1)` is `P_R(1,2)`, and `γ^μ(2,1)` is not `γ^μ(1,2)`.
    #[test]
    fn only_a_gamma_free_chain_has_no_direction() {
        let form = |op: Op| {
            let structure = LorentzStructure {
                name: "FF".into(),
                python_name: "FF".into(),
                structure: String::new(),
                spin_map: Vec::new(),
                spins: vec![2, 2, 3],
                expr: vec![LorentzTerm {
                    coeff: 1.0,
                    ops: vec![op],
                }],
            };
            chain_form(&structure, &[0, 1, 2], false).unwrap()
        };
        let [down, up] = [(1, 0), (0, 1)];
        let projector = |(i, j)| form(Op::ProjP { i, j });
        assert_eq!(projector(down), projector(up));
        let gamma = |(i, j)| form(Op::Gamma { mu: 2, i, j });
        assert_ne!(gamma(down), gamma(up));
    }
}
