//! A weighted sum of walks, over helicity configurations, chains and diagrams, done in
//! one passage round the loop.
//!
//! The numerators [`LoopWalk::evaluate`] returns are traces `tr(S_{N−1} ⋯ S_1 S_0)` of
//! steps `S_k`, each a loop vertex and the propagator numerator behind it. A step
//! depends on the wavefunctions and colour structures of its own vertex and trees only,
//! so few of them are distinct: a gluon attached to a box has two steps, not one per
//! configuration. What is wanted is a sum
//!
//! ```text
//! Σ_t w_t tr(S_{N−1}(t) ⋯ S_1(t) S_0(t))
//! ```
//!
//! with a weight per term `t`, a choice of configuration, chain and diagram. The sum over
//! everything that enters at `S_0` alone can be done as soon as `S_0` has been
//! multiplied in: terms that agree in `S_1 … S_{N−1}` need only their sum
//! `Σ w_t S_0(t)`. The same holds after every step, so the number of partial products
//! falls while their degree in the loop momentum rises, and one trace is left.
//!
//! Which steps are the same is decided once, on the compiled vertices and not on
//! numbers: the same rooted structures and couplings, legs, helicities and trees. Two
//! flavours in a closed quark loop have the same steps without a rule that says so. The
//! diagrams of one sum have the same kinds of line round the loop, and the same external
//! legs at each of its vertices.
//!
//! The trace may begin at any vertex, for the loop momentum is measured from `D_0`
//! whichever comes first; it begins where the fewest products are needed.

use std::sync::Arc;

use num_complex::Complex64;

use super::affine::{Affine, Step, ZERO_BLOCK};
use super::table::StepTable;
use super::walk::{propagator_operator, scale_of, Line, Passage};
use super::{Input, LoopWalk};
use crate::helas::eval::vertex_layer::WaveformSlot;
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::tensor::contraction::{below, Numerator};
use crate::ufo::EvaluatedModel;

/// A choice of diagram, helicity configuration and chain. The first two are positions in
/// the lists the sum was compiled from.
#[derive(Clone, Copy, Debug)]
struct Choice {
    walk: usize,
    row: usize,
    chain: usize,
}

/// A choice, and the first product it takes part in.
#[derive(Clone, Copy, Debug)]
struct Entry {
    choice: Choice,
    /// What the numerator has beyond its steps.
    constant: f64,
    first: usize,
}

/// A partial product still to be multiplied by a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Node {
    /// Position in the steps of its vertex.
    step: usize,
    /// Which node of the next vertex the product is added to; unused at the last one.
    next: usize,
}

/// The steps that occur at one loop vertex, and the partial products that meet them.
#[derive(Clone, Debug)]
struct Stage {
    /// The loop vertex.
    vertex: usize,
    /// One choice each step occurs in, and the step's table if it has one.
    steps: Vec<(Choice, Option<StepTable>)>,
    nodes: Vec<Node>,
    /// The highest power of the loop momentum in a step.
    power: usize,
}

/// Walks to be added up. See [the module](self).
#[derive(Clone, Debug)]
pub(in crate::oneloop) struct WalkSum {
    walks: Vec<Arc<LoopWalk>>,
    /// In the order of the products.
    stages: Vec<Stage>,
    /// By configuration.
    entries: Vec<Vec<Entry>>,
    rank: usize,
}

/// The steps of a [`WalkSum`] at one phase-space point.
pub(in crate::oneloop) struct BoundWalkSum<'a> {
    sum: &'a WalkSum,
    /// Per stage and step; `None` for one that vanishes or that no configuration asked
    /// for needs.
    steps: Vec<Vec<Option<Step>>>,
}

