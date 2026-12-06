//! Local log-bicubic PDF interpolation in `(ln x, ln Q²)`.
//!
//! This replicates LHAPDF6's `LogBicubicInterpolator` (the `lhagrid1` default
//! interpolator, `logcubic`): a *local* cubic Hermite in each of `ln x` and
//! `ln Q²`, with knot derivatives estimated by finite differences of the
//! `x·f` values. It is deliberately not a scipy-style global B-spline: a global
//! spline is a different algorithm and does not reproduce LHAPDF (and hence the
//! MadGraph cross section it feeds) off-knot.
//!
//! A member is stored as its knots. The x-direction cubic's four polynomial
//! coefficients `[a, b, c, d]` are built on use from the `x·f` values around
//! the point, in the arithmetic LHAPDF's `GridPDF::_computePolynomialCoefficients`
//! precomputes them with, so each is the value a precomputed table would hold.
//! A table of them costs four `f64` per knot against the knots' one, and a
//! systematics request holds hundreds of members at once. The Q²-direction
//! cubic is assembled at evaluation time from the x-interpolated values on the
//! four surrounding Q² knots (Hermite with central/one-sided finite-difference
//! slopes).
//!
//! # Kernel shape
//!
//! Tables and evaluation are `f64` throughout, and the kernel is written in the
//! shape a lane-parallel (SIMT) implementation needs, so that the fast scalar
//! form and a future vector form are the same code:
//!
//! - **Index computation is separated from arithmetic.** Band selection, the two
//!   knot searches and the two interval fractions happen once per `(x, Q²)`;
//!   everything after them is straight-line floating point over the knots
//!   around the point.
//! - **Every lane reads its own cell.** The reading is generic over the scalar
//!   [`Real`]: on a lane pack each lane finds its band, its knot intervals
//!   ([`Lanewise::search_le`](crate::helas::repr::lanewise::Lanewise::search_le))
//!   and its knots (`gather`), and every operation is the `f64` one on that
//!   lane, so a lane's value is the `f64` reading's bit for bit. A pack whose
//!   lanes sit in different bands takes one pass per band.
//! - **The Q²-slope stencils are branch-free.** The forward/backward/central
//!   finite-difference cases differ only by a clamped neighbour index, taken
//!   per point, and per-interval constants ([`QCells`]) resolved when the member
//!   is built.
//!   The one case that is genuinely a different formula — the bilinear fallback
//!   for a band with two Q² knots — is a property of the band, decided at build
//!   time, not of the point.
//! - **The x-direction stencil is resolved per point.** Its one-sided ends
//!   ([`XCell`]) are a property of the x interval, chosen once per point, and
//!   the x-direction cubic is a Horner chain of fused multiply-adds. The
//!   Q²-direction Hermite deliberately is not: see [`cubic_hermite`].
//!
//! A batch-of-points variant is a mechanical extension of this shape: hold the
//! per-point indices in lanes, gather the knots around each point, and run the
//! same arithmetic. It is not built here because no caller can feed it — the
//! hadronic integrand is a single-point closure — and an unused batched API
//! would be untested surface. Extrapolation stays a scalar fallback either way.

use super::grid::SubGrid;
use super::{flavor_slot, FlavorRow, FLAVOR_SLOTS};
use crate::helas::repr::lanewise::{LaneIndex, Mask};
use crate::helas::repr::Real;

/// Raised when an evaluation point lies inside the grid's overall extent but in
/// none of its subgrids — a gap between bands, which a well-formed `lhagrid1`
/// member does not have. Points *outside* the extent are not this: they are
/// continued by [`super::extrap`].
#[derive(Debug, Clone, PartialEq)]
pub struct OutOfRange {
    pub(crate) x: f64,
    pub(crate) q2: f64,
    pub(crate) x_min: f64,
    pub(crate) x_max: f64,
    pub(crate) q2_min: f64,
    pub(crate) q2_max: f64,
}

impl std::fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PDF evaluation point (x={}, Q²={}) falls in no subgrid of a member \
             whose support is x∈[{}, {}], Q²∈[{}, {}]",
            self.x, self.q2, self.x_min, self.x_max, self.q2_min, self.q2_max
        )
    }
}

impl std::error::Error for OutOfRange {}

/// The grid knots an out-of-range continuation is built from, in LHAPDF's
/// flattened layout: one x axis shared by every subgrid, and a Q² axis that is
/// the bands' knots concatenated in order. `q2_max1` is therefore the
/// second-to-last entry of that concatenation — the *last* band's penultimate
/// knot — and not a per-band quantity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GridEdges {
    pub(crate) x_min: f64,
    /// The second x knot: the continuation below `x_min` is the line through
    /// the first two.
    pub(crate) x_min1: f64,
    pub(crate) x_max: f64,
    pub(crate) q2_min: f64,
    /// The second-to-last knot of the flattened Q² axis.
    pub(crate) q2_max1: f64,
    pub(crate) q2_max: f64,
}

/// A minimal seam over the 2D interpolation backend, so the evaluation
/// algorithm can be swapped without touching the [`super::PdfMember`] API.
/// The single implementation is the LHAPDF-matching [`LogBicubic`].
pub(crate) trait Bicubic2D {
    /// `x·f(x, Q²)` for PDG code `pdg` (0 aliases the gluon 21). Callers pass
    /// in-range points; a point in no subgrid is an [`OutOfRange`].
    fn xfx_q2<F: Real>(&self, pdg: i32, x: F, q2: F) -> Result<F, OutOfRange>;

    /// Every tabulated flavor's `x·f(x, Q²)` at one point, written into `out` by
    /// [`super::flavor_slot`]. Slots the grid does not carry are set to zero.
    /// This is the form the luminosity sums want: one point, all flavors.
    fn xfx_all<F: Real>(&self, x: F, q2: F, out: &mut FlavorRow<F>) -> Result<(), OutOfRange>;

    /// The grid's own edge knots, which is what a continuation past them needs.
    fn edges(&self) -> GridEdges;

    /// Whether the grid carries `pdg` at all (0 aliases the gluon 21). An absent
    /// flavor is exactly zero everywhere rather than a value to continue.
    fn has_flavor(&self, pdg: i32) -> bool;

