//! The walk round the loop: each vertex and each propagator numerator as an operator on
//! the loop line's index.

use num_complex::Complex64;

use super::affine::{Affine, Matrix, ZERO};
use super::vertex::RootedVertex;
use crate::helas::eval::vertex_layer::{Adjoint, WaveformSlot};
use crate::helas::repr::lorentz::{
    Bispinor, Bra, ComplexVector, DiracAdjoint, Ket, LorentzVector, SpinorRepr, VectorRepr,
};
use crate::helas::wavefn::{DiracWf, ScalarWf, VectorWf};
use crate::oneloop::tensor::contraction::Numerator;
use crate::ufo::EvaluatedModel;

/// What runs along a loop propagator, and the index it carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::oneloop) enum Line {
    /// A gluon: a contravariant vector.
    Gluon,
    /// A ghost: no index.
    Ghost,
    /// A massless quark, walked as the ket or the bra its line carries here.
    Quark(Adjoint),
}

impl Line {
    /// How many values the line's index takes.
    pub(super) fn dimension(self) -> usize {
        match self {
            Line::Ghost => 1,
            Line::Gluon | Line::Quark(_) => 4,
        }
    }

    /// The sign between the momentum a wavefunction stores and the momentum `k` it
    /// carries into the next vertex. A ket stores what flows along its line, `+k`. A bra
    /// is walked against its line, and a boson stores what flows out of the vertex it
    /// enters: `−k`.
    pub(super) fn stored(self, k: LorentzVector<f64>) -> LorentzVector<f64> {
        match self {
            Line::Quark(Adjoint::Ket) => k,
            _ => -k,
        }
    }

    /// The wavefunction with components `value` that carries `k` into the next vertex.
    pub(in crate::oneloop) fn wavefunction(
        self,
        value: [Complex64; 4],
        k: LorentzVector<f64>,
    ) -> WaveformSlot<f64> {
        let momentum = self.stored(k);
        match self {
            Line::Gluon => WaveformSlot::Vector(VectorWf {
                eps: ComplexVector::new(value),
                momentum,
            }),
            Line::Ghost => WaveformSlot::Scalar(ScalarWf {
                value: value[0],
                momentum,
            }),
            Line::Quark(Adjoint::Ket) => WaveformSlot::FermionIn(DiracWf::from_spinor(
                Bispinor::from_components(value),
                momentum,
            )),
            Line::Quark(Adjoint::Bra) => WaveformSlot::FermionOut(DiracWf::from_spinor(
                Bispinor::from_components(value),
                momentum,
            )),
        }
    }

    /// The numerator of the line's propagator, `−i q̸` or `−i`, at line momentum `k`.
    fn numerator(self, value: [Complex64; 4], k: LorentzVector<f64>) -> [Complex64; 4] {
        let q = ComplexVector::from(self.stored(k));
        let value = match self {
            Line::Gluon | Line::Ghost => value,
            Line::Quark(Adjoint::Ket) => slash::<Ket>(value, &q),
            Line::Quark(Adjoint::Bra) => slash::<Bra>(value, &q),
        };
        value.map(|c| -Complex64::i() * c)
    }
}

fn slash<Adj: DiracAdjoint>(value: [Complex64; 4], q: &ComplexVector<f64>) -> [Complex64; 4] {
    let slashed = Bispinor::<f64, Adj>::from_components(value).slash(q);
    std::array::from_fn(|i| slashed.component(i))
}

/// The components of a current, with a scalar's value first.
pub(in crate::oneloop) fn components(current: &WaveformSlot<f64>) -> [Complex64; 4] {
    match current {
        WaveformSlot::FermionIn(f) => std::array::from_fn(|i| f.spinor.component(i)),
        WaveformSlot::FermionOut(f) => std::array::from_fn(|i| f.spinor.component(i)),
        WaveformSlot::Vector(v) => std::array::from_fn(|i| VectorRepr::component(&v.eps, i)),
        WaveformSlot::Scalar(s) => {
            let mut value = [Complex64::ZERO; 4];
            value[0] = s.value;
            value
        }
        other => unreachable!("a vertex of supported structures produced {other:?}"),
    }
}

