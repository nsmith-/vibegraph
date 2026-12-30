//! Pass 3b: constant-fold an [`Ast<Sym>`] into a folded [`Ast<Const>`] plus two deduped
//! constant pools.
//!
//! The folded structure (op tags, children, leaf *kinds*+indices) is independent of the
//! parameter card and the scalar field `F`, so it is built once ([`Folded::build`]). The
//! numeric pools are rebuilt cheaply per `(EvaluatedModel, F)` ([`Folded::pools`]):
//! `consts_c` (complex couplings) and `consts_f` (real masses/widths/coeffs) are kept
//! separate so real chains multiply in `F`.
//!
//! Two rewrites bracket the folding. Before it, each product's constant factors are
//! gathered into one sub-product (`collect_constant_factors`), so a chain of constant
//! scalings folds to a single pool entry. After it, a scalar sum's constant-weighted
//! terms become one [`Op::AddScaled`] (`fuse_scaled_sums`), so each weight is a
//! multiply-add inside the sum.

use std::collections::{HashMap, HashSet};

use num_complex::Complex64;
use num_traits::FromPrimitive;

use super::analysis::{self, NodeAnalysis, NodeType};
use super::ast::{Ast, AstBuilder, InterningBuilder};
use super::layout::Program;
use super::op::{Const, ConstKind, NodeId, Op, Sym};
use super::run::{apply, EvalEnv};
use super::tree::Tree;
use super::waveform_slot::WaveformSlot;
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::numbers::Charge;
use crate::helas::repr::{Real, C};
use crate::ufo::couplings::CouplingId;
use crate::ufo::expr::{BinOp, Expr};
use crate::ufo::particles::ParticleId;
use crate::ufo::{EvaluatedModel, UFOModel};

/// A request for one entry of the real pool. `Coeff` stores the `f64` bit pattern so the
/// request is hashable/dedupable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RealReq {
    Mass(ParticleId),
    Width(ParticleId),
    Coeff(u64),
    /// `Op::CoeffRat` with `imag == false`: resolves to `num/den`.
    Rat(i64, i64),
}

/// A request for one entry of the complex pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ComplexReq {
    Coupling(CouplingId),
    /// `Op::CoeffRat` with `imag == true`: resolves to `i·num/den`.
    Rat(i64, i64),
}

/// One entry of the folded external-leg table: everything an `Op::External` node
/// needs to build its wavefunction, resolved from the symbolic leaf and its `Mass`
/// child so the folded node is a bare `Const::Ext(u32)` with no children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ExtLeg {
    /// Index into the process's external momenta/helicities.
    pub(crate) leg_idx: u32,
    /// UFO spin code (2s+1).
    pub(crate) spin: i32,
    pub(crate) charge: Charge,
    /// Whether this leg is an incoming external (see [`Sym::Ext`]).
    pub(crate) incoming: bool,
    /// The leg's mass: index into `consts_f`.
    pub(crate) mass: u32,
    /// Baked helicity of this entry, or `None` to read the per-evaluation helicity
    /// assignment. `Some` entries are produced only by [`Folded::expand_helicities`],
    /// which specializes each `External` leaf to one `(leg, helicity)` pair.
    pub(crate) hel: Option<i8>,
}

/// The folded, card-independent skeleton plus the pool specifications that resolve it.
#[derive(Debug, Clone)]
pub(crate) struct Folded {
    /// Same structure as the symbolic AST, with leaves rewritten to pool indices. The
    /// canonical folded arena the analysis and typed instruction stream are derived from;
    /// the runtime executes the derived [`Program`], so this is otherwise read only by the
    /// structural tests and op-coverage checks.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) ast: Ast<Const>,
    /// `consts_c[i] = resolve(pool_c[i])`.
    pool_c: Vec<ComplexReq>,
    /// `consts_f[j] = resolve(pool_f[j])`.
    pool_f: Vec<RealReq>,
    /// `Const::Ext(k)` resolves to `pool_ext[k]`.
    pool_ext: Vec<ExtLeg>,
    /// Constant sub-graph arena: every card-time-constant node reachable from a folded
    /// composite. Its leaves read the base `consts_c`/`consts_f`; a single forward pass
    /// in [`pools`](Self::pools) resolves the folded-composite values once per card.
    /// Empty when the amplitude has no foldable constant composite.
    const_ast: Ast<Const>,
    /// [`const_ast`](Self::const_ast) node ids whose evaluated complex value appends to
    /// `consts_c` after the base entries, in the order the folded leaves reference them
    /// (`consts_c[pool_c.len() + k]` is entry `fold_complex[k]`).
    fold_complex: Box<[NodeId]>,
    /// [`const_ast`](Self::const_ast) node ids whose evaluated real value appends to
    /// `consts_f` after the base entries.
    fold_real: Box<[NodeId]>,
    /// Static per-node annotations of `ast` (output type, constness, momentum id,
    /// helicity support), computed once from the card-independent skeleton.
    analysis: NodeAnalysis,
    /// The typed instruction stream the runtime executes against per-class result
    /// arenas, lowered once from `ast` + `analysis`.
    program: Program,
}

