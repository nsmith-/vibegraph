//! Per-lane index representation microbenchmark: `[u32; N]` against `[usize; N]`
//! on the two kernels a lane batch first needs one for, the VEGAS draw and the
//! PDF knot lookup, with the scalar `f64` code as the reference.
//!
//! - **VEGAS draw**: `u → floor_index(u·nbins, nbins − 1) → gather(lo, hi) → x, 1/p`
//!   over `D` dimensions of a 64-bin grid, the production `VEGAS_NBINS`.
//! - **PDF knot lookup**: the upper-bound search `partition_point(|k| k <= v)` over
//!   `NNPDF23_lo`-shaped knots (100 in x, 50 in Q²), clamped to an interval, then
//!   the interval's two knots in each direction and one coefficient gathered.
//!
//! Each index type runs with two gather strategies: a bounds check per lane
//! (`checked`), and one reduction proving every lane in range followed by
//! unchecked loads (`ranged`). The search runs as a branchless binary search
//! (one gather per halving) and as a compare-and-count over every knot.
//!
//! Every variant's output is asserted equal to the scalar reference before it is
//! timed, so a faster variant cannot be a wrong one.
//!
//! Run: `cargo bench -p vibegraph-lib --bench lane_index`, and again under
//! `RUSTFLAGS="-C target-cpu=x86-64-v3"` (use a separate `CARGO_TARGET_DIR`).

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use vibegraph::helas::eval::{LaneField, Lanes, SupportedLanes};

const NBINS: usize = 64;
const DIMS: usize = 8;
const POINTS: usize = 4096;
const NX: usize = 100;
const NQ: usize = 50;

/// A per-lane index: the two candidate representations behind one interface.
trait LaneIndex<const N: usize>: Copy {
    /// `min(x as usize, max)` per lane: the saturating truncation the scalar
    /// draw performs, so NaN and negatives give 0.
    fn floor_index(x: [f64; N], max: usize) -> Self;
    fn splat(i: usize) -> Self;
    fn add(self, k: usize) -> Self;
    fn mul_add(self, m: usize, o: Self) -> Self;
    fn select(m: [bool; N], a: Self, b: Self) -> Self;
    fn count_add(self, m: [bool; N]) -> Self;
    fn to_f64(self) -> [f64; N];
    fn max_lane(self) -> usize;
    fn lane(self, k: usize) -> usize;
    /// `clamp(self, 1, n − 1) − 1` per lane.
    fn clamp_sub1(self, n: usize) -> Self;
}

macro_rules! lane_index {
    ($t:ty) => {
        impl<const N: usize> LaneIndex<N> for [$t; N] {
            #[inline(always)]
            fn floor_index(x: [f64; N], max: usize) -> Self {
                std::array::from_fn(|k| (x[k] as $t).min(max as $t))
            }
            #[inline(always)]
            fn splat(i: usize) -> Self {
                [i as $t; N]
            }
            #[inline(always)]
            fn add(self, k: usize) -> Self {
                std::array::from_fn(|l| self[l] + k as $t)
            }
            #[inline(always)]
            fn mul_add(self, m: usize, o: Self) -> Self {
                std::array::from_fn(|l| self[l] * m as $t + o[l])
            }
            #[inline(always)]
            fn select(m: [bool; N], a: Self, b: Self) -> Self {
                std::array::from_fn(|l| if m[l] { a[l] } else { b[l] })
            }
            #[inline(always)]
            fn count_add(self, m: [bool; N]) -> Self {
                std::array::from_fn(|l| self[l] + <$t>::from(m[l]))
            }
            #[inline(always)]
            fn to_f64(self) -> [f64; N] {
                std::array::from_fn(|l| self[l] as f64)
            }
            #[inline(always)]
            fn max_lane(self) -> usize {
                self.into_iter().max().unwrap_or(0) as usize
            }
            #[inline(always)]
            fn lane(self, k: usize) -> usize {
                self[k] as usize
            }
            #[inline(always)]
            fn clamp_sub1(self, n: usize) -> Self {
                std::array::from_fn(|l| self[l].clamp(1, (n - 1) as $t) - 1)
            }
        }
    };
}

lane_index!(u32);
lane_index!(usize);

/// How a gather reads its table.
trait Gather {
    fn gather<const N: usize, I: LaneIndex<N>>(table: &[f64], i: I) -> [f64; N];
}

/// A bounds check per lane.
struct Checked;
impl Gather for Checked {
    #[inline(always)]
    fn gather<const N: usize, I: LaneIndex<N>>(table: &[f64], i: I) -> [f64; N] {
        std::array::from_fn(|k| table[i.lane(k)])
    }
}