    /// The `(slot, pdg)` pairs some band of this grid carries, ascending in
    /// slot — the set an all-flavor reading is defined on.
    fn present_flavors(&self) -> &[(u8, i32)];
}

/// One member's log-bicubic interpolator: its subgrids, one per Q² band, and
/// per band the few constants evaluation needs beside the knots.
#[derive(Debug, Clone)]
pub(crate) struct LogBicubic {
    /// The parsed subgrids, in file order: the knots every value is built from.
    grids: Vec<SubGrid>,
    /// Per-band evaluation constants, index-aligned with `grids`.
    bands: Vec<Band>,
    edges: GridEdges,
    /// `(slot, pdg)` for every flavor some band carries, ascending in slot.
    present: Vec<(u8, i32)>,
    /// Slot → whether some band carries that flavor, for an O(1)
    /// [`Bicubic2D::has_flavor`].
    has_slot: [bool; FLAVOR_SLOTS],
}

/// Per-Q²-interval constants of the Hermite slope stencil, one entry per
/// interval `iq` of a band.
///
/// The three finite-difference cases LHAPDF distinguishes — forward at the
/// band's lower Q² edge, backward at its upper edge, central in between —
/// collapse into a single expression
///
/// ```text
/// vdl = (vh - vl + (vl - vll)·dlogq·inv_dlogq_lo) · half_lo
/// vdh = (vh - vl + (vhh - vh)·dlogq·inv_dlogq_hi) · half_hi
/// ```
///
/// once the neighbour index is clamped onto the interval's own knot (so the
/// difference `vl - vll` or `vhh - vh` is exactly zero at an edge), the
/// reciprocal spacing there is zero, and the halving factor is one. That is the
/// same arithmetic in the same order as the branching form, with the edge terms
/// multiplied by zero instead of skipped.
#[derive(Debug, Clone, Default)]
struct QCells {
    /// `logq2s[iq+1] - logq2s[iq]`.
    dlogq: Vec<f64>,
    /// `1 / (logq2s[iq] - logq2s[iq-1])`, zero at the band's lower Q² edge.
    inv_dlogq_lo: Vec<f64>,
    /// `1 / (logq2s[iq+2] - logq2s[iq+1])`, zero at the band's upper Q² edge.
    inv_dlogq_hi: Vec<f64>,
    /// `0.5` for a central difference, `1.0` where the one-sided difference is
    /// the whole slope.
    half_lo: Vec<f64>,
    half_hi: Vec<f64>,
}

/// One band's evaluation constants: the log-knot coordinates both directions
/// interpolate in, the Q² stencil, and the flavor maps. The `x·f` values are
/// the band's [`SubGrid`]'s own.
#[derive(Debug, Clone)]
struct Band {
    /// Flavor-list position → [`super::flavor_slot`], the scatter an all-flavor
    /// reading writes through.
    slot_of_flavor: Vec<usize>,
    /// Slot → flavor-list position, or `usize::MAX` for a flavor this band does
    /// not carry. Replaces the linear scan over the flavor list.
    flavor_of_slot: [usize; FLAVOR_SLOTS],
    logxs: Vec<f64>,
    logq2s: Vec<f64>,
    x_min: f64,
    x_max: f64,
    q2_min: f64,
    q2_max: f64,
    nq: usize,
    nf: usize,
    /// Slope stencil constants, one entry per Q² interval.
    q: QCells,
    /// A band with two Q² knots carries no third knot to take a finite
    /// difference against, and LHAPDF drops to bilinear there. It is a property
    /// of the band, so the choice is made here rather than per point.
    degenerate: bool,
}

/// `v` where `m` is set, `alt` (a point every lane can read at) elsewhere: the
/// coordinates one masked pass reads at. A pass every lane takes reads `v`
/// itself.
#[inline(always)]
pub(crate) fn on_lanes<F: Real>(m: F::Mask, v: F, alt: f64) -> F {
    if m.all() {
        v
    } else {
        F::select(m, v, F::splat(alt))
    }
}

/// `v` on the lanes `m` sets and `acc` on the others: one masked pass's result
/// merged into the reading being assembled.
#[inline(always)]
pub(crate) fn merge<F: Real>(m: F::Mask, v: F, acc: F) -> F {
    if m.all() {
        v
    } else {
        F::select(m, v, acc)
    }
}

/// `a()` on the lanes `m` sets and `b()` elsewhere, running only the arm a
/// uniform mask needs. Both arms are pure, so running both on a mixed pack and
/// selecting is the per-lane choice.
#[inline(always)]
pub(crate) fn lazy_select<F: Real>(m: F::Mask, a: impl FnOnce() -> F, b: impl FnOnce() -> F) -> F {
    if m.all() {
        a()
    } else if !m.any() {
        b()
    } else {
        F::select(m, a(), b())
    }
}

impl LogBicubic {
    /// The interpolator over a member's subgrids, which it keeps.
    pub(crate) fn build(grids: Vec<SubGrid>) -> Self {
        let bands: Vec<Band> = grids.iter().map(Band::build).collect();

        let mut has_slot = [false; FLAVOR_SLOTS];
        let mut present: Vec<(u8, i32)> = Vec::new();
        for sg in &grids {
            for &pdg in &sg.flavors {
                let slot = flavor_slot(pdg).expect("checked when the band was built");
                if !has_slot[slot] {
                    has_slot[slot] = true;
                    present.push((slot as u8, super::normalize_flavor_pdg(pdg)));
                }
            }
        }
        present.sort_unstable();

        LogBicubic {
            edges: edges_of(&grids),
            grids,
            bands,
            present,
            has_slot,
        }
    }

    /// The subgrids the member was built from, in file order.
    pub(crate) fn subgrids(&self) -> &[SubGrid] {
        &self.grids
    }

