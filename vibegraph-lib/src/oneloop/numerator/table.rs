//! A step of the walk as a table of numbers.
//!
//! A vertex with the propagator numerator behind it is linear in the value of the loop
//! line and in each attached current, and of first degree at most in the momenta: those of
//! the two loop lines at the vertex and those of the attached currents. Its coefficients
//! are numbers of the model. They are read off once by evaluating the step on basis
//! wavefunctions, and nearly all vanish; a phase-space point then costs a short sum and no
//! kernel.

use num_complex::Complex64;

use super::affine::{product, Block, Matrix, Step, ZERO, ZERO_BLOCK};
use super::vertex::RootedVertex;
use super::walk::{components, propagator_operator, Line};
use crate::helas::eval::vertex_layer::{Adjoint, WaveformSlot};
use crate::helas::repr::lorentz::LorentzVector;
use crate::ufo::EvaluatedModel;

/// The most currents a table takes: a vertex on the loop has at most four legs.
const MAX_ATTACHED: usize = 2;

/// The kinds of current a loop vertex can have attached.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// With the index of this line.
    Indexed(Line),
    Scalar,
}

impl Kind {
    fn of(current: &WaveformSlot<f64>) -> Option<Kind> {
        match current {
            WaveformSlot::Vector(_) => Some(Kind::Indexed(Line::Gluon)),
            WaveformSlot::FermionIn(_) => Some(Kind::spinor(Adjoint::Ket)),
            WaveformSlot::FermionOut(_) => Some(Kind::spinor(Adjoint::Bra)),
            WaveformSlot::Scalar(_) => Some(Kind::Scalar),
            _ => None,
        }
    }

    /// A spinor current; a mass would be that of a propagator, and it has none left.
    fn spinor(adjoint: Adjoint) -> Kind {
        Kind::Indexed(Line::Quark { adjoint, mass: 0.0 })
    }

    fn dimension(self) -> usize {
        match self {
            Kind::Indexed(line) => line.dimension(),
            Kind::Scalar => 1,
        }
    }

    /// The basis current with component `i`, storing `momentum`.
    fn basis(self, i: usize, momentum: LorentzVector<f64>) -> WaveformSlot<f64> {
        let line = match self {
            Kind::Indexed(line) => line,
            Kind::Scalar => Line::Ghost,
        };
        line.wavefunction(unit(i), line.stored(momentum))
    }
}

fn unit(i: usize) -> [Complex64; 4] {
    let mut value = [Complex64::ZERO; 4];
    value[i] = Complex64::ONE;
    value
}

/// Whose momentum a term contains.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    /// The loop line entering the vertex.
    Entering,
    /// The loop line leaving it.
    Leaving,
    /// An attached current: the momentum it stores.
    Attached(usize),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    from: u8,
    to: u8,
    /// `a + 4 b` for components `a` and `b` of the attached currents.
    attached: u8,
    /// The momentum the term contains, and its component.
    momentum: Option<(Source, u8)>,
    value: Complex64,
}

/// The coefficients of a step that do not vanish. See [the module](self).
#[derive(Clone, Debug)]
pub(super) struct StepTable {
    entries: Vec<Entry>,
}

