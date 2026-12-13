//! Lane readings against the `f64` reading, per lane, and the all-flavor
//! reading against the single-flavor one.
//!
//! The member is three bands sharing one x axis: a low band without charm or
//! the photon, a two-knot (bilinear) band, and a high band. Its densities
//! include a negative flavor and one too small to measure a gradient from, so
//! the continuation's linear form, its log-linear form and the gradient floor
//! all occur. The points cover every knot of every band and one ulp either
//! side, the seams, a log-uniform sweep, every quadrant past the grid and its
//! edges, and `Q² = 0`; they are read in order, so most packs share a band, and
//! shuffled, so most do not, with every point in every lane position.

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::grid::SubGrid;
use super::*;
use crate::helas::eval::{LaneField, Lanes, SupportedLanes};
use crate::helas::repr::lanewise::Lanewise;
use crate::lane_close::assert_rel_scaled;

/// A single-flavor lane reading against the `f64` reading, relative to the
/// point's largest flavor value: the vector `ln x` and `ln Q²` place the lane in
/// its cell. Largest difference measured: 3.4e-13. A wrong knot, flavor slot or
/// lane differs at order one. The all-flavor lane reading takes each point's
/// `f64` reading and is compared bit for bit.
const LANES_REL: f64 = 1e-11;

fn geomspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    let (la, lb) = (a.ln(), b.ln());
    (0..n)
        .map(|i| (la + (lb - la) * i as f64 / (n - 1) as f64).exp())
        .collect()
}

const X_KNOTS: (f64, f64, usize) = (1e-5, 1.0, 13);
const SEAMS: [f64; 2] = [4.0, 20.0];
const Q2_MIN: f64 = 1.0;
const Q2_MAX: f64 = 1e8;

/// `x·f` of flavor `fl` at `(ln x, ln Q²)`: positive and large for most
/// flavors, negative for the anti-up, and below the gradient floor for the
/// strange.
fn density(lx: f64, lq: f64, fl: i32) -> f64 {
    let shape = (0.35 * lx - 0.04 * lq + 0.02 * f64::from(fl)).exp() * (1.0 - lx.exp()).powi(3);
    match fl {
        -2 => -1e-3 * shape,
        3 => 1e-7 * shape,
        _ => shape * (1.0 + 0.1 * (lq * 0.7 + lx).sin()),
    }
}

fn band(q2: Vec<f64>, flavors: &[i32]) -> SubGrid {
    let x = geomspace(X_KNOTS.0, X_KNOTS.1, X_KNOTS.2);
    let (nq, nf) = (q2.len(), flavors.len());
    let mut xf = vec![0.0; x.len() * nq * nf];
    for (ix, &xv) in x.iter().enumerate() {
        for (iq, &q2v) in q2.iter().enumerate() {
            for (ifl, &fl) in flavors.iter().enumerate() {
                xf[(ix * nq + iq) * nf + ifl] = density(xv.ln(), q2v.ln(), fl);
            }
        }
    }
    SubGrid {
        x,
        q2,
        flavors: flavors.to_vec(),
        xf,
    }
}

fn member(force_positive: i32) -> PdfMember {
    let light = [-2, -1, 1, 2, 3, 21];
    let full = [-4, -2, -1, 1, 2, 3, 4, 21, 22];
    PdfMember::from_subgrids(vec![
        band(geomspace(Q2_MIN, SEAMS[0], 6), &light),
        band(vec![SEAMS[0], SEAMS[1]], &full),
        band(geomspace(SEAMS[1], Q2_MAX, 11), &full),
    ])
    .with_force_positive(force_positive)
}

/// Every point a reading is defined at, in a fixed order.
fn points() -> Vec<(f64, f64)> {
    let xs = geomspace(X_KNOTS.0, X_KNOTS.1, X_KNOTS.2);
    let mut q2s = geomspace(Q2_MIN, SEAMS[0], 6);
    q2s.extend(geomspace(SEAMS[1], Q2_MAX, 11));
    let mut pts = Vec::new();
    let near = |v: f64| [v, v.next_down(), v.next_up()];
    for &x in &xs {
        for &q2 in &q2s {
            for x in near(x) {
                pts.push((x, q2));
            }
            pts.push((x, q2.next_down()));
            pts.push((x, q2.next_up()));
        }
    }
    for x in [3e-5, 0.02, 0.4] {
        for seam in SEAMS {
            pts.extend(near(seam).map(|q2| (x, q2)));
        }
    }
    let mut rng = ChaCha8Rng::seed_from_u64(0x9DF_1A7E);
    for _ in 0..300 {
        let lx = rng.random_range(X_KNOTS.0.ln()..0.0);
        let lq = rng.random_range(Q2_MIN.ln()..Q2_MAX.ln());
        pts.push((lx.exp(), lq.exp()));
    }
    let x_min = X_KNOTS.0;
    let below_x = [1e-8, 3e-6, x_min.next_down()];
    let in_x = [x_min, 2e-4, 0.3, 1.0];
    let above_q2 = [Q2_MAX.next_up(), 3e8, 1e12];
    let below_q2 = [0.0, 1e-6, 0.3, Q2_MIN.next_down()];
    let in_q2 = [Q2_MIN, 2.5, 50.0, 1e6, Q2_MAX];
    for &x in &below_x {
        for &q2 in in_q2.iter().chain(&above_q2).chain(&below_q2) {
            pts.push((x, q2));
        }
    }
    for &x in &in_x {
        for &q2 in above_q2.iter().chain(&below_q2) {
            pts.push((x, q2));
        }
    }
    // One ulp above the last x knot is a refusal, which `refused` covers.
    pts.retain(|&(x, _)| x <= X_KNOTS.1);
    pts
}