    /// The band each lane reads from: the first whose `(x, Q²)` support
    /// contains the lane's point, with the mask of lanes some band contains. On
    /// an ordered member a seam value is in two bands' support and lands in the
    /// lower one.
    #[inline]
    fn select_band<F: Real>(&self, x: F, q2: F) -> (F::Index, F::Mask) {
        let mut band = F::Index::default();
        let mut found = F::Mask::splat(false);
        for (i, b) in self.bands.iter().enumerate() {
            let inside = x.ge_mask(F::splat(b.x_min))
                & x.le_mask(F::splat(b.x_max))
                & q2.ge_mask(F::splat(b.q2_min))
                & q2.le_mask(F::splat(b.q2_max));
            let first = inside & !found;
            band = F::Index::select(first, F::Index::splat(i), band);
            found = found | first;
            if found.all() {
                break;
            }
        }
        (band, found)
    }

    /// The out-of-range report for the lowest lane no band contains.
    #[cold]
    fn first_out_of_range<F: Real>(&self, x: F, q2: F, found: F::Mask) -> OutOfRange {
        let lane = (0..F::LANES)
            .find(|&l| !found.lane(l))
            .expect("some lane is in no band");
        self.out_of_range(x.lane(lane), q2.lane(lane))
    }

    /// The union extent of every band, for an out-of-range report.
    #[cold]
    fn out_of_range(&self, x: f64, q2: f64) -> OutOfRange {
        let mut e = OutOfRange {
            x,
            q2,
            x_min: f64::INFINITY,
            x_max: f64::NEG_INFINITY,
            q2_min: f64::INFINITY,
            q2_max: f64::NEG_INFINITY,
        };
        for b in &self.bands {
            e.x_min = e.x_min.min(b.x_min);
            e.x_max = e.x_max.max(b.x_max);
            e.q2_min = e.q2_min.min(b.q2_min);
            e.q2_max = e.q2_max.max(b.q2_max);
        }
        e
    }

    /// One pass per band some lane reads from. `pass(i, mask, x, q2)` reads band
    /// `i` on the lanes `mask` sets; the others read at the band's own lower
    /// corner, so every lane's lookup stays inside the band, and the caller
    /// discards them.
    #[inline]
    fn per_band<F: Real>(
        &self,
        x: F,
        q2: F,
        mut pass: impl FnMut(usize, F::Mask, F, F),
    ) -> Result<(), OutOfRange> {
        let (band, found) = self.select_band(x, q2);
        if !found.all() {
            return Err(self.first_out_of_range(x, q2, found));
        }
        for (i, b) in self.bands.iter().enumerate() {
            let m = band.eq_mask(F::Index::splat(i));
            if !m.any() {
                continue;
            }
            pass(i, m, on_lanes(m, x, b.x_min), on_lanes(m, q2, b.q2_min));
        }
        Ok(())
    }
}

/// The flattened edge knots, assembled exactly as LHAPDF's `KnotArray` holds
/// them: the x axis off the first band (every band shares it) and the Q² axis as
/// the bands' knots concatenated. A grid too small to name an edge reports NaN
/// there, which fails every comparison and so leaves no point in range.
fn edges_of(subgrids: &[SubGrid]) -> GridEdges {
    let xs: &[f64] = subgrids.first().map(|sg| sg.x.as_slice()).unwrap_or(&[]);
    let flat_q2: Vec<f64> = subgrids
        .iter()
        .flat_map(|sg| sg.q2.iter().copied())
        .collect();
    let nq = flat_q2.len();
    GridEdges {
        x_min: xs.first().copied().unwrap_or(f64::NAN),
        x_min1: xs.get(1).copied().unwrap_or(f64::NAN),
        x_max: xs.last().copied().unwrap_or(f64::NAN),
        q2_min: flat_q2.first().copied().unwrap_or(f64::NAN),
        q2_max1: if nq >= 2 { flat_q2[nq - 2] } else { f64::NAN },
        q2_max: flat_q2.last().copied().unwrap_or(f64::NAN),
    }
}

impl Bicubic2D for LogBicubic {
    fn xfx_q2<F: Real>(&self, pdg: i32, x: F, q2: F) -> Result<F, OutOfRange> {
        let mut value = F::zero();
        // A flavor no band carries reads exactly zero, as LHAPDF returns.
        let slot = flavor_slot(pdg);
        self.per_band(x, q2, |i, m, x, q2| {
            let ifl = slot.map_or(ABSENT, |s| self.bands[i].flavor_of_slot[s]);
            if ifl != ABSENT {
                let v = self.bands[i].eval_one(&self.grids[i].xf, ifl, x, q2);
                value = merge(m, v, value);
            } else {
                value = merge(m, F::zero(), value);
            }
        })?;
        Ok(value)
    }

    fn xfx_all<F: Real>(&self, x: F, q2: F, out: &mut FlavorRow<F>) -> Result<(), OutOfRange> {
        *out = [F::zero(); FLAVOR_SLOTS];
        let mut row = [F::zero(); FLAVOR_SLOTS];
        self.per_band(x, q2, |i, m, x, q2| {
            if m.all() {
                self.bands[i].eval_all(&self.grids[i].xf, x, q2, out);
            } else {
                row = [F::zero(); FLAVOR_SLOTS];
                self.bands[i].eval_all(&self.grids[i].xf, x, q2, &mut row);
                for (o, &v) in out.iter_mut().zip(&row) {
                    *o = F::select(m, v, *o);
                }
            }
        })
    }

    fn edges(&self) -> GridEdges {
        self.edges
    }

    fn has_flavor(&self, pdg: i32) -> bool {
        flavor_slot(pdg).is_some_and(|slot| self.has_slot[slot])
    }

    fn present_flavors(&self) -> &[(u8, i32)] {
        &self.present
    }
}

/// Marks a slot no band position corresponds to, in `flavor_of_slot`.
const ABSENT: usize = usize::MAX;

/// Largest knot index `i` with `knots[i] <= value`, clamped to `len-2` so
/// `i` and `i+1` are always valid: LHAPDF's `indexbelow`, per lane. That is
/// the count of *interior* knots at or below the value — a value below the
/// first knot, or NaN, counts none and takes interval 0. `knots` holds at
/// least two knots.
#[inline]
fn index_below<F: Real>(value: F, knots: &[f64]) -> F::Index {
    value.search_le(&knots[1..knots.len() - 1])
}