impl WalkSum {
    /// Prepare the sum of `walks` over the configurations `helicities`. The couplings of the
    /// loop vertices are those of `model` for good.
    ///
    /// # Panics
    ///
    /// If the walks differ in the lines round the loop or in the legs at its vertices.
    pub(in crate::oneloop) fn compile(
        walks: Vec<Arc<LoopWalk>>,
        helicities: &[Vec<i32>],
        model: &EvaluatedModel,
    ) -> WalkSum {
        let legs = |walk: &LoopWalk| -> Vec<Vec<usize>> {
            let mut legs = walk.entering.clone();
            legs.iter_mut().for_each(|l| l.sort_unstable());
            legs
        };
        assert!(
            walks
                .iter()
                .all(|w| w.lines() == walks[0].lines() && legs(w) == legs(&walks[0])),
            "walks round different loops"
        );
        let n = walks[0].lines.len();
        let mut sum = (0..n)
            .map(|begin| WalkSum::beginning_at(begin, &walks, helicities))
            .min_by_key(WalkSum::cost)
            .expect("a loop has a vertex");
        for stage in &mut sum.stages {
            for (Choice { walk, row, chain }, table) in &mut stage.steps {
                let walk = &walks[*walk];
                *table =
                    walk.step_table(model, &helicities[*row], &walk.chains[*chain], stage.vertex);
            }
        }
        sum
    }

    fn beginning_at(begin: usize, walks: &[Arc<LoopWalk>], helicities: &[Vec<i32>]) -> WalkSum {
        let n = walks[0].lines.len();
        let mut stages: Vec<Stage> = (0..n)
            .map(|k| {
                let vertex = (begin + k) % n;
                Stage {
                    vertex,
                    steps: Vec::new(),
                    nodes: Vec::new(),
                    power: walks.iter().map(|w| w.powers[vertex]).max().unwrap_or(0),
                }
            })
            .collect();
        let mut entries = vec![Vec::new(); helicities.len()];
        for (row, entries) in entries.iter_mut().enumerate() {
            for (walk, compiled) in walks.iter().enumerate() {
                for (chain, structures) in compiled.chains.iter().enumerate() {
                    let choice = Choice { walk, row, chain };
                    // From the last vertex to the first: a node is what is still to come.
                    let mut next = 0;
                    for stage in stages.iter_mut().rev() {
                        let same = |(a, _): &(Choice, Option<StepTable>)| {
                            let (one, two) = (&walks[a.walk], compiled);
                            let one = (&**one, &one.chains[a.chain][..], &helicities[a.row][..]);
                            let two = (&**two, &structures[..], &helicities[row][..]);
                            same_vertex(stage.vertex, one, stage.vertex, two)
                        };
                        let found = stage.steps.iter().position(same);
                        let step = found.unwrap_or_else(|| {
                            stage.steps.push((choice, None));
                            stage.steps.len() - 1
                        });
                        let node = Node { step, next };
                        let found = stage.nodes.iter().position(|n| *n == node);
                        next = found.unwrap_or_else(|| {
                            stage.nodes.push(node);
                            stage.nodes.len() - 1
                        });
                    }
                    entries.push(Entry {
                        choice,
                        constant: compiled.constant(structures),
                        first: next,
                    });
                }
            }
        }
        WalkSum {
            walks: walks.to_vec(),
            rank: stages.iter().map(|s| s.power).sum(),
            stages,
            entries,
        }
    }

    /// The degree of the sum in the loop momentum.
    pub(in crate::oneloop) fn rank(&self) -> usize {
        self.rank
    }

    /// The same sum with every step evaluated by the kernels at each point.
    #[cfg(test)]
    pub(super) fn without_tables(mut self) -> WalkSum {
        for stage in &mut self.stages {
            for (_, table) in &mut stage.steps {
                assert!(table.take().is_some(), "a step of QCD has a table");
            }
        }
        self
    }

    /// How many different steps there are at each vertex.
    #[cfg(test)]
    pub(super) fn steps(&self) -> Vec<usize> {
        self.stages.iter().map(|s| s.steps.len()).collect()
    }