impl Folded {
    /// Build the folded skeleton from the symbolic AST, deduping constants into the
    /// pool specs.
    ///
    /// An `External`'s symbolic `Mass` child is absorbed into its [`ExtLeg`] table
    /// entry (as a `consts_f` index), so the folded node is a childless leaf; the
    /// rebuild keeps only nodes still reachable from the root, dropping the orphaned
    /// `Mass` nodes from the arena.
    pub(crate) fn build(sym: &Ast<Sym>) -> Folded {
        let mut pool_c: Vec<ComplexReq> = Vec::new();
        let mut c_index: HashMap<ComplexReq, u32> = HashMap::new();
        let mut pool_f: Vec<RealReq> = Vec::new();
        let mut f_index: HashMap<RealReq, u32> = HashMap::new();
        let mut pool_ext: Vec<ExtLeg> = Vec::new();
        let mut ext_index: HashMap<ExtLeg, u32> = HashMap::new();

        let mut intern_c = |req: ComplexReq| -> u32 {
            *c_index.entry(req).or_insert_with(|| {
                pool_c.push(req);
                (pool_c.len() - 1) as u32
            })
        };
        let mut intern_f = |req: RealReq| -> u32 {
            *f_index.entry(req).or_insert_with(|| {
                pool_f.push(req);
                (pool_f.len() - 1) as u32
            })
        };

        // Reachability from the root, not descending into `External` (its Mass child
        // moves into the leg table and would otherwise linger as an orphan node).
        let mut reachable = vec![false; sym.len()];
        let mut stack = vec![sym.root()];
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut reachable[n as usize], true) {
                continue;
            }
            if sym.value(n).op != Op::External {
                stack.extend_from_slice(sym.children_ids(n));
            }
        }

        let mut builder = AstBuilder::new();
        // remap[old id] = new id; only meaningful for reachable nodes.
        let mut remap = vec![u32::MAX; sym.len()];
        for id in sym.iter() {
            if !reachable[id as usize] {
                continue;
            }
            let node = sym.value(id);
            let (leaf, children) = match (node.op, node.leaf) {
                (Op::Coupling, Sym::Coupling(cid)) => {
                    (Const::complex(intern_c(ComplexReq::Coupling(cid))), vec![])
                }
                (Op::Mass, Sym::Particle(pid)) => {
                    (Const::real(intern_f(RealReq::Mass(pid))), vec![])
                }
                (Op::Width, Sym::Particle(pid)) => {
                    (Const::real(intern_f(RealReq::Width(pid))), vec![])
                }
                (Op::Coeff, Sym::Coeff(c)) => {
                    (Const::real(intern_f(RealReq::Coeff(c.to_bits()))), vec![])
                }
                (Op::CoeffRat, Sym::Rational { num, den, imag }) => {
                    if imag {
                        (Const::complex(intern_c(ComplexReq::Rat(num, den))), vec![])
                    } else {
                        (Const::real(intern_f(RealReq::Rat(num, den))), vec![])
                    }
                }
                (
                    Op::External,
                    Sym::Ext {
                        leg_idx,
                        spin,
                        charge,
                        incoming,
                    },
                ) => {
                    let mass_child = sym.children_ids(id)[0];
                    let mass_node = sym.value(mass_child);
                    let (Op::Mass, Sym::Particle(pid)) = (mass_node.op, mass_node.leaf) else {
                        panic!("External's child must be a Mass leaf, got {mass_node:?}");
                    };
                    let leg = ExtLeg {
                        leg_idx: leg_idx as u32,
                        spin,
                        charge,
                        incoming,
                        mass: intern_f(RealReq::Mass(pid)),
                        hel: None,
                    };
                    let k = *ext_index.entry(leg).or_insert_with(|| {
                        pool_ext.push(leg);
                        (pool_ext.len() - 1) as u32
                    });
                    (Const::ext(k), vec![])
                }
                _ => (
                    Const::NONE,
                    sym.children_ids(id)
                        .iter()
                        .map(|&c| remap[c as usize])
                        .collect(),
                ),
            };
            remap[id as usize] = builder.add(node.op, leaf, children);
        }

        let ast0 = builder.finish(remap[sym.root() as usize]);
        let an0 = analysis::analyze(&ast0, &pool_ext);
        let ast0 = collect_constant_factors(&ast0, &an0);
        let an0 = analysis::analyze(&ast0, &pool_ext);
        // Read the configuration amplitudes bare, their constant weights applied at
        // read-out, so each term's product has the JAMP sum as its only reader and
        // a second collection merges it into that sum's weight.
        let ast0 = if ast0.iter().any(|id| ast0.value(id).op == Op::Configs) {
            let unit = Const::real(intern_f(RealReq::Coeff(1.0f64.to_bits())));
            let paired = pair_config_weights(&ast0, &an0, unit);
            collect_constant_factors(&paired, &analysis::analyze(&paired, &pool_ext))
        } else {
            ast0
        };
        let an0 = analysis::analyze(&ast0, &pool_ext);

        // Collapse every maximal constant composite (a `Mul`/`Add` subgraph of
        // card-time constants) into a single pool-read leaf, so it is resolved once
        // per parameter card rather than re-evaluated at every phase-space point.
        let folded = fold_constant_subgraphs(&ast0, &an0, pool_c.len() as u32, pool_f.len() as u32);
        let FoldRewrite {
            ast,
            const_ast,
            fold_complex,
            fold_real,
        } = folded;
        let ast = fuse_scaled_sums(&ast, &analysis::analyze(&ast, &pool_ext));

        let analysis = analysis::analyze(&ast, &pool_ext);
        let program = Program::build(&ast, &analysis);
        Folded {
            ast,
            pool_c,
            pool_f,
            pool_ext,
            const_ast,
            fold_complex,
            fold_real,
            analysis,
            program,
        }
    }

    /// The static per-node analysis of the folded arena.
    pub(super) fn analysis(&self) -> &NodeAnalysis {
        &self.analysis
    }

    /// The typed instruction stream lowered from the folded arena.
    pub(super) fn program(&self) -> &Program {
        &self.program
    }

    /// Bake every helicity combination into one arena under an [`Op::Hels`] root:
    /// child `c` is this amplitude's root with every `External` leaf specialized to a
    /// `(leg, hels[c][leg])` entry of the extended leg table. Nodes are hash-consed
    /// across combinations, so a subtree is duplicated only per distinct assignment of
    /// the helicities it actually depends on — each distinct current is computed
    /// exactly once per phase-space point, the FLOP minimum for a full helicity sum
    /// (the sharing MadGraph's helicity recycling extracts by restructuring calls).
    ///
    /// `PMom`/`PMomOut` read only routed momenta, which are helicity-independent, so
    /// they are memoized by their pre-expansion node rather than by (helicity-dependent)
    /// children — sharing them and everything built purely on top of them.
    ///
    /// Per-node arithmetic is unchanged (same kernels, same operand order), so each
    /// combination's amplitude is bit-identical to running the unexpanded arena at that
    /// helicity assignment. The numeric pools are shared with the unexpanded arena:
    /// leaf pool indices are copied verbatim, so one [`pools`](Self::pools) resolution
    /// serves both.
    pub(super) fn expand_helicities(&self, hels: &[Vec<i32>]) -> Folded {
        self.expand(hels, None, |_| {})
    }

    /// [`expand_helicities`](Self::expand_helicities) with combination `c`'s scalar
    /// sums cut to the operands `filters[c]` keeps, and only the nodes still reachable
    /// from each combination's root emitted.
    ///
    /// With the filters [`zero_operand_filter`](Self::zero_operand_filter) computes,
    /// this is the expansion with MadGraph's `ZEROAMP` contributions removed, built
    /// directly: the full expansion is never materialized. Hash-consing may merge two
    /// nodes that differ only in dropped operands; both computed the same value, so
    /// every combination's amplitude is byte-for-byte the unfiltered expansion's.
    pub(super) fn expand_helicities_filtered(
        &self,
        hels: &[Vec<i32>],
        filters: &[OperandFilter],
    ) -> Folded {
        assert_eq!(
            hels.len(),
            filters.len(),
            "one operand filter per combination"
        );
        self.expand(hels, Some(filters), |_| {})
    }

    /// The helicity expansion, optionally filtered (see
    /// [`expand_helicities_filtered`](Self::expand_helicities_filtered)). `traced` sees
    /// each combination's map from unexpanded to expanded node ids once that
    /// combination is emitted; entries of nodes the combination did not reach are
    /// stale.
    fn expand(
        &self,
        hels: &[Vec<i32>],
        filters: Option<&[OperandFilter]>,
        mut traced: impl FnMut(&[NodeId]),
    ) -> Folded {
        let ast = &self.ast;
        let n = ast.len();
        let root = ast.root();

        let mut b = InterningBuilder::new();
        let mut children: Vec<NodeId> = Vec::new();
        // Extended leg table: one entry per (pre-expansion leg entry, baked helicity).
        let mut pool_ext: Vec<ExtLeg> = Vec::new();
        let mut ext_index: HashMap<ExtLeg, u32> = HashMap::new();
        // Momentum read-offs shared across combinations, keyed by pre-expansion id.
        let mut mom_shared: Vec<Option<NodeId>> = vec![None; n];
        // Under a filter: per node, its entry in the combination's filter (or
        // `u32::MAX`), and whether the combination reaches it.
        let mut filtered = vec![u32::MAX; if filters.is_some() { n } else { 0 }];
        let mut reachable = vec![false; if filters.is_some() { n } else { 0 }];
        let mut stack: Vec<NodeId> = Vec::new();

        let mut combo_roots = Vec::with_capacity(hels.len());
        let mut remap = vec![0 as NodeId; n];
        for (c, combo) in hels.iter().enumerate() {
            let filter = filters.map(|f| &f[c].0[..]);
            let kids_of = |filtered: &[u32], id: NodeId| -> &[NodeId] {
                match filter {
                    Some(f) if filtered[id as usize] != u32::MAX => {
                        &f[filtered[id as usize] as usize].1
                    }
                    _ => ast.children_ids(id),
                }
            };
            if let Some(f) = filter {
                for (k, (id, _)) in f.iter().enumerate() {
                    filtered[*id as usize] = k as u32;
                }
                reachable.fill(false);
                reachable[root as usize] = true;
                stack.push(root);
                while let Some(id) = stack.pop() {
                    for &k in kids_of(&filtered, id) {
                        if !reachable[k as usize] {
                            reachable[k as usize] = true;
                            stack.push(k);
                        }
                    }
                }
            }
            for id in ast.iter() {
                if filter.is_some() && !reachable[id as usize] {
                    continue;
                }
                let node = ast.value(id);
                if let Some(shared) = mom_shared[id as usize] {
                    remap[id as usize] = shared;
                    continue;
                }
                let leaf = if node.op == Op::External {
                    let orig = self.pool_ext[node.leaf.index() as usize];
                    let baked = ExtLeg {
                        hel: Some(
                            i8::try_from(combo[orig.leg_idx as usize])
                                .expect("helicity fits in i8"),
                        ),
                        ..orig
                    };
                    let k = *ext_index.entry(baked).or_insert_with(|| {
                        pool_ext.push(baked);
                        (pool_ext.len() - 1) as u32
                    });
                    Const::ext(k)
                } else {
                    node.leaf
                };
                children.clear();
                children.extend(kids_of(&filtered, id).iter().map(|&k| remap[k as usize]));
                let new_id = b.intern(node.op, leaf, &children);
                remap[id as usize] = new_id;
                if matches!(node.op, Op::PMom | Op::PMomOut) {
                    mom_shared[id as usize] = Some(new_id);
                }
            }
            if let Some(f) = filter {
                for (id, _) in f {
                    filtered[*id as usize] = u32::MAX;
                }
            }
            combo_roots.push(remap[root as usize]);
            traced(&remap);
        }
        drop((filtered, reachable, mom_shared, remap, ext_index));
        let hels_root = b.add_unique(Op::Hels, Const::NONE, &combo_roots);
        let expanded = b.finish(hels_root);

        let analysis = analysis::analyze(&expanded, &pool_ext);
        let program = Program::build(&expanded, &analysis);
        Folded {
            ast: expanded,
            pool_c: self.pool_c.clone(),
            pool_f: self.pool_f.clone(),
            pool_ext,
            const_ast: self.const_ast.clone(),
            fold_complex: self.fold_complex.clone(),
            fold_real: self.fold_real.clone(),
            analysis,
            program,
        }
    }

    /// The structurally zero diagram-amplitude contributions of one helicity
    /// combination, as the scalar sums of this (unexpanded) arena to cut and the
    /// operands each keeps.
    ///
    /// A scalar operand of a scalar `Add` (a per-diagram / per-term contribution to a
    /// helicity combination's amplitude or JAMP, or a nested scalar sub-sum) that
    /// evaluates to exactly `0.0` at every probe point is a structural zero: a rational
    /// function of the momenta that vanishes at generic points vanishes identically
    /// (Schwartz–Zippel), so it contributes `+0` to its sum at every kinematic point.
    /// The same holds for a term of an [`Op::AddScaled`], which drops with its weight.
    /// Dropping it, and with it the arena nodes reachable only through it, reproduces
    /// MadGraph's per-`(helicity, diagram)` `ZEROAMP` skipping.
    ///
    /// The removal is guarded to stay bit-for-bit: each cut sum is re-folded over its
    /// surviving operands at every probe point and kept whole unless the result is
    /// byte-identical to the full sum (catching the sole floating-point hazard, a
    /// `-0.0` seed whose sign a dropped `+0.0` would flip).
    ///
    /// The arena is evaluated at `helicities`, one combination at a time: each node's
    /// value is the one its specialization in the helicity expansion takes, so the
    /// decisions are the ones a pass over the whole expansion would make, at the
    /// memory of one unexpanded arena.
    ///
    /// The probe momenta are the caller's generic partonic-CM points (see
    /// [`AmplitudeEvaluator::prune_zero_helicities`](super::compile::AmplitudeEvaluator::prune_zero_helicities)),
    /// so a contribution zeroed only in that frame is dropped within that method's
    /// kinematic contract — the same contract the surviving-combination sum already
    /// assumes.
    pub(super) fn zero_operand_filter(
        &self,
        consts_c: &[C<f64>],
        consts_f: &[f64],
        points: &[Vec<LorentzVector<f64>>],
        helicities: &[i32],
    ) -> OperandFilter {
        let survivors = zero_operand_survivors(
            &self.ast,
            self.ext_legs(),
            consts_c,
            consts_f,
            points,
            helicities,
        );
        OperandFilter(
            survivors
                .into_iter()
                .enumerate()
                .filter_map(|(id, s)| s.map(|s| (id as NodeId, s.into_boxed_slice())))
                .collect(),
        )
    }

    /// The helicity expansion with each combination's map from unexpanded to expanded
    /// node ids, for checks that relate a decision made on the expansion to the
    /// combination and unexpanded node it was made for.
    #[cfg(test)]
    pub(super) fn expand_helicities_traced(&self, hels: &[Vec<i32>]) -> (Folded, Vec<Vec<NodeId>>) {
        let mut remaps = Vec::with_capacity(hels.len());
        let expanded = self.expand(hels, None, |remap| remaps.push(remap.to_vec()));
        (expanded, remaps)
    }

    /// Resolve the two numeric pools for a parameter card at scalar precision `F`.
    pub(crate) fn pools<F: Real + FromPrimitive>(
        &self,
        evaluated: &EvaluatedModel,
    ) -> (Box<[C<F>]>, Box<[F]>) {
        let mut consts_c: Vec<C<F>> = self
            .pool_c
            .iter()
            .map(|req| match *req {
                ComplexReq::Coupling(id) => cplx::<F>(evaluated.coupling(id)),
                ComplexReq::Rat(num, den) => C::new(F::zero(), ratio::<F>(num, den)),
            })
            .collect();
        let mut consts_f: Vec<F> = self
            .pool_f
            .iter()
            .map(|req| match *req {
                RealReq::Mass(id) => real::<F>(evaluated.mass(id)),
                RealReq::Width(id) => real::<F>(evaluated.width(id)),
                RealReq::Coeff(bits) => real::<F>(f64::from_bits(bits)),
                RealReq::Rat(num, den) => ratio::<F>(num, den),
            })
            .collect();

        // Resolve the folded constant composites: one forward pass over `const_ast`
        // (its leaves reading the base pools just filled) reproduces exactly the
        // per-point reduction the collapsed subgraphs used to perform, so the appended
        // pool entries are bit-for-bit what the runtime computed inline.
        if !self.fold_complex.is_empty() || !self.fold_real.is_empty() {
            let slots = eval_const_subgraph(&self.const_ast, &consts_c, &consts_f);
            let cvals: Vec<C<F>> = self
                .fold_complex
                .iter()
                .map(|&id| scalar_value(&slots[id as usize]))
                .collect();
            let rvals: Vec<F> = self
                .fold_real
                .iter()
                .map(|&id| real_value(&slots[id as usize]))
                .collect();
            consts_c.extend(cvals);
            consts_f.extend(rvals);
        }

        (consts_c.into_boxed_slice(), consts_f.into_boxed_slice())
    }

    /// The external-leg table resolving `Const::Ext` indices.
    pub(crate) fn ext_legs(&self) -> &[ExtLeg] {
        &self.pool_ext
    }

    /// The power of `G` every constant-pool entry carries, in the layout
    /// [`pools`](Self::pools) produces (base entries first, folded composites after).
    ///
    /// `driven` is the set of parameter names a change of the strong coupling moves,
    /// including the driving parameter itself; a value reached through any of them
    /// other than `G` is not expressible as a power of `G` and is left untagged.
    pub(super) fn g_powers(&self, model: &UFOModel, driven: &HashSet<String>) -> GPowers {
        let g_is_driven = driven.contains("G");
        let param_power = |name: &str| -> GPower {
            if name == "G" && g_is_driven {
                Some(1)
            } else if driven.contains(name) {
                None
            } else {
                Some(0)
            }
        };

        let mut complex: Vec<GPower> = self
            .pool_c
            .iter()
            .map(|req| match *req {
                ComplexReq::Coupling(id) => {
                    g_power_expr(&model.coupling_def(id).value, driven, g_is_driven)
                }
                ComplexReq::Rat(..) => Some(0),
            })
            .collect();
        let mut real: Vec<GPower> = self
            .pool_f
            .iter()
            .map(|req| match *req {
                RealReq::Mass(id) => param_power(&model.particle(id).mass_param),
                RealReq::Width(id) => param_power(&model.particle(id).width_param),
                RealReq::Coeff(_) | RealReq::Rat(..) => Some(0),
            })
            .collect();

        if self.fold_complex.is_empty() && self.fold_real.is_empty() {
            return GPowers { complex, real };
        }

        // `const_ast` leaves index the base pools only (the composites it feeds are
        // extracted from it, never referenced inside it), so one forward pass in arena
        // order resolves every node from entries already tagged above.
        let leaf_power = |leaf: Const| -> GPower {
            let idx = leaf.index() as usize;
            match leaf.kind() {
                ConstKind::Complex => complex.get(idx).copied().flatten(),
                ConstKind::Real => real.get(idx).copied().flatten(),
                ConstKind::Ext | ConstKind::None => None,
            }
        };
        let mut node: Vec<GPower> = Vec::with_capacity(self.const_ast.len());
        for id in self.const_ast.iter() {
            let n = self.const_ast.value(id);
            let kids = self.const_ast.children_ids(id);
            let power = match n.op {
                op if op.is_pool_leaf() => leaf_power(n.leaf),
                // A product of monomials is a monomial of the summed power.
                Op::Mul => kids.iter().try_fold(0i32, |acc, &k| {
                    node[k as usize].map(|p: i32| acc.saturating_add(p))
                }),
                // A sum is a monomial only if every term carries the same power.
                Op::Add => {
                    let mut it = kids.iter().map(|&k| node[k as usize]);
                    match it.next().flatten() {
                        Some(first) => it.all(|p| p == Some(first)).then_some(first),
                        None => None,
                    }
                }
                _ => None,
            };
            node.push(power);
        }

        complex.extend(self.fold_complex.iter().map(|&id| node[id as usize]));
        real.extend(self.fold_real.iter().map(|&id| node[id as usize]));
        GPowers { complex, real }
    }
}