/// Where each lane's point sits in one band: the interval indices, the two
/// interval fractions and the stencil, computed once and shared by every
/// flavor.
struct Cell<F: Real> {
    ix: F::Index,
    iq: F::Index,
    tlogx: F,
    tlogq: F,
    q: QStencil<F>,
    x: XCell<F>,
}

/// One lane's [`QCells`] entry, gathered at its Q² interval.
struct QStencil<F: Real> {
    dlogq: F,
    inv_dlogq_lo: F,
    inv_dlogq_hi: F,
    half_lo: F,
    half_hi: F,
    iq_lo: F::Index,
    iq_hi: F::Index,
}

/// The x-direction counterpart of [`QStencil`] for one x interval `ix`: the knots
/// and spacings LHAPDF's `_ddx` differences against at the interval's two ends.
///
/// `_ddx` (log-space) at knot `i` is the one-sided difference toward the
/// interior at the first and last x knot, and the mean of the two one-sided
/// differences in between. The difference across the interval itself enters
/// both end slopes; the outer ones are clamped onto the interval's own knots at
/// a grid edge (so they are finite and unused), and `lower`/`upper` select the
/// one-sided form there.
struct XCell<F: Real> {
    /// `logxs[ix+1] - logxs[ix]`.
    dlogx: F,
    /// `logxs[ix] - logxs[ix-1]`, or `dlogx` at the first interval.
    dlogx_lo: F,
    /// `logxs[ix+2] - logxs[ix+1]`, or `dlogx` at the last interval.
    dlogx_hi: F,
    /// `ix - 1`, clamped to `ix` at the first interval.
    ix_lo: F::Index,
    /// `ix + 2`, clamped to `ix + 1` at the last interval.
    ix_hi: F::Index,
    /// `ix` is the first x knot.
    lower: F::Mask,
    /// `ix + 1` is the last x knot.
    upper: F::Mask,
}

impl Band {
    fn build(sg: &SubGrid) -> Self {
        let nx = sg.nx();
        let nq = sg.nq();
        let nf = sg.nf();
        let logxs: Vec<f64> = sg.x.iter().map(|&v| v.ln()).collect();
        let logq2s: Vec<f64> = sg.q2.iter().map(|&v| v.ln()).collect();

        let mut flavor_of_slot = [ABSENT; FLAVOR_SLOTS];
        let mut slot_of_flavor = vec![0usize; nf];
        for (ifl, &pdg) in sg.flavors.iter().enumerate() {
            let slot = flavor_slot(pdg).unwrap_or_else(|| {
                panic!(
                    "subgrid flavor list carries PDG code {pdg}, which is not a parton \
                     density this reader has a slot for (quarks -6..=6, gluon 21, photon 22)"
                )
            });
            slot_of_flavor[ifl] = slot;
            // First position wins, matching the scan over the flavor list a
            // duplicated code would have resolved to.
            if flavor_of_slot[slot] == ABSENT {
                flavor_of_slot[slot] = ifl;
            }
        }

        let mut q = QCells::default();
        for iq in 0..nq.saturating_sub(1) {
            let lower = iq == 0;
            let upper = iq + 1 == nq - 1;
            q.dlogq.push(logq2s[iq + 1] - logq2s[iq]);
            q.inv_dlogq_lo.push(if lower {
                0.0
            } else {
                1.0 / (logq2s[iq] - logq2s[iq - 1])
            });
            q.inv_dlogq_hi.push(if upper {
                0.0
            } else {
                1.0 / (logq2s[iq + 2] - logq2s[iq + 1])
            });
            q.half_lo.push(if lower { 1.0 } else { 0.5 });
            q.half_hi.push(if upper { 1.0 } else { 0.5 });
        }

        Band {
            slot_of_flavor,
            flavor_of_slot,
            logxs,
            logq2s,
            x_min: sg.x[0],
            x_max: sg.x[nx - 1],
            q2_min: sg.q2[0],
            q2_max: sg.q2[nq - 1],
            nq,
            nf,
            q,
            degenerate: nq == 2,
        }
    }

    /// Locate `(x, Q²)` in this band, per lane. All the index work and both
    /// `ln` calls happen here, once per point however many flavors are read.
    #[inline]
    fn locate<F: Real>(&self, x: F, q2: F) -> (Cell<F>, F, F) {
        let logx = x.ln();
        let logq2 = q2.ln();
        // ln is monotone, so locating the interval on the log-knots is identical
        // to locating it on the raw knots; use the log-knots directly.
        let ix = index_below(logx, &self.logxs);
        let iq = index_below(logq2, &self.logq2s);
        let nx = self.logxs.len();
        let q = QStencil {
            dlogq: F::gather(&self.q.dlogq, iq),
            inv_dlogq_lo: F::gather(&self.q.inv_dlogq_lo, iq),
            inv_dlogq_hi: F::gather(&self.q.inv_dlogq_hi, iq),
            half_lo: F::gather(&self.q.half_lo, iq),
            half_hi: F::gather(&self.q.half_hi, iq),
            // `iq - 1` and `iq + 2`, held on the interval's own knots at the
            // band's edges, where the slope's difference term is zero.
            iq_lo: iq.saturating_dec(),
            iq_hi: iq.offset(2).clamp_index(0, self.nq - 1),
        };
        let at_ix = F::gather(&self.logxs, ix);
        let at_ix1 = F::gather(&self.logxs, ix.offset(1));
        let dlogx = at_ix1 - at_ix;
        let lower = ix.eq_mask(F::Index::splat(0));
        let upper = ix.eq_mask(F::Index::splat(nx - 2));
        let ix_lo = ix.saturating_dec();
        let ix_hi = ix.offset(2).clamp_index(0, nx - 1);
        let x = XCell {
            dlogx,
            dlogx_lo: lazy_select(lower, || dlogx, || at_ix - F::gather(&self.logxs, ix_lo)),
            dlogx_hi: lazy_select(upper, || dlogx, || F::gather(&self.logxs, ix_hi) - at_ix1),
            ix_lo,
            ix_hi,
            lower,
            upper,
        };
        let cell = Cell {
            ix,
            iq,
            tlogx: (logx - at_ix) / dlogx,
            tlogq: (logq2 - F::gather(&self.logq2s, iq)) / q.dlogq,
            q,
            x,
        };
        (cell, logx, logq2)
    }