    /// The products of 4×4 matrices in one evaluation, a trace being a quarter of one.
    fn cost(&self) -> usize {
        let last = self.stages.len() - 1;
        let mut degree = 0;
        let mut cost = 0;
        for (k, stage) in self.stages.iter().enumerate() {
            if k > 0 {
                let each = below(degree + 1) * below(stage.power + 1);
                cost += stage.nodes.len() * each * if k < last { 4 } else { 1 };
            }
            degree += stage.power;
        }
        cost
    }

    /// The steps at external `momenta` that the configurations `rows` need. `external` gives
    /// the wavefunctions on the legs of a walk in a configuration; one leg's must depend on
    /// its own helicity only.
    pub(in crate::oneloop) fn bind(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        rows: &[usize],
        external: &dyn Fn(&LoopWalk, usize) -> Vec<WaveformSlot<f64>>,
    ) -> BoundWalkSum<'_> {
        let mut needed: Vec<Vec<bool>> = (self.stages.iter())
            .map(|s| vec![false; s.nodes.len()])
            .collect();
        for entry in rows.iter().flat_map(|&row| &self.entries[row]) {
            let mut node = entry.first;
            for (stage, needed) in self.stages.iter().zip(&mut needed) {
                needed[node] = true;
                node = stage.nodes[node].next;
            }
        }
        let offsets = self.walks[0].offsets(momenta);
        let steps = self.stages.iter().zip(&needed).map(|(stage, needed)| {
            let mut steps = vec![None; stage.steps.len()];
            let mut tried = vec![false; stage.steps.len()];
            for (node, _) in stage.nodes.iter().zip(needed).filter(|(_, &needed)| needed) {
                if !std::mem::replace(&mut tried[node.step], true) {
                    let (Choice { walk, row, chain }, table) = &stage.steps[node.step];
                    let (walk, row, chain) = (*walk, *row, *chain);
                    let walk = &self.walks[walk];
                    let external = external(walk, row);
                    let chain = &walk.chains[chain];
                    let attached = walk.attached_at(model, &external, chain, stage.vertex);
                    steps[node.step] = match table {
                        Some(table) => {
                            let next = (stage.vertex + 1) % offsets.len();
                            table.at(&attached, offsets[stage.vertex], offsets[next])
                        }
                        None => walk.step(model, &attached, chain, &offsets, stage.vertex),
                    };
                }
            }
            steps
        });
        BoundWalkSum {
            steps: steps.collect(),
            sum: self,
        }
    }
}

impl BoundWalkSum<'_> {
    /// `Σ weight(row, walk, chain) N`, over the configurations `rows` and every chain of
    /// every walk, both numbered as [`WalkSum::compile`] and [`LoopWalk::chains`] do.
    ///
    /// # Panics
    ///
    /// If a configuration was not among those of [`WalkSum::bind`].
    pub(in crate::oneloop) fn sum(
        &self,
        rows: &[usize],
        weight: impl Fn(usize, usize, usize) -> Complex64,
    ) -> Numerator {
        let stages = &self.sum.stages;
        let mut weights = vec![Complex64::ZERO; stages[0].nodes.len()];
        for entry in rows.iter().flat_map(|&row| &self.sum.entries[row]) {
            let Choice { walk, row, chain } = entry.choice;
            weights[entry.first] += weight(row, walk, chain) * entry.constant;
        }

        let mut total = Numerator::zero(self.sum.rank);
        // The partial products that meet the current stage, `size` coefficients each.
        let mut size = below(stages[0].power + 1);
        let mut products = vec![ZERO_BLOCK; stages[1].nodes.len() * size];
        let mut present = vec![false; stages[1].nodes.len()];
        for (node, &weight) in stages[0].nodes.iter().zip(&weights) {
            let Some(step) = &self.steps[0][node.step] else {
                continue;
            };
            if weight != Complex64::ZERO {
                step.begin(weight, &mut products[node.next * size..][..size]);
                present[node.next] = true;
            }
        }
        let last = stages.len() - 1;
        let mut degree = stages[0].power;
        for k in 1..last {
            degree += stages[k].power;
            let larger = below(degree + 1);
            let nodes = stages[k + 1].nodes.len();
            let mut next = vec![ZERO_BLOCK; nodes * larger];
            let mut next_present = vec![false; nodes];
            for (i, node) in stages[k].nodes.iter().enumerate() {
                if let (true, Some(step)) = (present[i], &self.steps[k][node.step]) {
                    let to = &mut next[node.next * larger..][..larger];
                    step.multiply(&products[i * size..][..size], to);
                    next_present[node.next] = true;
                }
            }
            (products, present, size) = (next, next_present, larger);
        }
        for (i, node) in stages[last].nodes.iter().enumerate() {
            if let (true, Some(step)) = (present[i], &self.steps[last][node.step]) {
                step.close(&products[i * size..][..size], total.coefficients_mut());
            }
        }
        total
    }
}