/// Points no reading is defined at, each with its refusal.
fn refused() -> Vec<(f64, f64)> {
    vec![
        (1.5, 50.0),
        (1.0f64.next_up(), 1e9),
        (0.0, 50.0),
        (-0.2, 50.0),
        (f64::NAN, 50.0),
        (0.1, f64::NAN),
        (f64::INFINITY, 50.0),
        (0.1, f64::INFINITY),
        (0.1, -1.0),
    ]
}

const PDGS: [i32; 9] = [0, 21, -2, 1, 3, 4, -4, 22, 5];

/// Every point in every lane position, in packs taken from `pts` in order.
fn packs<const N: usize>(pts: &[(f64, f64)]) -> Vec<[(f64, f64); N]> {
    let mut out = Vec::new();
    for offset in 0..N {
        let rotated: Vec<_> = pts
            .iter()
            .cycle()
            .skip(offset)
            .take(pts.len() + N)
            .collect();
        for chunk in rotated.as_chunks::<N>().0 {
            out.push(chunk.map(|p| *p));
        }
    }
    out
}

fn split<const N: usize>(pack: &[(f64, f64); N]) -> (LaneField<N>, LaneField<N>)
where
    Lanes<N>: SupportedLanes<N>,
{
    (
        LaneField::<N>::from_lanes(&pack.map(|p| p.0)),
        LaneField::<N>::from_lanes(&pack.map(|p| p.1)),
    )
}