    /// The flat `xf` index of knot `(ix, iq)` of flavor `ifl`.
    #[inline(always)]
    fn at<F: Real>(&self, ix: F::Index, iq: F::Index, ifl: usize) -> F::Index {
        ix.mul_add(self.nq, iq)
            .mul_add(self.nf, F::Index::splat(ifl))
    }

    /// The x-direction cubic of flavor `ifl` on Q² knot `iq`, over the located
    /// x interval, at the located fraction.
    ///
    /// The coefficients are LHAPDF's `GridPDF::_computePolynomialCoefficients`
    /// (log-space): `_ddx` slopes at the interval's two ends scaled by its
    /// width, then `[a, b, c, d]` of `a·t³ + b·t² + c·t + d`, in its operation
    /// order. Every operation is IEEE-exact given its operands, so a
    /// coefficient built here is the one a precomputed table would hold, bit for
    /// bit, and the cubic is that table's Horner chain.
    #[inline]
    fn x_cubic<F: Real>(&self, xf: &[f64], cell: &Cell<F>, iq: F::Index, ifl: usize) -> F {
        let xc = &cell.x;
        let at = |ix: F::Index| F::gather(xf, self.at::<F>(ix, iq, ifl));
        let (v_lo, vl, vh, v_hi) = (
            at(xc.ix_lo),
            at(cell.ix),
            at(cell.ix.offset(1)),
            at(xc.ix_hi),
        );
        let two = F::splat(2.0);
        let three = F::splat(3.0);
        let across = (vh - vl) / xc.dlogx;
        let ddx_l = lazy_select(
            xc.lower,
            || across,
            || ((vl - v_lo) / xc.dlogx_lo + across) / two,
        );
        let ddx_h = lazy_select(
            xc.upper,
            || across,
            || (across + (v_hi - vh) / xc.dlogx_hi) / two,
        );
        let vdl = ddx_l * xc.dlogx;
        let vdh = ddx_h * xc.dlogx;

        let a = vdh + vdl - two * vh + two * vl;
        let b = three * vh - three * vl - two * vdl - vdh;
        let c = vdl;
        let d = vl;
        cubic_x(cell.tlogx, &[a, b, c, d])
    }

    /// One flavor's `x·f` in an already-located cell.
    #[inline]
    fn eval_at<F: Real>(&self, xf: &[f64], cell: &Cell<F>, ifl: usize) -> F {
        let q = &cell.q;
        let vl = self.x_cubic(xf, cell, cell.iq, ifl);
        let vh = self.x_cubic(xf, cell, cell.iq.offset(1), ifl);
        let vll = self.x_cubic(xf, cell, q.iq_lo, ifl);
        let vhh = self.x_cubic(xf, cell, q.iq_hi, ifl);
        let d = vh - vl;
        let vdl = (d + (vl - vll) * q.dlogq * q.inv_dlogq_lo) * q.half_lo;
        let vdh = (d + (vhh - vh) * q.dlogq * q.inv_dlogq_hi) * q.half_hi;
        cubic_hermite(cell.tlogq, vl, vdl, vh, vdh)
    }

    /// Evaluate `x·f` at `(x, Q²)` for one flavor position.
    fn eval_one<F: Real>(&self, xf: &[f64], ifl: usize, x: F, q2: F) -> F {
        let (cell, logx, logq2) = self.locate(x, q2);
        if self.degenerate {
            return self.bilinear(xf, &cell, logx, logq2, ifl);
        }
        self.eval_at(xf, &cell, ifl)
    }

    /// Evaluate `x·f` at `(x, Q²)` for every flavor this band carries, writing
    /// each into its slot of `out`.
    fn eval_all<F: Real>(&self, xf: &[f64], x: F, q2: F, out: &mut FlavorRow<F>) {
        let (cell, logx, logq2) = self.locate(x, q2);
        if self.degenerate {
            for (ifl, &slot) in self.slot_of_flavor.iter().enumerate() {
                out[slot] = self.bilinear(xf, &cell, logx, logq2, ifl);
            }
        } else {
            for (ifl, &slot) in self.slot_of_flavor.iter().enumerate() {
                out[slot] = self.eval_at(xf, &cell, ifl);
            }
        }
    }

    /// LHAPDF's degenerate case: a band whose only two Q² knots are both grid
    /// edges has no finite difference to take, and falls back to bilinear on the
    /// raw values.
    fn bilinear<F: Real>(&self, xf: &[f64], cell: &Cell<F>, logx: F, logq2: F, ifl: usize) -> F {
        let (ix, iq) = (cell.ix, cell.iq);
        let (ix1, iq1) = (ix.offset(1), iq.offset(1));
        let at = |ix: F::Index, iq: F::Index| F::gather(xf, self.at::<F>(ix, iq, ifl));
        let (lx, hx) = (F::gather(&self.logxs, ix), F::gather(&self.logxs, ix1));
        let f_ql = interp_linear(logx, lx, hx, at(ix, iq), at(ix1, iq));
        let f_qh = interp_linear(logx, lx, hx, at(ix, iq1), at(ix1, iq1));
        let (lq, hq) = (F::gather(&self.logq2s, iq), F::gather(&self.logq2s, iq1));
        interp_linear(logq2, lq, hq, f_ql, f_qh)
    }
}

/// Cubic from coefficients `[a, b, c, d]`: `a·t³ + b·t² + c·t + d`, in Horner
/// form over [`Real::mul_add_fast`] (fused where the target has FMA). The
/// monomial coefficients *are* the Horner coefficients, so this is an
/// evaluation-order change and not a different polynomial.
#[inline]
fn cubic_x<F: Real>(t: F, coeffs: &[F]) -> F {
    coeffs[0]
        .mul_add_fast(t, coeffs[1])
        .mul_add_fast(t, coeffs[2])
        .mul_add_fast(t, coeffs[3])
}