impl StepTable {
    /// The step of `vertex`, entered by `line_in` at `position` among its inputs, and of the
    /// propagator of `line_out`. `attached` are currents of the kinds that will be attached,
    /// whatever their values.
    ///
    /// `None` if the step is not of the form a table has: a product of two momenta, or other
    /// currents.
    pub(super) fn new(
        model: &EvaluatedModel,
        vertex: &RootedVertex,
        position: usize,
        line_in: Line,
        line_out: Line,
        attached: &[WaveformSlot<f64>],
    ) -> Option<StepTable> {
        let kinds = attached
            .iter()
            .map(Kind::of)
            .collect::<Option<Vec<Kind>>>()?;
        let every_input: Vec<usize> = (0..=kinds.len()).collect();
        let slashed = matches!(line_out, Line::Quark { .. });
        let powers = vertex.momentum_power(&every_input, true);
        if kinds.len() > MAX_ATTACHED || powers + usize::from(slashed) > 1 {
            return None;
        }

        let zero = LorentzVector::new(0.0, 0.0, 0.0, 0.0);
        let axis = |mu: usize| {
            let mut e = [0.0; 4];
            e[mu] = 1.0;
            LorentzVector::new(e[0], e[1], e[2], e[3])
        };
        let propagator = propagator_operator(line_out, zero, 1.0);
        let mut entries = Vec::new();
        let dimension = |j: usize| kinds.get(j).map_or(1, |k| k.dimension());
        for b in 0..dimension(1) {
            for a in 0..dimension(0) {
                // The vertex as a matrix, with `momentum` on one line and zero on the others.
                let vertex_with = |momentum: Option<(Source, usize)>| -> Matrix {
                    let on = |source| match momentum {
                        Some((s, mu)) if s == source => axis(mu),
                        _ => zero,
                    };
                    let mut inputs: Vec<WaveformSlot<f64>> = (kinds.iter().zip([a, b]))
                        .enumerate()
                        .map(|(j, (kind, i))| kind.basis(i, on(Source::Attached(j))))
                        .collect();
                    inputs.insert(position, WaveformSlot::Empty);
                    let mut matrix = ZERO;
                    for from in 0..line_in.dimension() {
                        inputs[position] = line_in.wavefunction(unit(from), on(Source::Entering));
                        let current = components(&vertex.current(model, &inputs));
                        for (row, c) in matrix.iter_mut().zip(current) {
                            row[from] = c * f64::from(vertex.sign);
                        }
                    }
                    matrix
                };
                let mut push = |momentum: Option<(Source, usize)>, matrix: Matrix| {
                    for (to, row) in matrix.iter().enumerate() {
                        for (from, &value) in row.iter().enumerate() {
                            if value != Complex64::ZERO {
                                entries.push(Entry {
                                    from: from as u8,
                                    to: to as u8,
                                    attached: (a + 4 * b) as u8,
                                    momentum: momentum.map(|(s, mu)| (s, mu as u8)),
                                    value,
                                });
                            }
                        }
                    }
                };
                let at_rest = vertex_with(None);
                // All of the propagator of a boson or a ghost, and the mass term of a quark's.
                push(None, product(&propagator.constant, &at_rest));
                if let Some(slopes) = &propagator.linear {
                    for (mu, slope) in slopes.iter().enumerate() {
                        push(Some((Source::Leaving, mu)), product(slope, &at_rest));
                    }
                    continue;
                }
                let attached = (0..kinds.len()).map(Source::Attached);
                for source in std::iter::once(Source::Entering).chain(attached) {
                    for mu in 0..4 {
                        let mut slope = vertex_with(Some((source, mu)));
                        for (row, rest) in slope.iter_mut().zip(&at_rest) {
                            for (c, rest) in row.iter_mut().zip(rest) {
                                *c -= rest;
                            }
                        }
                        push(Some((source, mu)), product(&propagator.constant, &slope));
                    }
                }
            }
        }
        Some(StepTable { entries })
    }

    /// The step with `attached` at the vertex, `q + entering` on the line that enters it and
    /// `q + leaving` on the one that leaves, or `None` if it vanishes.
    pub(super) fn at(
        &self,
        attached: &[WaveformSlot<f64>],
        entering: LorentzVector<f64>,
        leaving: LorentzVector<f64>,
    ) -> Option<Step> {
        let mut values = [[Complex64::ONE; 4]; MAX_ATTACHED];
        // By source: the two loop lines, then the attached currents.
        let mut momenta = [[0.0; 4]; 2 + MAX_ATTACHED];
        let contravariant = |p: LorentzVector<f64>| [p.e(), p.px(), p.py(), p.pz()];
        momenta[0] = contravariant(entering);
        momenta[1] = contravariant(leaving);
        for (j, current) in attached.iter().enumerate() {
            values[j] = components(current);
            momenta[2 + j] = contravariant(current.momentum().expect("a current has a momentum"));
        }
        let [a, b] = values;
        let mut products = [Complex64::ZERO; 16];
        for (i, product) in products.iter_mut().enumerate() {
            *product = a[i % 4] * b[i / 4];
        }

        let mut constant: Block = ZERO_BLOCK;
        let mut slopes = [ZERO_BLOCK; 4];
        for entry in &self.entries {
            let value = products[usize::from(entry.attached)] * entry.value;
            let (from, to) = (usize::from(entry.from), usize::from(entry.to));
            match entry.momentum {
                None => constant.add(from, to, value),
                Some((source, mu)) => {
                    let mu = usize::from(mu);
                    let (line, on_loop) = match source {
                        Source::Entering => (0, true),
                        Source::Leaving => (1, true),
                        Source::Attached(j) => (2 + j, false),
                    };
                    constant.add(from, to, value * momenta[line][mu]);
                    if on_loop {
                        slopes[mu].add(from, to, value);
                    }
                }
            }
        }
        Step::new(constant, slopes)
    }
}