/// The momentum a current brings into the vertex it enters.
pub(super) fn entering(current: &WaveformSlot<f64>) -> LorentzVector<f64> {
    let stored = current.momentum().expect("a current carries a momentum");
    match current {
        WaveformSlot::FermionIn(_) => stored,
        _ => -stored,
    }
}

/// A power of two at least as large as every component of `momenta`, or 1 if all vanish.
pub(super) fn scale_of(momenta: impl IntoIterator<Item = LorentzVector<f64>>) -> f64 {
    let largest = momenta
        .into_iter()
        .flat_map(|p| [p.e(), p.px(), p.py(), p.pz()])
        .fold(0.0, |a: f64, c| a.max(c.abs()));
    if largest > 0.0 {
        largest.log2().ceil().exp2()
    } else {
        1.0
    }
}

/// A loop vertex, between the line entering it and the one leaving.
#[derive(Clone, Copy, Debug)]
pub(super) struct Passage<'a> {
    pub(super) vertex: &'a RootedVertex,
    /// Position of the entering line among the vertex's inputs.
    pub(super) position: usize,
    pub(super) line_in: Line,
}

impl Passage<'_> {
    /// The vertex as an operator from the entering line's index to the leaving line's,
    /// with `attached` in the other input slots and `q + offset` on the entering line.
    pub(super) fn vertex_operator(
        &self,
        model: &EvaluatedModel,
        attached: &[WaveformSlot<f64>],
        offset: LorentzVector<f64>,
        unit: f64,
    ) -> Affine {
        let depends_on_q = self.vertex.momentum_power(&[self.position], true) > 0;
        Affine::sampled(unit, depends_on_q, |[e, x, y, z]| {
            let k = LorentzVector::new(e, x, y, z) + offset;
            let sign = Complex64::from(f64::from(self.vertex.sign));
            columns(self.line_in, |value| {
                let mut inputs = attached.to_vec();
                inputs.insert(self.position, self.line_in.wavefunction(value, k));
                components(&self.vertex.current(model, &inputs)).map(|c| sign * c)
            })
        })
    }
}

/// The numerator of `line`'s propagator, as an operator, with `q + offset` on it.
pub(super) fn propagator_operator(line: Line, offset: LorentzVector<f64>, unit: f64) -> Affine {
    Affine::sampled(unit, matches!(line, Line::Quark(_)), |[e, x, y, z]| {
        let k = LorentzVector::new(e, x, y, z) + offset;
        columns(line, |value| line.numerator(value, k))
    })
}

/// The matrix whose columns are `image` of the basis values of `line`'s index.
fn columns(line: Line, image: impl Fn([Complex64; 4]) -> [Complex64; 4]) -> Matrix {
    let mut matrix = ZERO;
    for i in 0..line.dimension() {
        let mut basis = [Complex64::ZERO; 4];
        basis[i] = Complex64::ONE;
        for (row, c) in matrix.iter_mut().zip(image(basis)) {
            row[i] = c;
        }
    }
    matrix
}

/// The trace of the product of `operators`, the first acting first, over the index of
/// `line`, on which the product begins and ends.
pub(super) fn trace(line: Line, operators: &[Affine], rank: usize) -> Numerator {
    let mut total = Numerator::zero(rank);
    for i in 0..line.dimension() {
        let mut value = [Numerator::zero(rank); 4];
        *value[i].coefficient_mut(&[]) = Complex64::ONE;
        let mut degree = 0;
        for operator in operators {
            value = operator.apply(&value, degree);
            degree += usize::from(operator.linear.is_some());
        }
        total.add_scaled(Complex64::ONE, &value[i]);
    }
    total
}