/// A walk at one chain and helicity configuration.
type Chosen<'a> = (&'a LoopWalk, &'a [u8], &'a [i32]);

/// Whether vertex `v` of `a` and vertex `w` of `b`, with everything that enters them other
/// than by the loop line, are the same function of the legs' momenta.
fn same_vertex(v: usize, a: Chosen, w: usize, b: Chosen) -> bool {
    let (one, two) = (&a.0.vertices[v], &b.0.vertices[w]);
    let same_input = |i: &Input, j: &Input| match (*i, *j) {
        (Input::LoopLine, Input::LoopLine) => true,
        (Input::Leg(i), Input::Leg(j)) => {
            let key = |(walk, _, helicities): Chosen, leg: usize| {
                let info = &walk.legs[leg];
                let nature = (info.id, info.spin, info.charge, info.incoming);
                (info.leg_idx, nature, helicities[leg])
            };
            key(a, i) == key(b, j)
        }
        (Input::Tree(i), Input::Tree(j)) => {
            let line = |walk: &LoopWalk, v: usize| walk.tree_lines[v - walk.lines.len()];
            line(a.0, i) == line(b.0, j) && same_vertex(i, a, j, b)
        }
        _ => false,
    };
    one.inputs.len() == two.inputs.len()
        && one
            .inputs
            .iter()
            .zip(&two.inputs)
            .all(|(i, j)| same_input(i, j))
        && one.at_colour(a.1[v]).is_same(two.at_colour(b.1[w]))
}

impl LoopWalk {
    /// The table of the step at loop vertex `k`.
    fn step_table(
        &self,
        model: &EvaluatedModel,
        helicities: &[i32],
        chain: &[u8],
        k: usize,
    ) -> Option<StepTable> {
        // Only the kinds of the attached currents matter, which no momentum decides.
        let momenta: Vec<_> = (1..=self.legs.len())
            .map(|i| LorentzVector::new(10.0 * i as f64, 1.0, i as f64, 2.0))
            .collect();
        let external = self.external_wavefunctions(model, &momenta, helicities);
        let attached = self.attached_at(model, &external, chain, k);
        let plan = &self.vertices[k];
        StepTable::new(
            model,
            plan.at_colour(chain[k]),
            plan.loop_position(),
            self.lines[k],
            self.lines[(k + 1) % self.lines.len()],
            &attached,
        )
    }

    /// Loop vertex `k` with `attached` and the propagator numerator behind it as one
    /// operator, or `None` if it vanishes.
    fn step(
        &self,
        model: &EvaluatedModel,
        attached: &[WaveformSlot<f64>],
        chain: &[u8],
        offsets: &[LorentzVector<f64>],
        k: usize,
    ) -> Option<Step> {
        let next = (k + 1) % self.lines.len();
        let unit =
            scale_of((attached.iter().map(super::walk::entering)).chain(offsets.iter().copied()));
        let plan = &self.vertices[k];
        let passage = Passage {
            vertex: plan.at_colour(chain[k]),
            position: plan.loop_position(),
            line_in: self.lines[k],
        };
        let vertex: Affine = passage.vertex_operator(model, attached, offsets[k], unit);
        let line: Line = self.lines[next];
        let propagator = propagator_operator(line, offsets[next], unit);
        Step::composed(&vertex, &propagator)
    }
}