/// Cubic Hermite on `[0,1]` from edge values `vl, vh` and edge slopes
/// `vdl, vdh` (already scaled by the interval width). Operation order mirrors
/// LHAPDF's `_interpolateCubic(t, vl, vdl, vh, vdh)`, and that is a constraint
/// rather than an accident, for two independent reasons.
///
/// **The interval's ends are exact.** At `t = 1` the four basis weights are
/// `2−3+1`, `1−2+1`, `−2+3` and `1−1`, each exact in binary, so the sum is `vh`
/// to the bit; likewise `vl` at `t = 0`. Collecting the basis into monomial
/// coefficients and running Horner reaches `vh` only through a cancellation
/// between them, which costs eight orders on node reproduction at a band's top
/// Q² knot (worst `|Δ|` over the LHAPDF on-knot probes: `2.7e-20` this way,
/// `2.7e-12` under Horner).
///
/// **The `x → 1` residue is not reconstructible.** Where `x·f` has died the four
/// inputs cancel by some thirty orders, leaving a rounding residue around
/// `1e-35` rather than a density; reproducing *LHAPDF's* residue is the only
/// sense in which the two agree at such a point, and Horner moves it by parts in
/// `1e5`. That is nothing absolutely, and the continuation comparison past the
/// grid boundaries screens it as such — but the two gates that reconstruct the
/// upper continuation from its endpoints compare relatively, and see it.
///
/// The x-direction cubic has no such cancellation and is evaluated by Horner.
#[inline]
fn cubic_hermite<F: Real>(t: F, vl: F, vdl: F, vh: F, vdh: F) -> F {
    let one = F::one();
    let two = one + one;
    let three = two + one;
    let t2 = t * t;
    let t3 = t * t2;
    let p0 = (two * t3 - three * t2 + one) * vl;
    let m0 = (t3 - two * t2 + t) * vdl;
    let p1 = (-two * t3 + three * t2) * vh;
    let m1 = (t3 - t2) * vdh;
    p0 + m0 + p1 + m1
}

/// Linear interpolation `yl + (x-xl)/(xh-xl)·(yh-yl)`.
#[inline]
fn interp_linear<F: Real>(x: F, xl: F, xh: F, yl: F, yh: F) -> F {
    yl + (x - xl) / (xh - xl) * (yh - yl)
}

/// The interpolation kernels on a four-lane pack whose lanes all differ, against
/// each lane's `f64` evaluation, bit for bit: every lane gathers its own knot
/// values, which is the shape a lane lookup hands them.
#[cfg(test)]
mod lane_tests {
    use super::*;
    use crate::helas::eval::LaneField;

    type L = LaneField<4>;