/// One reduction proves every lane in range, then the loads are unchecked.
struct Ranged;
impl Gather for Ranged {
    #[inline(always)]
    fn gather<const N: usize, I: LaneIndex<N>>(table: &[f64], i: I) -> [f64; N] {
        assert!(i.max_lane() < table.len());
        // SAFETY: every lane's index is below `table.len()`, asserted above.
        std::array::from_fn(|k| unsafe { *table.get_unchecked(i.lane(k)) })
    }
}

#[inline(always)]
fn le_mask<const N: usize>(a: [f64; N], b: [f64; N]) -> [bool; N] {
    std::array::from_fn(|k| a[k] <= b[k])
}

/// One batch of `N` VEGAS draws: per dimension, the point's coordinate and the
/// running Jacobian, exactly as `VegasGrid::draw_into` computes them per point.
#[inline(always)]
fn draw_lanes<const N: usize, I: LaneIndex<N>, G: Gather>(
    u: &[[f64; N]],
    edges: &[Vec<f64>],
    x: &mut [[f64; N]],
) -> [f64; N]
where
    Lanes<N>: SupportedLanes<N>,
{
    let nb = LaneField::<N>::from_array([NBINS as f64; N]);
    let mut wgt = LaneField::<N>::from_array([1.0; N]);
    for ((ud, e), xd) in u.iter().zip(edges).zip(x.iter_mut()) {
        let pos = LaneField::from_array(*ud) * nb;
        let k = I::floor_index(pos.to_array(), NBINS - 1);
        let r = pos - LaneField::from_array(k.to_f64());
        let lo = LaneField::from_array(G::gather(e, k));
        let hi = LaneField::from_array(G::gather(e, k.add(1)));
        *xd = (lo + r * (hi - lo)).to_array();
        wgt = wgt * (nb * (hi - lo));
    }
    wgt.to_array()
}

/// The scalar draw, `VegasGrid::draw_into`'s arithmetic.
#[inline(always)]
fn draw_scalar(u: &[f64], edges: &[Vec<f64>], x: &mut [f64]) -> f64 {
    let mut wgt = 1.0_f64;
    for ((&ud, e), xd) in u.iter().zip(edges).zip(x.iter_mut()) {
        let pos = ud * NBINS as f64;
        let k = (pos as usize).min(NBINS - 1);
        let r = pos - k as f64;
        let (lo, hi) = (e[k], e[k + 1]);
        *xd = lo + r * (hi - lo);
        wgt *= NBINS as f64 * (hi - lo);
    }
    wgt
}

/// LHAPDF's `indexbelow`: the largest `i ≤ len − 2` with `knots[i] <= v`,
/// interval 0 below range, as `pdf::interp::index_below`.
#[inline(always)]
fn index_below_scalar(v: f64, knots: &[f64]) -> usize {
    let n = knots.len();
    let mut i = knots.partition_point(|&k| k <= v);
    if i == n {
        i -= 1;
    }
    i.saturating_sub(1)
}

/// How a lane search finds `partition_point(|k| k <= v)`.
trait Search {
    fn upper_bound<const N: usize, I: LaneIndex<N>, G: Gather>(v: [f64; N], knots: &[f64]) -> I;
}

/// Branchless binary search: a fixed number of halvings, one gather each.
struct Bisect;
impl Search for Bisect {
    #[inline(always)]
    fn upper_bound<const N: usize, I: LaneIndex<N>, G: Gather>(v: [f64; N], knots: &[f64]) -> I {
        let mut lo = I::splat(0);
        let mut n = knots.len();
        while n > 1 {
            let half = n / 2;
            let mid = lo.add(half);
            let go = le_mask(G::gather(knots, mid), v);
            lo = I::select(go, mid, lo);
            n -= half;
        }
        lo.count_add(le_mask(G::gather(knots, lo), v))
    }
}

/// Compare-and-count: every knot against every lane, no gather.
struct Count;
impl Search for Count {
    #[inline(always)]
    fn upper_bound<const N: usize, I: LaneIndex<N>, G: Gather>(v: [f64; N], knots: &[f64]) -> I {
        let mut c = I::splat(0);
        for &k in knots {
            c = c.count_add(le_mask([k; N], v));
        }
        c
    }
}

#[inline(always)]
fn index_below_lanes<const N: usize, I: LaneIndex<N>, G: Gather, S: Search>(
    v: [f64; N],
    knots: &[f64],
) -> I {
    let i: I = S::upper_bound::<N, I, G>(v, knots);
    // The scalar `if i == n { i -= 1 }` then `saturating_sub(1)`.
    i.clamp_sub1(knots.len())
}

struct PdfGrid {
    x: Vec<f64>,
    q2: Vec<f64>,
    coeff: Vec<f64>,
}