/// The power of the strong coupling `G` a constant-pool entry carries, when the entry
/// is a monomial `k·G^n` with `k` independent of the strong coupling.
///
/// `None` marks an entry whose dependence is not a single power — a sum of unequal
/// powers, a non-integer power, or a value reached through an operation this analysis
/// does not model. Such an entry cannot be moved by scaling and is left for the caller
/// to resolve by re-evaluating the model.
pub(super) type GPower = Option<i32>;

/// [`GPower`] per constant-pool entry, parallel to the pools
/// [`Folded::pools`] resolves.
pub(super) struct GPowers {
    pub(crate) complex: Vec<GPower>,
    pub(crate) real: Vec<GPower>,
}

/// The power of `G` a UFO value expression carries, or `None` if it is not a monomial
/// in `G`.
pub(super) fn g_power_expr(expr: &Expr, driven: &HashSet<String>, g_is_driven: bool) -> GPower {
    match expr {
        Expr::Num(_) | Expr::Pi => Some(0),
        Expr::Param(name) => {
            if name == "G" && g_is_driven {
                Some(1)
            } else if driven.contains(name.as_str()) {
                None
            } else {
                Some(0)
            }
        }
        Expr::Neg(inner) => g_power_expr(inner, driven, g_is_driven),
        Expr::BinOp(op, lhs, rhs) => {
            let l = g_power_expr(lhs, driven, g_is_driven)?;
            let r = g_power_expr(rhs, driven, g_is_driven)?;
            match op {
                BinOp::Mul => Some(l + r),
                BinOp::Div => Some(l - r),
                BinOp::Add | BinOp::Sub => (l == r).then_some(l),
                // Only a literal integer exponent keeps the value a monomial; the
                // exponent itself must not move with the coupling.
                BinOp::Pow => match (l, rhs.as_ref()) {
                    (0, _) => (r == 0).then_some(0),
                    (_, Expr::Num(k)) if k.fract() == 0.0 && r == 0 => Some(l * (*k as i32)),
                    _ => None,
                },
            }
        }
        // A function of a `G`-dependent argument is not a power of `G`; of a
        // `G`-independent one it is a constant.
        Expr::Call(_, args) => args
            .iter()
            .all(|a| g_power_expr(a, driven, g_is_driven) == Some(0))
            .then_some(0),
        // A selection or test of `G`-independent operands is a constant; once one
        // moves with the coupling it is not a monomial.
        Expr::Cond(..) | Expr::Cmp(..) | Expr::Logic(..) => expr
            .test_operands()
            .into_iter()
            .all(|e| g_power_expr(e, driven, g_is_driven) == Some(0))
            .then_some(0),
        // `complex(re, im)` takes the real part of each side, which is not a
        // multiplicative operation on a monomial.
        Expr::Complex(re, im) => {
            let r = g_power_expr(re, driven, g_is_driven)?;
            let i = g_power_expr(im, driven, g_is_driven)?;
            (r == 0 && i == 0).then_some(0)
        }
    }
}