    #[test]
    fn interpolation_kernels_lanes_match_scalar() {
        let t = [0.0, 0.31, 0.77, 1.0];
        let v: [[f64; 4]; 4] = std::array::from_fn(|k| {
            let k = k as f64;
            [
                0.42 + 0.1 * k,
                -0.013 * (k + 1.0),
                0.57 - 0.05 * k,
                0.021 * k - 0.004,
            ]
        });
        let lane = |c: usize| L::from_array(std::array::from_fn(|k| v[k][c]));
        let got = cubic_hermite(L::from_array(t), lane(0), lane(1), lane(2), lane(3)).to_array();
        let coeffs: [L; 4] = std::array::from_fn(lane);
        let got_x = cubic_x(L::from_array(t), &coeffs).to_array();
        for k in 0..4 {
            let [vl, vdl, vh, vdh] = v[k];
            assert_eq!(
                got[k].to_bits(),
                cubic_hermite(t[k], vl, vdl, vh, vdh).to_bits(),
                "hermite, lane {k}"
            );
            assert_eq!(
                got_x[k].to_bits(),
                cubic_x(t[k], &v[k]).to_bits(),
                "cubic_x, lane {k}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Geometrically spaced knots (log-uniform), as PDF grids use.
    fn geomspace(a: f64, b: f64, n: usize) -> Vec<f64> {
        let (la, lb) = (a.ln(), b.ln());
        (0..n)
            .map(|i| (la + (lb - la) * i as f64 / (n - 1) as f64).exp())
            .collect()
    }

    /// A subgrid whose `x·f` is a chosen function of `(ln x, ln Q²)` per flavor.
    fn subgrid_from_fn(
        x: &[f64],
        q2: &[f64],
        flavors: &[i32],
        val: impl Fn(f64, f64, i32) -> f64,
    ) -> SubGrid {
        let (nx, nq, nf) = (x.len(), q2.len(), flavors.len());
        let mut xf = vec![0.0; nx * nq * nf];
        for (ix, &xv) in x.iter().enumerate() {
            for (iq, &q2v) in q2.iter().enumerate() {
                for (ifl, &fl) in flavors.iter().enumerate() {
                    xf[(ix * nq + iq) * nf + ifl] = val(xv.ln(), q2v.ln(), fl);
                }
            }
        }
        SubGrid {
            x: x.to_vec(),
            q2: q2.to_vec(),
            flavors: flavors.to_vec(),
            xf,
        }
    }

    /// A local cubic Hermite with finite-difference derivatives is exact for
    /// data that is *linear* in each log coordinate (linear ⊂ cubic, and the
    /// FD slope of a linear function is exact). Pinning an analytic value at an
    /// off-knot point is an oracle independent of LHAPDF: it would fail if the
    /// coordinate were mistakenly linear-in-x (not ln x), if the x/Q² axes were
    /// transposed, or if the interval lookup were off by one.
    #[test]
    fn bilinear_in_log_is_reproduced_exactly() {
        let x = geomspace(1e-5, 1.0, 8);
        let q2 = geomspace(1.0, 1e6, 8);
        let flavors = vec![1, 2, 21];
        // x·f = a + b·ln x + c·ln Q², with a per-flavor offset.
        let val = |lx: f64, lq: f64, fl: i32| 3.0 + 0.5 * lx - 0.25 * lq + fl as f64;
        let interp = LogBicubic::build(vec![subgrid_from_fn(&x, &q2, &flavors, val)]);

        for &(xv, q2v) in &[
            (3.3e-4_f64, 55.0_f64),
            (0.11, 9.9e3),
            (7e-5, 2.0),
            (0.9, 8e5),
        ] {
            for &fl in &[1, 2, 21] {
                let got = interp.xfx_q2(fl, xv, q2v).unwrap();
                let want = val(xv.ln(), q2v.ln(), fl);
                assert!(
                    (got - want).abs() <= 1e-12 * want.abs().max(1.0),
                    "fl={fl} x={xv} Q²={q2v}: got {got} want {want}"
                );
            }
        }
    }

    /// The x-direction knot slopes are LHAPDF's `_ddx`: central inside the band,
    /// the one-sided difference across the interval at its edges. On data
    /// quadratic in `ln x` over log-uniform knots a central difference is the
    /// exact slope, so an interior cell reproduces the quadratic; the first cell
    /// is the Hermite cubic with the one-sided slope on its lower knot, written
    /// out here. Bilinear data cannot see this: every difference of a line is
    /// its slope.
    #[test]
    fn the_x_slopes_are_central_inside_and_one_sided_at_the_edge() {
        let x = geomspace(1e-5, 1.0, 8);
        let q2 = geomspace(1.0, 1e6, 4);
        let val = |lx: f64, _: f64, _: i32| 1.0 + 0.3 * lx + 0.07 * lx * lx;
        let interp = LogBicubic::build(vec![subgrid_from_fn(&x, &q2, &[1], val)]);
        let q2v = 55.0_f64;

        for &xv in &[3.3e-4_f64, 0.011, 0.05] {
            let got = interp.xfx_q2(1, xv, q2v).unwrap();
            let want = val(xv.ln(), 0.0, 1);
            assert!(
                (got - want).abs() <= 1e-12 * want.abs(),
                "interior x={xv}: got {got} want {want}"
            );
        }

        let u: Vec<f64> = x.iter().map(|v| v.ln()).collect();
        let h = u[1] - u[0];
        let (p0, p1) = (val(u[0], 0.0, 1), val(u[1], 0.0, 1));
        let m0 = (p1 - p0) / h;
        let m1 = (val(u[2], 0.0, 1) - p0) / (u[2] - u[0]);
        let xv = (u[0] + 0.3 * h).exp();
        let t = (xv.ln() - u[0]) / h;
        let want = (2.0 * t.powi(3) - 3.0 * t * t + 1.0) * p0
            + (t.powi(3) - 2.0 * t * t + t) * h * m0
            + (-2.0 * t.powi(3) + 3.0 * t * t) * p1
            + (t.powi(3) - t * t) * h * m1;
        let got = interp.xfx_q2(1, xv, q2v).unwrap();
        assert!(
            (got - want).abs() <= 1e-12 * want.abs(),
            "first cell: got {got} want {want}"
        );
        assert!(
            (got - val(xv.ln(), 0.0, 1)).abs() > 1e-6,
            "the one-sided edge slope is not observable on this fixture"
        );
    }

    /// The subgrid walk selects the first band whose `(x, Q²)` support contains
    /// the point; a seam value lands in the lower band ("first in-range").
    #[test]
    fn subgrid_walk_selects_first_in_range_band() {
        let x = geomspace(1e-4, 1.0, 6);
        // Two adjacent Q² bands sharing the seam at Q²=100.
        let q2_lo = geomspace(1.0, 100.0, 5);
        let q2_hi = geomspace(100.0, 1e6, 5);
        let flavors = vec![1, 21];
        // Constant-but-distinct value per band, so the selected band is legible.
        let lo = subgrid_from_fn(&x, &q2_lo, &flavors, |_, _, _| 1.0);
        let hi = subgrid_from_fn(&x, &q2_hi, &flavors, |_, _, _| 2.0);
        let interp = LogBicubic::build(vec![lo, hi]);

        // Interior of the lower band.
        assert!((interp.xfx_q2(1, 0.01_f64, 10.0).unwrap() - 1.0).abs() < 1e-12);
        // Interior of the upper band.
        assert!((interp.xfx_q2(1, 0.01_f64, 1e4).unwrap() - 2.0).abs() < 1e-12);
        // Exactly on the seam Q²=100: the lower band wins (first in-range).
        assert!((interp.xfx_q2(1, 0.01_f64, 100.0).unwrap() - 1.0).abs() < 1e-12);
    }

    /// The band each lane reads from is the one LHAPDF's ordered-member binary
    /// search over the bands' upper Q² edges selects, on both sides of every
    /// seam and at it, alone and on a lane pack whose lanes sit in different
    /// bands.
    #[test]
    fn the_band_walk_agrees_with_the_search_everywhere() {
        use crate::helas::eval::LaneField;
        use crate::helas::repr::lanewise::Lanewise;
        let x = geomspace(1e-4, 1.0, 6);
        let bands: Vec<SubGrid> = [(1.0, 100.0), (100.0, 1e4), (1e4, 1e6)]
            .iter()
            .enumerate()
            .map(|(i, &(lo, hi))| {
                let q2 = geomspace(lo, hi, 5);
                subgrid_from_fn(&x, &q2, &[1, 21], move |_, _, _| i as f64)
            })
            .collect();
        let interp = LogBicubic::build(bands);

        let search = |q2: f64| {
            let i = interp.bands.partition_point(|b| b.q2_max < q2);
            let b = interp.bands.get(i)?;
            (0.01 >= b.x_min && 0.01 <= b.x_max && q2 >= b.q2_min).then_some(i)
        };
        let q2s = [
            0.5,
            1.0,
            1.0000001,
            50.0,
            99.999999,
            100.0,
            100.00001,
            5e3,
            1e4,
            1e4 + 1.0,
            5e5,
            1e6,
            1e6 + 1.0,
            1e9,
        ];
        for &q2 in &q2s {
            let (band, found) = interp.select_band(0.01_f64, q2);
            assert_eq!(found.then_some(band), search(q2), "band differs at Q²={q2}");
        }
        for pack in q2s.windows(4) {
            let (band, found) = interp.select_band(
                LaneField::<4>::splat(0.01),
                LaneField::<4>::from_lanes(pack),
            );
            for (l, &q2) in pack.iter().enumerate() {
                let got = found.lane(l).then_some(band.lane(l));
                assert_eq!(got, search(q2), "lane {l}: band differs at Q²={q2}");
            }
        }
    }

    /// PDG 0 aliases the gluon 21, and an absent flavor evaluates to exactly 0.
    #[test]
    fn flavor_alias_and_absent_flavor() {
        let x = geomspace(1e-4, 1.0, 6);
        let q2 = geomspace(1.0, 1e6, 6);
        let flavors = vec![1, 21];
        let val = |lx: f64, lq: f64, fl: i32| 1.0 + 0.3 * lx - 0.1 * lq + 0.01 * fl as f64;
        let interp = LogBicubic::build(vec![subgrid_from_fn(&x, &q2, &flavors, val)]);

        let g21 = interp.xfx_q2(21, 0.01_f64, 100.0).unwrap();
        let g0 = interp.xfx_q2(0, 0.01_f64, 100.0).unwrap();
        assert_eq!(g21, g0, "PDG 0 must alias the gluon 21 bit-for-bit");

        // Charm (4) is not in the flavor list: exactly zero, no error.
        assert_eq!(interp.xfx_q2(4, 0.01_f64, 100.0).unwrap(), 0.0);
    }

    /// The all-flavor reading is the single-flavor one, flavor by flavor, and
    /// bit-for-bit: the luminosity sums go through `xfx_all` while every oracle
    /// goes through `xfx_q2`, so a difference between them would be a gate the
    /// production path is not under.
    #[test]
    fn all_flavor_and_single_flavor_readings_are_identical() {
        let x = geomspace(1e-5, 1.0, 12);
        let flavors = vec![-2, -1, 1, 2, 21, 22];
        let val = |lx: f64, lq: f64, fl: i32| (0.3 * lx - 0.11 * lq + 0.07 * fl as f64).exp();
        // One ordinary band and one degenerate (two-Q²-knot) band, so the
        // bilinear fallback is covered as well as the Hermite.
        for q2 in [geomspace(1.0, 1e6, 9), geomspace(1.0, 1e6, 2)] {
            let interp = LogBicubic::build(vec![subgrid_from_fn(&x, &q2, &flavors, val)]);
            let mut row = [0.0; FLAVOR_SLOTS];
            for &(xv, q2v) in &[
                (3.3e-4_f64, 55.0_f64),
                (0.11, 9.9e3),
                (7e-5, 1.0),
                (0.99, 9e5),
            ] {
                interp.xfx_all(xv, q2v, &mut row).unwrap();
                for &fl in &flavors {
                    let one = interp.xfx_q2(fl, xv, q2v).unwrap();
                    let all = row[flavor_slot(fl).unwrap()];
                    assert_eq!(
                        one.to_bits(),
                        all.to_bits(),
                        "fl={fl} x={xv} Q²={q2v}: xfx_q2 {one:e} vs xfx_all {all:e}"
                    );
                }
                // A flavor no band carries stays exactly zero in the row.
                assert_eq!(row[flavor_slot(5).unwrap()], 0.0);
            }
        }
    }

    /// The interpolator itself covers only the tabulated range: a point outside
    /// it is an error here, and it is [`super::super::extrap`] that turns such a
    /// point into a value.
    #[test]
    fn out_of_support_is_out_of_range_error() {
        let x = geomspace(1e-4, 1.0, 6);
        let q2 = geomspace(1.0, 1e6, 6);
        let interp = LogBicubic::build(vec![subgrid_from_fn(&x, &q2, &[1], |_, _, _| 1.0)]);
        assert!(interp.xfx_q2(1, 1e-6_f64, 100.0).is_err(), "x below XMin");
        assert!(interp.xfx_q2(1, 0.01_f64, 1e8).is_err(), "Q² above QMax");
        let mut row = [0.0; FLAVOR_SLOTS];
        assert!(interp.xfx_all(1e-6_f64, 100.0, &mut row).is_err());
    }

    /// `index_below` returns the interval whose low knot is `<= value`, clamped
    /// so `i+1` is always a valid knot.
    #[test]
    fn index_below_clamps_at_upper_edge() {
        let knots = [1.0, 2.0, 3.0, 4.0];
        let at = |v: f64| index_below::<f64>(v, &knots);
        assert_eq!(at(0.5), 0); // below first
        assert_eq!(at(1.0), 0); // on first knot
        assert_eq!(at(2.5), 1);
        assert_eq!(at(3.0), 2); // on interior knot
        assert_eq!(at(4.0), 2); // on last knot -> clamp to len-2
        assert_eq!(at(9.0), 2); // above last -> clamp
        assert_eq!(at(f64::NAN), 0);
    }

    /// The interior-knot count is LHAPDF's `indexbelow` (upper bound, held at
    /// the last interval, then one down, held at 0) on every knot, one ulp
    /// either side, between knots, outside them and at NaN, for two-knot and
    /// longer axes, alone and per lane.
    #[test]
    fn index_below_is_lhapdfs_indexbelow() {
        use crate::helas::eval::LaneField;
        use crate::helas::repr::lanewise::Lanewise;
        let indexbelow = |value: f64, knots: &[f64]| {
            let n = knots.len();
            let mut i = knots.partition_point(|&k| k <= value);
            if i == n {
                i -= 1;
            }
            i.saturating_sub(1)
        };
        for knots in [
            geomspace(1e-3, 1.0, 2),
            geomspace(1e-3, 1.0, 3),
            geomspace(1e-5, 1.0, 17),
        ] {
            let mut values = vec![0.0, 1e-9, 2.0, 1e9, f64::NAN, f64::INFINITY];
            for w in knots.windows(2) {
                values.push(0.5 * (w[0] + w[1]));
            }
            for &k in &knots {
                values.extend([k, k.next_down(), k.next_up()]);
            }
            for &v in &values {
                assert_eq!(
                    index_below::<f64>(v, &knots),
                    indexbelow(v, &knots),
                    "at {v}"
                );
            }
            for pack in values.as_chunks::<4>().0 {
                let i = index_below(LaneField::<4>::from_lanes(pack), &knots);
                for (l, &v) in pack.iter().enumerate() {
                    assert_eq!(i.lane(l), indexbelow(v, &knots), "lane {l} at {v}");
                }
            }
        }
    }
}