/// One PDF cell lookup: both searches, the interval's four knots and one
/// coefficient, folded into a bilinear value so nothing is dead.
#[inline(always)]
fn lookup_scalar(g: &PdfGrid, x: f64, q2: f64) -> f64 {
    let ix = index_below_scalar(x, &g.x);
    let iq = index_below_scalar(q2, &g.q2);
    let tx = (x - g.x[ix]) / (g.x[ix + 1] - g.x[ix]);
    let tq = (q2 - g.q2[iq]) / (g.q2[iq + 1] - g.q2[iq]);
    g.coeff[ix * NQ + iq] * (1.0 + tx * tq)
}

#[inline(always)]
fn lookup_lanes<const N: usize, I: LaneIndex<N>, G: Gather, S: Search>(
    g: &PdfGrid,
    x: [f64; N],
    q2: [f64; N],
) -> [f64; N]
where
    Lanes<N>: SupportedLanes<N>,
{
    let ix: I = index_below_lanes::<N, I, G, S>(x, &g.x);
    let iq: I = index_below_lanes::<N, I, G, S>(q2, &g.q2);
    let f = |a: [f64; N]| LaneField::<N>::from_array(a);
    let (x0, x1) = (f(G::gather(&g.x, ix)), f(G::gather(&g.x, ix.add(1))));
    let (q0, q1) = (f(G::gather(&g.q2, iq)), f(G::gather(&g.q2, iq.add(1))));
    let tx = (f(x) - x0) / (x1 - x0);
    let tq = (f(q2) - q0) / (q1 - q0);
    let c = f(G::gather(&g.coeff, ix.mul_add(NQ, iq)));
    (c * (f([1.0; N]) + tx * tq)).to_array()
}

fn geomspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    let (la, lb) = (a.ln(), b.ln());
    (0..n)
        .map(|i| (la + (lb - la) * i as f64 / (n - 1) as f64).exp())
        .collect()
}

/// A trained-looking grid: edges bunched toward each dimension's low end, by a
/// different power per dimension.
fn vegas_edges() -> Vec<Vec<f64>> {
    (0..DIMS)
        .map(|d| {
            let p = 1.0 + 0.4 * d as f64;
            (0..=NBINS)
                .map(|k| (k as f64 / NBINS as f64).powf(p))
                .collect()
        })
        .collect()
}

/// Deterministic, well-spread uniforms (a Weyl sequence per dimension).
fn uniforms() -> Vec<[f64; DIMS]> {
    let alpha: [f64; DIMS] = std::array::from_fn(|d| ((d as f64 + 2.0).sqrt()).fract());
    (0..POINTS)
        .map(|i| std::array::from_fn(|d| ((i as f64 + 0.5) * alpha[d]).fract()))
        .collect()
}

fn pdf_grid() -> PdfGrid {
    let x = geomspace(1e-9, 1.0, NX);
    let q2 = geomspace(1.0, 1e8, NQ);
    let coeff = (0..NX * NQ).map(|i| 1.0 + (i % 97) as f64 * 0.01).collect();
    PdfGrid { x, q2, coeff }
}

/// Probe points across the grid's interior, off-knot, as in `benches/pdf_xfx.rs`.
fn pdf_probes() -> Vec<(f64, f64)> {
    (0..POINTS)
        .map(|i| {
            let a = (i as f64 + 0.37) / POINTS as f64;
            let b = ((i * 7 + 3) % POINTS) as f64 / POINTS as f64;
            (
                1e-9_f64.powf(1.0 - a) * 0.5_f64.powf(a),
                10.0_f64.powf(0.3 + 7.0 * b),
            )
        })
        .collect()
}

/// `POINTS` uniforms packed per batch of `N` and per dimension.
fn pack_uniforms<const N: usize>(u: &[[f64; DIMS]]) -> Vec<[[f64; N]; DIMS]> {
    u.as_chunks::<N>()
        .0
        .iter()
        .map(|c| std::array::from_fn(|d| std::array::from_fn(|l| c[l][d])))
        .collect()
}

fn draw_variant<const N: usize, I: LaneIndex<N>, G: Gather>(
    c: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    packed: &[[[f64; N]; DIMS]],
    edges: &[Vec<f64>],
    want: &[(f64, [f64; DIMS])],
) where
    Lanes<N>: SupportedLanes<N>,
{
    let mut x = [[0.0; N]; DIMS];
    for (b, ub) in packed.iter().enumerate() {
        let w = draw_lanes::<N, I, G>(ub, edges, &mut x);
        for l in 0..N {
            let (ww, wx) = &want[b * N + l];
            assert_eq!(w[l].to_bits(), ww.to_bits(), "{name} 1/p");
            for d in 0..DIMS {
                assert_eq!(x[d][l].to_bits(), wx[d].to_bits(), "{name} x");
            }
        }
    }
    c.bench_function(BenchmarkId::new(name, N), |b| {
        b.iter(|| {
            let mut acc = 0.0;
            let mut x = [[0.0; N]; DIMS];
            for ub in packed {
                let w = draw_lanes::<N, I, G>(black_box(ub), edges, &mut x);
                acc += w[0] + x[DIMS - 1][N - 1];
            }
            black_box(acc)
        })
    });
}