/// The main folded arena with its constant composites collapsed, plus the constant
/// sub-graph arena and the per-pool lists of its fold-root ids that resolve the leaves.
struct FoldRewrite {
    ast: Ast<Const>,
    const_ast: Ast<Const>,
    fold_complex: Box<[NodeId]>,
    fold_real: Box<[NodeId]>,
}

/// Rewrite `ast0` so every maximal constant composite becomes one pool-read leaf
/// (`Op::CoeffRat` over a `Const::Complex`/`Const::Real` index past the base pool).
///
/// A *fold root* is a constant composite consumed by at least one non-constant node:
/// the runtime reads it, but its value is card-time-fixed. Constants used only by other
/// constants are absorbed into the enclosing fold and dropped from the main arena. The
/// collapsed subgraphs are copied into `const_ast` (reachable from the fold roots), whose
/// one bind-time forward pass resolves the appended pool entries.
fn fold_constant_subgraphs(
    ast0: &Ast<Const>,
    an0: &NodeAnalysis,
    base_c: u32,
    base_f: u32,
) -> FoldRewrite {
    let n = ast0.len();

    // Top-down from the root through non-constant edges: mark every node kept in the
    // main arena, and every constant composite reached from a non-constant parent as a
    // fold root (a leaf in the rewritten arena; not descended into).
    let mut kept = vec![false; n];
    let mut fold_root = vec![false; n];
    // Read by an op that takes its constant operand from the scalar arena only (a
    // sum, a fused vertex's effective coupling), so the fold must stay complex.
    let mut complex_reader = vec![false; n];
    let root = ast0.root();
    kept[root as usize] = true;
    let mut stack = vec![root];
    while let Some(nid) = stack.pop() {
        let reads_either = matches!(ast0.value(nid).op, Op::Mul | Op::Configs);
        for &c in ast0.children_ids(nid) {
            if !reads_either {
                complex_reader[c as usize] = true;
            }
            if kept[c as usize] {
                continue;
            }
            kept[c as usize] = true;
            if an0.is_const(c) {
                // A bare constant leaf stays a pool read; a constant composite folds.
                if !ast0.value(c).op.is_pool_leaf() {
                    fold_root[c as usize] = true;
                }
            } else {
                stack.push(c);
            }
        }
    }

    // Constant sub-graph reachable from the fold roots (all descendants are constant).
    let mut need = vec![false; n];
    let mut cstack: Vec<NodeId> = Vec::new();
    for id in ast0.iter() {
        if fold_root[id as usize] {
            need[id as usize] = true;
            cstack.push(id);
        }
    }
    while let Some(nid) = cstack.pop() {
        for &c in ast0.children_ids(nid) {
            if !need[c as usize] {
                need[c as usize] = true;
                cstack.push(c);
            }
        }
    }

    // Copy the needed constant nodes into `const_ast`, preserving arena order (children
    // before parents) so a forward pass evaluates them directly.
    let mut cbuilder = AstBuilder::new();
    let mut const_remap = vec![u32::MAX; n];
    let mut last_const = 0u32;
    for old in ast0.iter() {
        if !need[old as usize] {
            continue;
        }
        let node = ast0.value(old);
        let kids: Vec<NodeId> = ast0
            .children_ids(old)
            .iter()
            .map(|&c| const_remap[c as usize])
            .collect();
        let new = cbuilder.add(node.op, node.leaf, kids);
        const_remap[old as usize] = new;
        last_const = new;
    }
    let const_ast = cbuilder.finish(last_const);

    // A product of real pool leaves is real: it folds into the real pool, so its
    // readers scale by a real rather than by a complex number with a zero imaginary part.
    let mut real_product = vec![false; n];
    for id in ast0.iter() {
        let node = ast0.value(id);
        real_product[id as usize] = if node.op.is_pool_leaf() {
            an0.out_type(id) == NodeType::RealConst
        } else {
            node.op == Op::Mul
                && ast0
                    .children_ids(id)
                    .iter()
                    .all(|&k| real_product[k as usize])
        };
    }

    // Rebuild the main arena: fold roots become pool-read leaves (indexed past the base
    // pool, in fold-list order); every other kept node is copied with remapped children.
    let mut mbuilder = AstBuilder::new();
    let mut main_remap = vec![u32::MAX; n];
    let mut fold_complex: Vec<NodeId> = Vec::new();
    let mut fold_real: Vec<NodeId> = Vec::new();
    for old in ast0.iter() {
        if !kept[old as usize] {
            continue;
        }
        let new = if fold_root[old as usize] {
            let cid = const_remap[old as usize];
            let real = real_product[old as usize] && !complex_reader[old as usize];
            let leaf = match an0.out_type(old) {
                NodeType::ScalarConst if real => {
                    let idx = base_f + fold_real.len() as u32;
                    fold_real.push(cid);
                    Const::real(idx)
                }
                NodeType::ScalarConst => {
                    let idx = base_c + fold_complex.len() as u32;
                    fold_complex.push(cid);
                    Const::complex(idx)
                }
                NodeType::RealConst => {
                    let idx = base_f + fold_real.len() as u32;
                    fold_real.push(cid);
                    Const::real(idx)
                }
                other => panic!("fold root {old} has non-constant output type {other:?}"),
            };
            mbuilder.add(Op::CoeffRat, leaf, vec![])
        } else {
            let node = ast0.value(old);
            let kids: Vec<NodeId> = ast0
                .children_ids(old)
                .iter()
                .map(|&c| main_remap[c as usize])
                .collect();
            mbuilder.add(node.op, node.leaf, kids)
        };
        main_remap[old as usize] = new;
    }
    let ast = mbuilder.finish(main_remap[root as usize]);

    FoldRewrite {
        ast,
        const_ast,
        fold_complex: fold_complex.into_boxed_slice(),
        fold_real: fold_real.into_boxed_slice(),
    }
}