fn lane_readings_are_the_f64_readings<const N: usize>()
where
    Lanes<N>: SupportedLanes<N>,
{
    let mut shuffled = points();
    shuffled.shuffle(&mut ChaCha8Rng::seed_from_u64(N as u64));
    for level in [0, 1, 2] {
        let m = member(level);
        for pts in [points(), shuffled.clone()] {
            for pack in packs::<N>(&pts) {
                let (x, q2) = split(&pack);
                let mut row = [LaneField::<N>::splat(0.0); FLAVOR_SLOTS];
                m.try_xfx_all_lanes(x, q2, &mut row).unwrap();
                for (l, &(xl, q2l)) in pack.iter().enumerate() {
                    let mut want = [0.0; FLAVOR_SLOTS];
                    m.try_xfx_all(xl, q2l, &mut want).unwrap();
                    for (slot, (&got, &want)) in row.iter().zip(&want).enumerate() {
                        assert_eq!(
                            got.lane(l).to_bits(),
                            want.to_bits(),
                            "level {level}, slot {slot}, lane {l} at ({xl:e}, {q2l:e}): \
                             {:e} vs {want:e}",
                            got.lane(l)
                        );
                    }
                }
                for pdg in PDGS {
                    // A flavor's value is compared on the scale of the point's
                    // largest one: at the grid's x = 1 edge the scalar reads an
                    // exact zero that the lane misses by an ulp of that scale.
                    let got = m.try_xfx_q2_lanes(pdg, x, q2).unwrap();
                    for (l, &(xl, q2l)) in pack.iter().enumerate() {
                        let want = m.try_xfx_q2(pdg, xl, q2l).unwrap();
                        let mut all = [0.0; FLAVOR_SLOTS];
                        m.try_xfx_all(xl, q2l, &mut all).unwrap();
                        let scale = all.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
                        assert_rel_scaled(
                            got.lane(l),
                            want,
                            LANES_REL,
                            scale,
                            format_args!("level {level}, pdg {pdg}, lane {l} at ({xl:e}, {q2l:e})"),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn lane_readings_are_the_f64_readings_at_4_lanes() {
    lane_readings_are_the_f64_readings::<4>();
}

#[test]
fn lane_readings_are_the_f64_readings_at_8_lanes() {
    lane_readings_are_the_f64_readings::<8>();
}

/// The all-flavor reading is the single-flavor reading, slot by slot and bit
/// for bit, at every point of the fixture and every positivity level: inside
/// each band (the two-knot one included), at every knot and one ulp either
/// side, at the seams, and in every continuation quadrant. The single-flavor
/// reading locates the point, reads its knots and continues past the grid one
/// flavor at a time, so this pins the all-flavor reading's shared geometry, its
/// vector knot loads and its shared edge readings against that. A slot no band
/// carries is `+0.0`; a slot one band lacks is the band's exact zero there.
///
/// Blind to anything the two readings share: the knot layout, `locate`, and
/// the per-slot arithmetic, which the LHAPDF probes and the table oracle pin.
#[test]
fn the_all_flavor_reading_is_the_single_flavor_reading_bit_for_bit() {
    let all_pdgs = [-6, -5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 6, 21, 22];
    for level in [0, 1, 2] {
        let m = member(level);
        for &(x, q2) in &points() {
            let mut row = [f64::NAN; FLAVOR_SLOTS];
            m.try_xfx_all(x, q2, &mut row).unwrap();
            for pdg in all_pdgs {
                let slot = flavor_slot(pdg).unwrap();
                let one = m.try_xfx_q2(pdg, x, q2).unwrap();
                assert_eq!(
                    row[slot].to_bits(),
                    one.to_bits(),
                    "level {level}, pdg {pdg} at ({x:e}, {q2:e}): row {:e}, single {one:e}",
                    row[slot]
                );
            }
            for slot in [14, 15] {
                assert_eq!(
                    row[slot].to_bits(),
                    0,
                    "padding slot {slot} at ({x:e}, {q2:e})"
                );
            }
        }
    }
}

/// The fixture reaches what the lane tests claim it does: every band, every
/// continuation quadrant, both continuation forms, the gradient floor, and a
/// flavor one band lacks.
#[test]
fn the_lane_fixture_reaches_every_branch() {
    let m = member(0);
    let e = m.interp.edges();
    let pts = points();
    let in_grid = |&(x, q2): &(f64, f64)| extrap::in_grid_range(&e, x, q2);
    for (lo, hi) in [(Q2_MIN, SEAMS[0]), (SEAMS[0], SEAMS[1]), (SEAMS[1], Q2_MAX)] {
        assert!(
            pts.iter()
                .any(|&(x, q2)| in_grid(&(x, q2)) && q2 > lo && q2 < hi),
            "no point inside the band ({lo}, {hi})"
        );
    }
    let below_x = |p: &&(f64, f64)| p.0 < e.x_min;
    let quadrants = [
        pts.iter()
            .filter(below_x)
            .any(|p| p.1 >= e.q2_min && p.1 <= e.q2_max),
        pts.iter().any(|p| p.0 >= e.x_min && p.1 > e.q2_max),
        pts.iter().filter(below_x).any(|p| p.1 > e.q2_max),
        pts.iter().filter(below_x).any(|p| p.1 < e.q2_min),
        pts.iter().any(|p| p.0 >= e.x_min && p.1 < e.q2_min),
        pts.iter().any(|p| p.1 == 0.0),
    ];
    assert!(quadrants.iter().all(|&q| q), "{quadrants:?}");
    // The negative anti-up continues linearly, the gluon log-linearly, and the
    // strange is below the gradient floor at the Q² floor.
    assert!(m.xfx_q2(-2, 0.01, Q2_MIN) < 0.0);
    assert!(m.xfx_q2(21, X_KNOTS.0, 50.0) > 1e-3);
    assert!(m.xfx_q2(3, 0.01, Q2_MIN).abs() < 1e-5);
    // Charm is carried above the first seam and not below it.
    assert_eq!(m.xfx_q2(4, 0.01, 2.0), 0.0);
    assert_ne!(m.xfx_q2(4, 0.01, 50.0), 0.0);
}

/// A pack refuses as a loop over its points in lane order does: with the
/// refusal of its lowest refused lane, whatever the refusals above it.
fn a_pack_refuses_as_its_lowest_refused_lane<const N: usize>()
where
    Lanes<N>: SupportedLanes<N>,
{
    let m = member(2);
    let ok = points();
    let bad = refused();
    for (i, &first) in bad.iter().enumerate() {
        for pos in 0..N {
            let mut pack: [(f64, f64); N] = std::array::from_fn(|l| ok[(7 * l + i) % ok.len()]);
            pack[pos] = first;
            if pos + 1 < N {
                pack[N - 1] = bad[(i + 1) % bad.len()];
            }
            let (x, q2) = split(&pack);
            let want = format!("{:?}", m.try_xfx_q2(1, first.0, first.1).unwrap_err());
            let got = m.try_xfx_q2_lanes(1, x, q2).unwrap_err();
            assert_eq!(format!("{got:?}"), want, "refusal {i} in lane {pos}");
            let mut row = [LaneField::<N>::splat(0.0); FLAVOR_SLOTS];
            let got = m.try_xfx_all_lanes(x, q2, &mut row).unwrap_err();
            let mut one = [0.0; FLAVOR_SLOTS];
            let want = format!(
                "{:?}",
                m.try_xfx_all(first.0, first.1, &mut one).unwrap_err()
            );
            assert_eq!(format!("{got:?}"), want, "row refusal {i} in lane {pos}");
        }
    }
}

#[test]
fn a_pack_refuses_as_its_lowest_refused_lane_at_4_lanes() {
    a_pack_refuses_as_its_lowest_refused_lane::<4>();
}

#[test]
fn a_pack_refuses_as_its_lowest_refused_lane_at_8_lanes() {
    a_pack_refuses_as_its_lowest_refused_lane::<8>();
}