fn lookup_variant<const N: usize, I: LaneIndex<N>, G: Gather, S: Search>(
    c: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    name: &str,
    g: &PdfGrid,
    probes: &[(f64, f64)],
    want: &[f64],
) where
    Lanes<N>: SupportedLanes<N>,
{
    let packed: Vec<([f64; N], [f64; N])> = probes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|c| {
            (
                std::array::from_fn(|l| c[l].0),
                std::array::from_fn(|l| c[l].1),
            )
        })
        .collect();
    for (b, (x, q)) in packed.iter().enumerate() {
        let got = lookup_lanes::<N, I, G, S>(g, *x, *q);
        for l in 0..N {
            assert_eq!(got[l].to_bits(), want[b * N + l].to_bits(), "{name}");
        }
    }
    c.bench_function(BenchmarkId::new(name, N), |b| {
        b.iter(|| {
            let mut acc = 0.0;
            for (x, q) in &packed {
                acc += lookup_lanes::<N, I, G, S>(g, black_box(*x), black_box(*q))[0];
            }
            black_box(acc)
        })
    });
}

fn draw_width<const N: usize>(
    c: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    u: &[[f64; DIMS]],
    edges: &[Vec<f64>],
    want: &[(f64, [f64; DIMS])],
) where
    Lanes<N>: SupportedLanes<N>,
{
    let packed = pack_uniforms::<N>(u);
    draw_variant::<N, [u32; N], Checked>(c, "u32-checked", &packed, edges, want);
    draw_variant::<N, [u32; N], Ranged>(c, "u32-ranged", &packed, edges, want);
    draw_variant::<N, [usize; N], Checked>(c, "usize-checked", &packed, edges, want);
    draw_variant::<N, [usize; N], Ranged>(c, "usize-ranged", &packed, edges, want);
}

fn lookup_width<const N: usize>(
    c: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
    g: &PdfGrid,
    probes: &[(f64, f64)],
    want: &[f64],
) where
    Lanes<N>: SupportedLanes<N>,
{
    lookup_variant::<N, [u32; N], Checked, Bisect>(c, "u32-checked-bisect", g, probes, want);
    lookup_variant::<N, [u32; N], Ranged, Bisect>(c, "u32-ranged-bisect", g, probes, want);
    lookup_variant::<N, [usize; N], Checked, Bisect>(c, "usize-checked-bisect", g, probes, want);
    lookup_variant::<N, [usize; N], Ranged, Bisect>(c, "usize-ranged-bisect", g, probes, want);
    lookup_variant::<N, [u32; N], Ranged, Count>(c, "u32-ranged-count", g, probes, want);
    lookup_variant::<N, [usize; N], Ranged, Count>(c, "usize-ranged-count", g, probes, want);
}

fn bench_draw(c: &mut Criterion) {
    let edges = vegas_edges();
    let u = uniforms();
    let want: Vec<(f64, [f64; DIMS])> = u
        .iter()
        .map(|p| {
            let mut x = [0.0; DIMS];
            let w = draw_scalar(p, &edges, &mut x);
            (w, x)
        })
        .collect();
    let mut g = c.benchmark_group("vegas_draw_4096pts_8dims");
    g.bench_function(BenchmarkId::new("scalar", 1), |b| {
        b.iter(|| {
            let mut acc = 0.0;
            let mut x = [0.0; DIMS];
            for p in &u {
                acc += draw_scalar(black_box(p), &edges, &mut x) + x[DIMS - 1];
            }
            black_box(acc)
        })
    });
    draw_width::<4>(&mut g, &u, &edges, &want);
    draw_width::<8>(&mut g, &u, &edges, &want);
    g.finish();
}

fn bench_lookup(c: &mut Criterion) {
    let grid = pdf_grid();
    let probes = pdf_probes();
    let want: Vec<f64> = probes
        .iter()
        .map(|&(x, q)| lookup_scalar(&grid, x, q))
        .collect();
    let mut g = c.benchmark_group("pdf_lookup_4096pts");
    g.bench_function(BenchmarkId::new("scalar", 1), |b| {
        b.iter(|| {
            let mut acc = 0.0;
            for &(x, q) in &probes {
                acc += lookup_scalar(&grid, black_box(x), black_box(q));
            }
            black_box(acc)
        })
    });
    lookup_width::<4>(&mut g, &grid, &probes, &want);
    lookup_width::<8>(&mut g, &grid, &probes, &want);
    g.finish();
}

criterion_group!(benches, bench_draw, bench_lookup);
criterion_main!(benches);