/// How many times each node is read as a child anywhere in the arena (the variadic
/// roots included, so a value read out after the pass counts as a use).
fn use_counts(ast: &Ast<Const>) -> Vec<u32> {
    let mut uses = vec![0u32; ast.len()];
    for id in ast.iter() {
        for &c in ast.children_ids(id) {
            uses[c as usize] += 1;
        }
    }
    uses
}

/// The nodes reachable from the root, rebuilt in arena order.
fn retain_reachable(ast: &Ast<Const>) -> Ast<Const> {
    let n = ast.len();
    let mut reachable = vec![false; n];
    reachable[ast.root() as usize] = true;
    for id in (0..n as NodeId).rev() {
        if reachable[id as usize] {
            for &c in ast.children_ids(id) {
                reachable[c as usize] = true;
            }
        }
    }
    let mut b = AstBuilder::new();
    let mut remap = vec![u32::MAX; n];
    for id in ast.iter() {
        if !reachable[id as usize] {
            continue;
        }
        let node = ast.value(id);
        let kids = ast
            .children_ids(id)
            .iter()
            .map(|&c| remap[c as usize])
            .collect();
        remap[id as usize] = b.add(node.op, node.leaf, kids);
    }
    b.finish(remap[ast.root() as usize])
}

/// Gather each product's card-time-constant factors into one constant sub-product.
///
/// Lowering nests a term's constants around the value they scale, as in
/// `colour·sym · (coupling · (coeff · amp))`, so no constant sub-tree forms and each
/// factor costs a multiply at every phase-space point. A non-constant product read
/// nowhere else is merged into the product that reads it, so the chain becomes
/// `(colour·sym·coupling·coeff) · amp`, whose constant half [`fold_constant_subgraphs`]
/// collapses into one pool entry. A product with another reader keeps its value (merging
/// would recompute it), and a product of two non-constant factors is left as it is. The
/// constant factors are ordered canonically and hash-consed, so every chain over the same
/// constants shares one pool entry.
fn collect_constant_factors(ast: &Ast<Const>, an: &NodeAnalysis) -> Ast<Const> {
    let n = ast.len();
    let uses = use_counts(ast);
    let mut b = AstBuilder::new();
    let mut remap = vec![u32::MAX; n];
    // One node per constant-pool leaf, so equal constants compare equal by node id.
    let mut leaf_node: HashMap<(Op, Const), NodeId> = HashMap::new();
    let mut products: HashMap<Vec<NodeId>, NodeId> = HashMap::new();
    // A rewritten product's constant factors and its one non-constant factor.
    let mut split: Vec<Option<(Vec<NodeId>, NodeId)>> = vec![None; n];

    for id in ast.iter() {
        let node = ast.value(id);
        let kids = ast.children_ids(id);
        if node.op == Op::Mul && !an.is_const(id) {
            let mut consts = Vec::new();
            let mut others = Vec::new();
            let mut merged = false;
            for &k in kids {
                if an.is_const(k) {
                    constant_factors(ast, k, &remap, &leaf_node, &mut consts);
                } else if let (1, Some((c, x))) = (uses[k as usize], &split[k as usize]) {
                    consts.extend_from_slice(c);
                    others.push(*x);
                    merged = true;
                } else {
                    others.push(remap[k as usize]);
                }
            }
            if let ([x], false) = (others.as_slice(), consts.is_empty()) {
                consts.sort_unstable();
                // A product that absorbs nothing keeps its own shape.
                remap[id as usize] = if merged {
                    let k = constant_product(&mut b, &mut products, &consts);
                    b.add(Op::Mul, Const::NONE, vec![k, *x])
                } else {
                    let new_kids = kids.iter().map(|&k| remap[k as usize]).collect();
                    b.add(node.op, node.leaf, new_kids)
                };
                split[id as usize] = Some((consts, *x));
                continue;
            }
        }
        let new_kids = kids.iter().map(|&k| remap[k as usize]).collect();
        let new = b.add(node.op, node.leaf, new_kids);
        if node.op.is_pool_leaf() {
            leaf_node.entry((node.op, node.leaf)).or_insert(new);
        }
        remap[id as usize] = new;
    }
    retain_reachable(&b.finish(remap[ast.root() as usize]))
}

/// Push the (rebuilt) factors of constant node `k`: a constant product contributes its
/// own factors, a pool leaf its canonical node, anything else itself.
fn constant_factors(
    ast: &Ast<Const>,
    k: NodeId,
    remap: &[NodeId],
    leaf_node: &HashMap<(Op, Const), NodeId>,
    out: &mut Vec<NodeId>,
) {
    let node = ast.value(k);
    if node.op == Op::Mul {
        for &c in ast.children_ids(k) {
            constant_factors(ast, c, remap, leaf_node, out);
        }
    } else if node.op.is_pool_leaf() {
        out.push(leaf_node[&(node.op, node.leaf)]);
    } else {
        out.push(remap[k as usize]);
    }
}

/// The balanced product of sorted constant `factors`, reusing any sub-product built
/// before.
fn constant_product(
    b: &mut AstBuilder<Const>,
    products: &mut HashMap<Vec<NodeId>, NodeId>,
    factors: &[NodeId],
) -> NodeId {
    if let [single] = factors {
        return *single;
    }
    if let Some(&p) = products.get(factors) {
        return p;
    }
    let (l, r) = factors.split_at(factors.len() / 2);
    let kids = vec![
        constant_product(b, products, l),
        constant_product(b, products, r),
    ];
    let p = b.add(Op::Mul, Const::NONE, kids);
    products.insert(factors.to_vec(), p);
    p
}

/// Split every configuration amplitude under an [`Op::Configs`] bundle into its
/// constant weight and its non-constant value, so the bundle reads `(weight, value)`
/// pairs after the amplitude root.
///
/// A configuration amplitude `k · x` (a product of one constant and one non-constant
/// factor, as [`collect_constant_factors`] leaves every scaled amplitude) becomes the
/// pair `(k, x)`; any other amplitude is paired with `unit`, a pool leaf holding `1`.
/// The read-out multiplies the weight back in, so the bundle no longer keeps the
/// product alive and the product's only reader is the JAMP term built on it.
fn pair_config_weights(ast: &Ast<Const>, an: &NodeAnalysis, unit: Const) -> Ast<Const> {
    let n = ast.len();
    let mut b = AstBuilder::new();
    let mut remap = vec![u32::MAX; n];
    let mut unit_node = None;
    for id in ast.iter() {
        let node = ast.value(id);
        let kids = ast.children_ids(id);
        let new_kids = if node.op == Op::Configs {
            let mut paired = vec![remap[kids[0] as usize]];
            for &amp in &kids[1..] {
                let split = match *ast.children_ids(amp) {
                    _ if ast.value(amp).op != Op::Mul => None,
                    [a, x] | [x, a] if an.is_const(a) && !an.is_const(x) => Some((a, x)),
                    _ => None,
                };
                let (w, x) = match split {
                    Some((a, x)) => (remap[a as usize], remap[x as usize]),
                    None => {
                        let w = *unit_node.get_or_insert_with(|| b.add(Op::Coeff, unit, vec![]));
                        (w, remap[amp as usize])
                    }
                };
                paired.extend([w, x]);
            }
            paired
        } else {
            kids.iter().map(|&k| remap[k as usize]).collect()
        };
        remap[id as usize] = b.add(node.op, node.leaf, new_kids);
    }
    retain_reachable(&b.finish(remap[ast.root() as usize]))
}

/// Fuse the constant-weighted terms of every scalar sum into one [`Op::AddScaled`].
///
/// A term `k · x` of a scalar `Add` whose product has no other reader, `k` a
/// constant-pool leaf and `x` a non-constant scalar, becomes the pair `(k, x)` of the
/// weighted sum, so the product is a multiply-add inside the sum rather than an
/// instruction of its own. Real-weight pairs come first. Unweighted terms stay in an
/// `Add` around the weighted sum, which is only built when it replaces at least two
/// products.
fn fuse_scaled_sums(ast: &Ast<Const>, an: &NodeAnalysis) -> Ast<Const> {
    let n = ast.len();
    let uses = use_counts(ast);
    let weighted = |k: NodeId| -> Option<(NodeId, NodeId)> {
        if ast.value(k).op != Op::Mul || uses[k as usize] != 1 {
            return None;
        }
        let &[a, b] = ast.children_ids(k) else {
            return None;
        };
        let is_weight = |c: NodeId| ast.value(c).op.is_pool_leaf() && an.is_const(c);
        let (w, x) = if is_weight(a) {
            (a, b)
        } else if is_weight(b) {
            (b, a)
        } else {
            return None;
        };
        (an.out_type(x) == NodeType::ScalarWf).then_some((w, x))
    };

    let mut b = AstBuilder::new();
    let mut remap = vec![u32::MAX; n];
    for id in ast.iter() {
        let node = ast.value(id);
        let kids = ast.children_ids(id);
        if node.op == Op::Add && an.out_type(id) == NodeType::ScalarWf {
            let (mut real, mut complex, mut plain) = (Vec::new(), Vec::new(), Vec::new());
            for &k in kids {
                match weighted(k) {
                    Some((w, x)) if an.out_type(w) == NodeType::RealConst => real.push((w, x)),
                    Some(term) => complex.push(term),
                    None => plain.push(remap[k as usize]),
                }
            }
            let n_weighted = real.len() + complex.len();
            if n_weighted >= 2 || (n_weighted == 1 && plain.is_empty()) {
                let pairs = real
                    .iter()
                    .chain(&complex)
                    .flat_map(|&(w, x)| [remap[w as usize], remap[x as usize]])
                    .collect();
                let scaled = b.add(Op::AddScaled, Const::NONE, pairs);
                remap[id as usize] = if plain.is_empty() {
                    scaled
                } else {
                    plain.push(scaled);
                    b.add(Op::Add, Const::NONE, plain)
                };
                continue;
            }
        }
        let new_kids = kids.iter().map(|&k| remap[k as usize]).collect();
        remap[id as usize] = b.add(node.op, node.leaf, new_kids);
    }
    retain_reachable(&b.finish(remap[ast.root() as usize]))
}

/// One helicity combination's `ZEROAMP` cuts on an unexpanded arena: per scalar sum
/// of the arena, the operands it keeps (see [`Folded::zero_operand_filter`]), sorted by
/// node id. Only the sums that lose an operand are listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct OperandFilter(pub(super) Box<[(NodeId, Box<[NodeId]>)]>);

/// Per node of `ast`, the operands it keeps once the scalar operands that are exactly
/// zero at every probe point are dropped, or `None` where nothing is dropped (see
/// [`Folded::zero_operand_filter`] for the criterion and the bit-exact guard).
/// `helicities` is the per-evaluation assignment unbaked `External` leaves read; an
/// arena whose leaves are all baked passes `&[]`.
pub(super) fn zero_operand_survivors(
    ast: &Ast<Const>,
    ext_legs: &[ExtLeg],
    consts_c: &[C<f64>],
    consts_f: &[f64],
    points: &[Vec<LorentzVector<f64>>],
    helicities: &[i32],
) -> Vec<Option<Vec<NodeId>>> {
    let n = ast.len();

    // Pass 1: a scalar node is a drop candidate only if it is exactly `0.0` at every
    // probe point. Non-scalar nodes and any scalar that is ever non-zero are excluded.
    let mut scalar_zero = vec![true; n];
    let mut is_scalar = vec![false; n];
    let mut slots: Vec<WaveformSlot<f64>> = Vec::with_capacity(n);
    for p in points {
        eval_probe(ast, ext_legs, consts_c, consts_f, p, helicities, &mut slots);
        for (id, slot) in slots.iter().enumerate() {
            match slot {
                WaveformSlot::Scalar(s) => {
                    is_scalar[id] = true;
                    if s.value.re != 0.0 || s.value.im != 0.0 {
                        scalar_zero[id] = false;
                    }
                }
                _ => scalar_zero[id] = false,
            }
        }
    }
    for id in 0..n {
        if !is_scalar[id] {
            scalar_zero[id] = false;
        }
    }

    // Candidate operand filters: for each scalar `Add`, drop the zero-marked
    // operands, keeping the surviving ones in order (and at least one).
    let mut new_kids: Vec<Option<Vec<NodeId>>> = vec![None; n];
    for id in 0..n as NodeId {
        let idx = id as usize;
        let kids = ast.children_ids(id);
        let survivors: Vec<NodeId> = match ast.value(id).op {
            Op::Add if is_scalar[idx] => kids
                .iter()
                .copied()
                .filter(|&k| !scalar_zero[k as usize])
                .collect(),
            // A weighted term is dropped with its weight.
            Op::AddScaled => kids
                .as_chunks::<2>()
                .0
                .iter()
                .filter(|&&[_, term]| !scalar_zero[term as usize])
                .flatten()
                .copied()
                .collect(),
            _ => continue,
        };
        if !survivors.is_empty() && survivors.len() < kids.len() {
            new_kids[idx] = Some(survivors);
        }
    }

    // Pass 2: a modified `Add` is only pruned if re-folding over its survivors is
    // byte-identical to the full sum at every probe point.
    if new_kids.iter().any(Option::is_some) {
        for p in points {
            eval_probe(ast, ext_legs, consts_c, consts_f, p, helicities, &mut slots);
            let env = EvalEnv {
                consts_c,
                consts_f,
                ext_legs,
                momenta: p,
                helicities,
                replaced_polarization: None,
            };
            for id in 0..n {
                let revert = match &new_kids[id] {
                    Some(surv) => {
                        let WaveformSlot::Scalar(full) = &slots[id] else {
                            unreachable!("modified Add is scalar");
                        };
                        let node = ast.value(id as NodeId);
                        let acc = match node.op {
                            Op::AddScaled => {
                                apply(node, surv.len(), |i| &slots[surv[i] as usize], &env)
                            }
                            _ => surv
                                .iter()
                                .fold(WaveformSlot::Empty, |acc, &k| acc + slots[k as usize]),
                        };
                        let got = match acc {
                            WaveformSlot::Scalar(s) => s.value,
                            WaveformSlot::Empty => C::new(0.0, 0.0),
                            _ => unreachable!("scalar Add survivors sum to a scalar"),
                        };
                        got.re.to_bits() != full.value.re.to_bits()
                            || got.im.to_bits() != full.value.im.to_bits()
                    }
                    None => false,
                };
                if revert {
                    new_kids[id] = None;
                }
            }
        }
    }
    new_kids
}

/// Evaluate every node of an arena at one probe point (and, for leaves without a baked
/// helicity, the assignment `helicities`) through the generic [`apply`] reduction,
/// writing each node's slot into `out` (indexed by node id, no recycling). The variadic roots ([`Op::Hels`]/[`Op::Flows`]) hold no value of their
/// own, so they read as [`WaveformSlot::Empty`]. Because `apply` shares the runtime
/// kernels, each node's value is bit-identical to the compiled [`Program`] at that point.
fn eval_probe(
    ast: &Ast<Const>,
    ext_legs: &[ExtLeg],
    consts_c: &[C<f64>],
    consts_f: &[f64],
    momenta: &[LorentzVector<f64>],
    helicities: &[i32],
    out: &mut Vec<WaveformSlot<f64>>,
) {
    let env = EvalEnv {
        consts_c,
        consts_f,
        ext_legs,
        momenta,
        helicities,
        replaced_polarization: None,
    };
    out.clear();
    out.reserve(ast.len());
    for id in ast.iter() {
        let node = ast.value(id);
        let value = match node.op {
            Op::Hels | Op::Flows | Op::Configs => WaveformSlot::Empty,
            _ => {
                let ids = ast.children_ids(id);
                apply(node, ids.len(), |i| &out[ids[i] as usize], &env)
            }
        };
        out.push(value);
    }
}

/// Evaluate the constant sub-graph in one forward pass through the runtime [`apply`]
/// reduction (with no kinematics — constant ops read only the pools), so the resolved
/// values match the inline per-point evaluation bit-for-bit.
fn eval_const_subgraph<F: Real + FromPrimitive>(
    const_ast: &Ast<Const>,
    consts_c: &[C<F>],
    consts_f: &[F],
) -> Vec<WaveformSlot<F>> {
    let env = EvalEnv {
        consts_c,
        consts_f,
        ext_legs: &[],
        momenta: &[],
        helicities: &[],
        replaced_polarization: None,
    };
    let mut res: Vec<WaveformSlot<F>> = Vec::with_capacity(const_ast.len());
    for id in const_ast.iter() {
        let ids = const_ast.children_ids(id);
        let value = apply(
            const_ast.value(id),
            ids.len(),
            |i| &res[ids[i] as usize],
            &env,
        );
        res.push(value);
    }
    res
}

/// The complex value of a folded scalar-constant subgraph.
fn scalar_value<F: Real>(slot: &WaveformSlot<F>) -> C<F> {
    match slot {
        WaveformSlot::Scalar(s) => s.value,
        WaveformSlot::Empty => C::new(F::zero(), F::zero()),
        other => panic!("folded scalar constant did not reduce to a scalar: {other:?}"),
    }
}

/// The real value of a folded real-constant subgraph. A product of reals evaluates
/// through the complex product, whose imaginary part is then exactly zero.
fn real_value<F: Real>(slot: &WaveformSlot<F>) -> F {
    match slot {
        WaveformSlot::Real(r) => *r,
        WaveformSlot::Scalar(s) if s.value.im == F::zero() => s.value.re,
        other => panic!("folded real constant did not reduce to a real: {other:?}"),
    }
}

fn real<F: Real + FromPrimitive>(x: f64) -> F {
    F::from_f64(x).expect("value convertible to real scalar")
}

/// `num/den` computed in `F`, each converted from `i64` before the division (rather
/// than pre-dividing in `f64`) so the folded value isn't limited to `f64` precision
/// when `F` is a higher-precision scalar.
fn ratio<F: Real + FromPrimitive>(num: i64, den: i64) -> F {
    F::from_i64(num).expect("i64 numerator convertible to scalar")
        / F::from_i64(den).expect("i64 denominator convertible to scalar")
}

fn cplx<F: Real + FromPrimitive>(x: Complex64) -> C<F> {
    C::new(real(x.re), real(x.im))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helas::eval::op::ConstKind;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    /// Bare `Op::CoeffRat` leaves under a non-constant root stay pool reads (not folded):
    /// a real rational (`imag == false`) routes to `consts_f`, an imaginary one
    /// (`imag == true`) to `consts_c`, and a repeated real rational dedups to one entry.
    #[test]
    fn coeff_rat_leaves_route_to_real_and_complex_pools() {
        let mut b = AstBuilder::new();
        let real_leaf = b.add(
            Op::CoeffRat,
            Sym::Rational {
                num: 1,
                den: 3,
                imag: false,
            },
            vec![],
        );
        let imag_leaf = b.add(
            Op::CoeffRat,
            Sym::Rational {
                num: 2,
                den: 5,
                imag: true,
            },
            vec![],
        );
        // A repeat of `real_leaf`'s rational, to confirm the real pool dedups `CoeffRat`
        // requests the same way it dedups `Coeff`.
        let real_leaf_dup = b.add(
            Op::CoeffRat,
            Sym::Rational {
                num: 1,
                den: 3,
                imag: false,
            },
            vec![],
        );
        // A `Flows` root is non-constant, so its constant children are kept as-is rather
        // than folded — each stays a `CoeffRat` pool-read leaf.
        let root = b.add(
            Op::Flows,
            Sym::None,
            vec![real_leaf, imag_leaf, real_leaf_dup],
        );
        let ast = b.finish(root);

        let folded = Folded::build(&ast);

        assert_eq!(folded.ast.value(folded.ast.root()).op, Op::Flows);
        let flows_kids = folded.ast.children_ids(folded.ast.root());
        assert_eq!(flows_kids.len(), 3);
        let real_node = folded.ast.value(flows_kids[0]);
        let imag_node = folded.ast.value(flows_kids[1]);
        let dup_node = folded.ast.value(flows_kids[2]);
        assert_eq!(real_node.op, Op::CoeffRat);
        assert_eq!(
            real_node.leaf.kind(),
            ConstKind::Real,
            "real CoeffRat leaf must fold to a real-pool index, got {:?}",
            real_node.leaf
        );
        let real_idx = real_node.leaf.index();
        assert_eq!(
            imag_node.leaf.kind(),
            ConstKind::Complex,
            "imaginary CoeffRat leaf must fold to a complex-pool index, got {:?}",
            imag_node.leaf
        );
        let imag_idx = imag_node.leaf.index();
        assert_eq!(
            dup_node.leaf.kind(),
            ConstKind::Real,
            "duplicated real CoeffRat leaf must fold to a real-pool index"
        );
        let dup_idx = dup_node.leaf.index();
        assert_eq!(
            dup_idx, real_idx,
            "repeated rational must dedup to one pool entry"
        );

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model);
        let (consts_c, consts_f): (Box<[C<f64>]>, Box<[f64]>) = folded.pools(&evaluated);

        assert_eq!(consts_f[real_idx as usize], 1.0 / 3.0);
        assert_eq!(consts_c[imag_idx as usize], C::new(0.0, 2.0 / 5.0));
        // Only one real pool entry: the duplicate rational didn't grow the pool.
        assert_eq!(consts_f.len(), 1);
        assert_eq!(consts_c.len(), 1);
    }

    /// A constant composite (`Mul(Coupling, Coeff)`) consumed by a non-constant node
    /// collapses into a single `CoeffRat` pool-read leaf, and its card-time value is
    /// appended to `consts_c` (past the base coupling entry) as `coupling · coeff`.
    #[test]
    fn constant_composite_folds_into_a_pool_entry() {
        let mut b = AstBuilder::new();
        // A vector external → non-constant current, so its parent `Mul` is not folded.
        let mass = b.add(Op::Mass, Sym::Particle(ParticleId::from(23usize)), vec![]);
        let ext = b.add(
            Op::External,
            Sym::Ext {
                leg_idx: 0,
                spin: 3,
                charge: Charge::Particle,
                incoming: false,
            },
            vec![mass],
        );
        let coup = b.add(
            Op::Coupling,
            Sym::Coupling(CouplingId::from(5usize)),
            vec![],
        );
        let coeff = b.add(Op::Coeff, Sym::Coeff(2.0), vec![]);
        // Constant composite: folds to one bind-time complex value.
        let g = b.add(Op::Mul, Sym::None, vec![coup, coeff]);
        // Non-constant product (scales the external current by the constant).
        let root = b.add(Op::Mul, Sym::None, vec![ext, g]);
        let ast = b.finish(root);

        let folded = Folded::build(&ast);

        // The root stays a binary `Mul`; its constant operand is now a childless
        // `CoeffRat` leaf indexing the complex pool past the base coupling (index 1).
        let root_kids = folded.ast.children_ids(folded.ast.root());
        assert_eq!(root_kids.len(), 2);
        let g_node = folded.ast.value(root_kids[1]);
        assert_eq!(
            g_node.op,
            Op::CoeffRat,
            "folded composite must be a pool-read leaf"
        );
        assert!(
            folded.ast.children_ids(root_kids[1]).is_empty(),
            "folded composite must be a leaf (no children)"
        );
        assert_eq!(
            g_node.leaf.kind(),
            ConstKind::Complex,
            "scalar-constant composite must fold to a complex-pool index, got {:?}",
            g_node.leaf
        );
        let g_idx = g_node.leaf.index();

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model);
        let (consts_c, _consts_f): (Box<[C<f64>]>, Box<[f64]>) = folded.pools(&evaluated);

        // consts_c[0] is the base coupling; consts_c[g_idx] is the folded product.
        let expected = consts_c[0] * 2.0;
        assert_eq!(consts_c[g_idx as usize], expected);
        assert_eq!(consts_c.len(), 2, "base coupling + one folded composite");
    }

    /// A term's constant scalings, nested around its value by lowering, collect into
    /// one pool entry, and a scalar sum of constant-weighted terms fuses into one
    /// `AddScaled` with the real-weight pair first. A product with a second reader
    /// (the contraction here) keeps its value; no `Mul` survives.
    #[test]
    fn constant_scalings_fold_into_one_weight_of_a_fused_sum() {
        let mut b = AstBuilder::new();
        let vector = |b: &mut AstBuilder<Sym>, leg_idx: usize| {
            let mass = b.add(Op::Mass, Sym::Particle(ParticleId::from(23usize)), vec![]);
            b.add(
                Op::External,
                Sym::Ext {
                    leg_idx,
                    spin: 3,
                    charge: Charge::Particle,
                    incoming: false,
                },
                vec![mass],
            )
        };
        let (v0, v1) = (vector(&mut b, 0), vector(&mut b, 1));
        let amp = b.add(Op::Metric, Sym::None, vec![v0, v1]);
        let coup = b.add(
            Op::Coupling,
            Sym::Coupling(CouplingId::from(5usize)),
            vec![],
        );
        let coeff = b.add(Op::Coeff, Sym::Coeff(2.0), vec![]);
        let sign = b.add(Op::Coeff, Sym::Coeff(-1.0), vec![]);
        // `sign · (coup · (coeff · amp))`, and a second term `sign · amp`.
        let scaled = b.add(Op::Mul, Sym::None, vec![coeff, amp]);
        let coupled = b.add(Op::Mul, Sym::None, vec![coup, scaled]);
        let term_a = b.add(Op::Mul, Sym::None, vec![sign, coupled]);
        let term_b = b.add(Op::Mul, Sym::None, vec![sign, amp]);
        let root = b.add(Op::Add, Sym::None, vec![term_a, term_b]);
        let folded = Folded::build(&b.finish(root));
        let ast = &folded.ast;

        assert_eq!(ast.value(ast.root()).op, Op::AddScaled);
        let kids = ast.children_ids(ast.root());
        assert_eq!(kids.len(), 4, "two (weight, term) pairs");
        assert_eq!(kids[1], kids[3], "both terms weight the one contraction");
        assert_eq!(ast.value(kids[1]).op, Op::Metric);
        let (w_real, w_cplx) = (ast.value(kids[0]), ast.value(kids[2]));
        assert_eq!(w_real.leaf.kind(), ConstKind::Real);
        assert_eq!(w_cplx.op, Op::CoeffRat);
        assert_eq!(w_cplx.leaf.kind(), ConstKind::Complex);
        assert!(
            ast.iter().all(|id| ast.value(id).op != Op::Mul),
            "every scaling is a weight of the sum"
        );

        let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let (consts_c, consts_f): (Box<[C<f64>]>, Box<[f64]>) = folded.pools(&evaluated);
        assert_eq!(consts_f[w_real.leaf.index() as usize], -1.0);
        assert_eq!(consts_c[w_cplx.leaf.index() as usize], consts_c[0] * -2.0);
    }

    /// A configuration amplitude's constants move into its `Configs` weight: the
    /// bundle reads the bare contraction, the JAMP term that scaled the amplitude
    /// absorbs every constant into one weight, and the weight the read-out applies
    /// is the amplitude's own constant.
    #[test]
    fn configuration_amplitudes_are_read_bare_with_their_weight() {
        let mut b = AstBuilder::new();
        let vector = |b: &mut AstBuilder<Sym>, leg_idx: usize| {
            let mass = b.add(Op::Mass, Sym::Particle(ParticleId::from(23usize)), vec![]);
            b.add(
                Op::External,
                Sym::Ext {
                    leg_idx,
                    spin: 3,
                    charge: Charge::Particle,
                    incoming: false,
                },
                vec![mass],
            )
        };
        let (v0, v1) = (vector(&mut b, 0), vector(&mut b, 1));
        let metric = b.add(Op::Metric, Sym::None, vec![v0, v1]);
        let coup = b.add(
            Op::Coupling,
            Sym::Coupling(CouplingId::from(5usize)),
            vec![],
        );
        let coeff = b.add(Op::Coeff, Sym::Coeff(2.0), vec![]);
        let sign = b.add(Op::Coeff, Sym::Coeff(-1.0), vec![]);
        // `amp = coup · (coeff · metric)`, read by the bundle and by `sign · amp`.
        let scaled = b.add(Op::Mul, Sym::None, vec![coeff, metric]);
        let amp = b.add(Op::Mul, Sym::None, vec![coup, scaled]);
        let term = b.add(Op::Mul, Sym::None, vec![sign, amp]);
        let other = b.add(Op::Mul, Sym::None, vec![sign, metric]);
        let jamp = b.add(Op::Add, Sym::None, vec![term, other]);
        let root = b.add(Op::Configs, Sym::None, vec![jamp, amp]);
        let folded = Folded::build(&b.finish(root));
        let ast = &folded.ast;

        let kids = ast.children_ids(ast.root());
        assert_eq!(
            kids.len(),
            3,
            "amplitude root, then one (weight, value) pair"
        );
        assert_eq!(
            ast.value(kids[2]).op,
            Op::Metric,
            "the bundle reads the bare value"
        );
        let weight = ast.value(kids[1]);
        assert_eq!(weight.leaf.kind(), ConstKind::Complex);
        assert_eq!(ast.value(kids[0]).op, Op::AddScaled);
        assert!(
            ast.iter().all(|id| ast.value(id).op != Op::Mul),
            "no product survives: the bundle and the sum carry every constant"
        );

        let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let (consts_c, _): (Box<[C<f64>]>, Box<[f64]>) = folded.pools(&evaluated);
        assert_eq!(consts_c[weight.leaf.index() as usize], consts_c[0] * 2.0);
        let sum = ast.children_ids(kids[0]);
        let jamp_weight = ast.value(sum[2]);
        assert_eq!(
            consts_c[jamp_weight.leaf.index() as usize],
            consts_c[0] * -2.0
        );
    }

    /// A product of real constants folds into the real pool when only a product reads
    /// it, and stays complex for a fused vertex coupling, which reads the scalar arena.
    #[test]
    fn real_constant_products_fold_into_the_real_pool() {
        let mut b = AstBuilder::new();
        let mass = b.add(Op::Mass, Sym::Particle(ParticleId::from(23usize)), vec![]);
        let ext = b.add(
            Op::External,
            Sym::Ext {
                leg_idx: 0,
                spin: 3,
                charge: Charge::Particle,
                incoming: false,
            },
            vec![mass],
        );
        let two = b.add(Op::Coeff, Sym::Coeff(2.0), vec![]);
        let third = b.add(Op::Coeff, Sym::Coeff(1.0 / 3.0), vec![]);
        let k = b.add(Op::Mul, Sym::None, vec![two, third]);
        let root = b.add(Op::Mul, Sym::None, vec![k, ext]);
        let folded = Folded::build(&b.finish(root));
        let ast = &folded.ast;

        let w = ast.value(ast.children_ids(ast.root())[0]);
        assert_eq!(w.op, Op::CoeffRat);
        assert_eq!(w.leaf.kind(), ConstKind::Real, "a real product folds real");
        let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let (_, consts_f): (Box<[C<f64>]>, Box<[f64]>) = folded.pools(&evaluated);
        assert_eq!(consts_f[w.leaf.index() as usize], 2.0 * (1.0 / 3.0));
    }
}
