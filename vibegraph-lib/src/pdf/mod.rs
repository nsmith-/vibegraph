//! LHAPDF6 grid access: parsed set metadata, per-member subgrids, PDG flavor
//! indexing, and log-bicubic `x·f(x, Q²)` interpolation.
//!
//! Interpolation lives behind the [`interp`] seam ([`interp::Bicubic2D`]); the
//! backend that matches LHAPDF6 (and hence MadGraph) is [`interp::LogBicubic`].
//! Points past the tabulated range go to the [`extrap`] seam
//! ([`extrap::Extrapolate2D`]), whose LHAPDF-matching backend is
//! [`extrap::Continuation`] — the split, and which one a point takes, is
//! LHAPDF's own (`GridPDF::_xfxQ2`).
//!
//! A set also carries the strong coupling it was fitted at ([`alphas::GridAlphaS`]),
//! which is the coupling a run reading these densities has to use.
//!
//! # Reading a point
//!
//! [`PdfMember::xfx_all`] is the form a luminosity sum wants: one `(x, Q²)`,
//! every flavor, into a [`FlavorRow`] indexed by [`flavor_slot`]. A hadronic
//! phase-space point has exactly two distinct evaluation points — one per beam —
//! however many subprocesses are summed over it, so the guards, the band
//! selection, the two logarithms and the two knot searches happen twice per
//! point rather than once per (subprocess, beam, ordering).
//! [`PdfMember::xfx_q2`] reads one flavor and is the oracle and test form; the
//! two agree bit for bit. The all-flavor reading holds the flavors in a
//! vector at one point; a lane pack of points reads its points one at a time.

pub mod alphas;
pub(crate) mod extrap;
pub mod grid;
pub(crate) mod interp;
#[cfg(test)]
mod lane_tests;
pub mod select;
#[cfg(all(test, feature = "extended-validation"))]
mod table_oracle;

use std::path::{Path, PathBuf};

use crate::artifact::FileDigest;
use crate::ufo::identity::digest_bytes;

use extrap::{Continuation, Extrapolate2D, PdfPointError};
use grid::{AlphaSInfo, GridError, SetInfo, SubGrid};
use interp::{merge, on_lanes, Bicubic2D, LogBicubic};

use crate::helas::repr::lanewise::Mask;
use crate::helas::repr::Real;

/// LHAPDF's flavor alias: PDG code 0 means the gluon (21) in `.dat` flavor lists.
pub(crate) fn normalize_flavor_pdg(pdg: i32) -> i32 {
    if pdg == 0 {
        21
    } else {
        pdg
    }
}

/// Slots a [`FlavorRow`] carries. Fourteen are used — the six quarks, their
/// antiquarks, the gluon and the photon, which is every code an `lhagrid1`
/// flavor list holds; the array is rounded up to a power of two.
pub const FLAVOR_SLOTS: usize = 16;

/// Every tabulated flavor's `x·f` at one `(x, Q²)`, indexed by [`flavor_slot`].
/// A slot the member does not carry holds exactly zero.
pub(crate) type FlavorRow<F = f64> = [F; FLAVOR_SLOTS];

/// The slot PDG code `pdg` occupies in a [`FlavorRow`] (0 aliases the gluon 21),
/// or `None` for a code no parton density is tabulated for.
///
/// This is a dense renumbering of the PDG codes, not a position in any
/// particular member's flavor list: it is the same for every set, so a consumer
/// can resolve its own beam flavors to slots once at setup and index the rows
/// directly from then on.
#[inline]
pub(crate) fn flavor_slot(pdg: i32) -> Option<usize> {
    match normalize_flavor_pdg(pdg) {
        p @ -6..=-1 => Some((p + 6) as usize),
        p @ 1..=6 => Some((p + 5) as usize),
        21 => Some(12),
        22 => Some(13),
        _ => None,
    }
}

impl SubGrid {
    /// Position of `pdg` within this subgrid's flavor list (0 aliases to 21).
    pub fn flavor_index(&self, pdg: i32) -> Option<usize> {
        let pdg = normalize_flavor_pdg(pdg);
        self.flavors.iter().position(|&f| f == pdg)
    }
}

/// Read `path` once, returning its text for a parser and the SHA-256 of the
/// same bytes, so that what is recorded of a file is what was parsed from it.
fn read_hashed(path: &Path) -> Result<(String, FileDigest), GridError> {
    let io = |source| GridError::Io {
        path: path.display().to_string(),
        source,
    };
    let bytes = std::fs::read(path).map_err(io)?;
    let sha256 = digest_bytes(&bytes);
    let text = String::from_utf8(bytes)
        .map_err(|e| io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((text, FileDigest { name, sha256 }))
}

/// A loaded LHAPDF6 PDF set: `.info` metadata plus the directory members are
/// loaded from.
#[derive(Debug)]
pub struct PdfSet {
    pub info: SetInfo,
    dir: PathBuf,
    name: String,
    /// The `.info` file as it was parsed.
    info_file: FileDigest,
}

impl SetInfo {
    /// `SetIndex`, the LHAPDF id of member 0, if the `.info` gives one.
    pub fn set_index(&self) -> Option<i64> {
        self.set_index
    }

    /// `NumMembers`.
    pub fn num_members(&self) -> u32 {
        self.num_members
    }
}

impl PdfSet {
    /// Load a PDF set's `.info` metadata from `<dir>/<name>.info`. Individual
    /// members are loaded lazily via [`PdfSet::member`].
    pub fn load(dir: &Path, name: &str) -> Result<Self, GridError> {
        let info_path = dir.join(format!("{name}.info"));
        let (text, info_file) = read_hashed(&info_path)?;
        let info = grid::parse_info(&text, &info_path.display().to_string())?;
        tracing::info!("PDF set {name} ({} members)", info.num_members);
        tracing::debug!(
            x_min = info.x_min,
            x_max = info.x_max,
            q_min = info.q_min,
            q_max = info.q_max,
            order_qcd = info.order_qcd,
            flavors = info.flavors.len(),
            "PDF grid range"
        );
        Ok(PdfSet {
            info,
            dir: dir.to_path_buf(),
            name: name.to_owned(),
            info_file,
        })
    }

    /// The set's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The directory the set was loaded from.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The `.info` file's name and the SHA-256 of the bytes parsed from it.
    pub fn info_file(&self) -> &FileDigest {
        &self.info_file
    }

    /// Load member `id`'s subgrids from `<dir>/<name>_{id:04}.dat`, with the
    /// member's own metadata: its header laid over the set's `.info`, as
    /// LHAPDF cascades them, for its strong coupling and its positivity clamp.
    pub fn member(&self, id: u32) -> Result<PdfMember, GridError> {
        if id >= self.info.num_members {
            return Err(GridError::MemberOutOfRange {
                set: self.name.clone(),
                member: id,
                num_members: self.info.num_members,
            });
        }
        let dat_path = self.dir.join(format!("{}_{id:04}.dat", self.name));
        let (text, file) = read_hashed(&dat_path)?;
        let shown = dat_path.display().to_string();
        let (header, subgrids) = grid::parse_member(&text, &shown)?;
        let meta = grid::member_meta(&self.info, &header, &shown)?;
        tracing::info!("PDF member {id} of {} loaded", self.name);
        tracing::debug!(
            subgrids = subgrids.len(),
            knots = subgrids
                .iter()
                .map(|g| g.x.len() * g.q2.len())
                .sum::<usize>(),
            force_positive = meta.force_positive,
            "PDF interpolation setup"
        );
        let mut member =
            PdfMember::from_subgrids(subgrids).with_force_positive(meta.force_positive);
        member.file = Some(file);
        member.alpha_s = Some(meta.alpha_s);
        Ok(member)
    }
}

/// One PDF member: its log-bicubic interpolator, which holds the parsed
/// subgrids (in file order) it reads, and the continuation that reads points
/// past the grid.
#[derive(Debug)]
pub struct PdfMember {
    interp: LogBicubic,
    extrap: Continuation,
    force_positive: i32,
    /// The `.dat` file the member was parsed from, if it came from one.
    file: Option<FileDigest>,
    /// The member's own `AlphaS_*` metadata; `None` for a member built in
    /// memory.
    alpha_s: Option<AlphaSInfo>,
}

impl PdfMember {
    /// Build a member directly from parsed subgrids. Mainly useful for tests
    /// with in-memory grids. Carries no positivity clamp (`ForcePositive: 0`);
    /// use [`PdfMember::with_force_positive`] to set one.
    pub fn from_subgrids(subgrids: Vec<SubGrid>) -> Self {
        PdfMember {
            interp: LogBicubic::build(subgrids),
            extrap: Continuation,
            force_positive: 0,
            file: None,
            alpha_s: None,
        }
    }

    /// The strong coupling this member was fitted at: its header's `AlphaS_*`
    /// entries over the set's `.info`. `None` for a member built in memory.
    pub fn alpha_s_info(&self) -> Option<&AlphaSInfo> {
        self.alpha_s.as_ref()
    }

    /// The `ForcePositive` level applied to every value this member hands
    /// out.
    pub fn force_positive(&self) -> i32 {
        self.force_positive
    }

    /// The `.dat` file's name and the SHA-256 of the bytes parsed from it;
    /// `None` for a member built in memory.
    pub fn file(&self) -> Option<&FileDigest> {
        self.file.as_ref()
    }

    /// The parsed subgrids, in file order, rebuilt from the member's own knots.
    pub fn subgrids(&self) -> Vec<SubGrid> {
        self.interp.subgrids()
    }

    /// Set the `ForcePositive` level (`0`, `1` or `2`) applied to every value
    /// this member hands out.
    pub fn with_force_positive(mut self, level: i32) -> Self {
        self.force_positive = level;
        self
    }

    /// `x·f(x, Q²)` for PDG code `pdg` (0 aliases the gluon 21).
    ///
    /// Inside the tabulated range this is the LHAPDF-matching log-bicubic
    /// interpolation; outside it, the LHAPDF-matching continuation. The split is
    /// `GridPDF::_xfxQ2`'s, and so is the guard in front of it: a point that is
    /// not a point (`x` at or below zero, a negative `Q²`, either non-finite) is
    /// refused, as is an `x` above the grid's last knot, which is the one
    /// direction the continuation does not extend into. An absent flavor
    /// returns exactly zero before either branch runs, matching
    /// `PDF::xfxQ2`'s own ordering ahead of the positivity clamp, which is
    /// applied last, on the way out.
    ///
    pub fn try_xfx_q2(&self, pdg: i32, x: f64, q2: f64) -> Result<f64, PdfPointError> {
        self.try_xfx_q2_lanes(pdg, x, q2)
    }

    /// [`PdfMember::try_xfx_q2`] over any scalar: at `f64` it is that reading,
    /// and on a lane pack each lane is the `f64` reading of its own point, bit
    /// for bit. A pack with a refused lane reports the lowest such lane's
    /// refusal: the one a loop over the pack's points in lane order stops at.
    pub fn try_xfx_q2_lanes<F: Real>(&self, pdg: i32, x: F, q2: F) -> Result<F, PdfPointError> {
        self.pack_xfx_q2(pdg, x, q2).map_err(|e| {
            self.first_lane_error(e, x, q2, |m, x, q2| m.pack_xfx_q2(pdg, x, q2).map(drop))
        })
    }

    fn pack_xfx_q2<F: Real>(&self, pdg: i32, x: F, q2: F) -> Result<F, PdfPointError> {
        refuse_unphysical(x, q2)?;
        if !self.interp.has_flavor(pdg) {
            return Ok(F::zero());
        }
        let e = self.interp.edges();
        let inside = extrap::in_grid_range(&e, x, q2);
        let mut value = F::zero();
        if inside.any() {
            let v = self.interp.xfx_q2(
                pdg,
                on_lanes(inside, x, e.x_min),
                on_lanes(inside, q2, e.q2_min),
            )?;
            value = merge(inside, v, value);
        }
        let outside = !inside;
        if outside.any() {
            let (x, q2) = continuation_point(&e, outside, x, q2);
            let v = self.extrap.xfx_q2(&self.interp, pdg, x, q2)?;
            value = merge(outside, v, value);
        }
        Ok(force_positive_clamp(self.force_positive, value))
    }

    /// Like [`PdfMember::try_xfx_q2`] but panics on a point with no reading.
    pub fn xfx_q2(&self, pdg: i32, x: f64, q2: f64) -> f64 {
        self.try_xfx_q2(pdg, x, q2)
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// Every tabulated flavor's `x·f` at one `(x, Q²)`, written into `out` by [`flavor_slot`] — the same numbers [`PdfMember::try_xfx_q2`]
    /// returns one at a time, bit for bit, with the guards, band selection,
    /// logarithms and knot searches done once for all of them.
    ///
    /// A slot no band carries stays exactly zero and is not clamped, matching
    /// `PDF::xfxQ2`'s absent-flavor return ahead of its positivity switch.
    /// Outside the tabulated range the continuation reads the grid's edge
    /// points for every flavor at once, and continues each present flavor from
    /// its own edge values.
    pub(crate) fn try_xfx_all(
        &self,
        x: f64,
        q2: f64,
        out: &mut FlavorRow,
    ) -> Result<(), PdfPointError> {
        self.try_xfx_all_lanes(x, q2, out)
    }

    /// [`PdfMember::try_xfx_all`] over any scalar: at `f64` it is that reading,
    /// and a lane pack reads its points one at a time, in lane order, so each
    /// lane is that reading bit for bit, and a pack with a refused lane reports
    /// the lowest such lane's refusal.
    pub(crate) fn try_xfx_all_lanes<F: Real>(
        &self,
        x: F,
        q2: F,
        out: &mut FlavorRow<F>,
    ) -> Result<(), PdfPointError> {
        if F::LANES == 1 {
            let mut row = [0.0; FLAVOR_SLOTS];
            self.point_xfx_all(x.lane(0), q2.lane(0), &mut row)?;
            for (o, &v) in out.iter_mut().zip(&row) {
                *o = F::splat(v);
            }
            return Ok(());
        }
        assert!(F::LANES <= MAX_LANES, "a pack of {} lanes", F::LANES);
        let mut rows = [[0.0; FLAVOR_SLOTS]; MAX_LANES];
        for (l, row) in rows.iter_mut().enumerate().take(F::LANES) {
            self.point_xfx_all(x.lane(l), q2.lane(l), row)?;
        }
        for (slot, o) in out.iter_mut().enumerate() {
            let lanes: [f64; MAX_LANES] = std::array::from_fn(|l| rows[l][slot]);
            *o = F::from_lanes(&lanes[..F::LANES]);
        }
        Ok(())
    }

    fn point_xfx_all(&self, x: f64, q2: f64, out: &mut FlavorRow) -> Result<(), PdfPointError> {
        refuse_unphysical(x, q2)?;
        let e = self.interp.edges();
        if extrap::in_grid_range(&e, x, q2) {
            self.interp.xfx_row(x, q2, out)?;
        } else {
            self.extrap.xfx_row(&self.interp, x, q2, out)?;
        }
        if self.force_positive != 0 {
            for &(slot, _) in self.interp.present_flavors() {
                out[slot as usize] = force_positive_clamp(self.force_positive, out[slot as usize]);
            }
        }
        Ok(())
    }

    /// Like [`PdfMember::try_xfx_all`] but panics on a point with no reading.
    pub fn xfx_all(&self, x: f64, q2: f64, out: &mut FlavorRow) {
        self.try_xfx_all(x, q2, out)
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// The refusal a loop over the pack's points in lane order stops at: the
    /// lowest lane whose own `f64` reading is refused. A pack refuses as soon as
    /// any lane does, possibly with a higher lane's reason first, so the reason
    /// is re-read lane by lane. A one-lane pack's own refusal is that lane's.
    #[cold]
    fn first_lane_error<F: Real>(
        &self,
        pack: PdfPointError,
        x: F,
        q2: F,
        read: impl FnMut(&Self, f64, f64) -> Result<(), PdfPointError>,
    ) -> PdfPointError {
        if F::LANES == 1 {
            return pack;
        }
        let mut read = read;
        (0..F::LANES)
            .find_map(|l| read(self, x.lane(l), q2.lane(l)).err())
            .unwrap_or(pack)
    }
}

/// The widest lane pack an all-flavor reading takes.
const MAX_LANES: usize = 8;

/// Refuse a pack with a lane that is not a point: `x` at or below zero, a
/// negative `Q²`, or either non-finite. The comparisons are written so a NaN
/// is refused.
#[inline]
fn refuse_unphysical<F: Real>(x: F, q2: F) -> Result<(), PdfPointError> {
    let point =
        x.gt_mask(F::splat(0.0)) & x.finite_mask() & q2.ge_mask(F::splat(0.0)) & q2.finite_mask();
    if point.all() {
        return Ok(());
    }
    let lane = (0..F::LANES).find(|&l| !point.lane(l)).unwrap_or(0);
    Err(PdfPointError::Unphysical {
        x: x.lane(lane),
        q2: q2.lane(lane),
    })
}

/// The pack the continuation reads: `outside`'s lanes at their own point, the
/// others at a point below the x floor and on the Q² floor, which the
/// continuation covers and the caller discards.
#[inline]
fn continuation_point<F: Real>(e: &interp::GridEdges, outside: F::Mask, x: F, q2: F) -> (F, F) {
    (
        on_lanes(outside, x, 0.5 * e.x_min),
        on_lanes(outside, q2, e.q2_min),
    )
}

/// LHAPDF's `PDF::xfxQ2` positivity switch (`src/PDF.cc`), applied after
/// interpolation/continuation and after the absent-flavor zero, so it never
/// touches either of those. Level `2`'s floor is not `f64::max`: that
/// returns the non-NaN operand and would silently clamp a NaN, where LHAPDF's
/// `if (xfx < 1e-10)` is false for NaN and passes it through unchanged.
fn force_positive_clamp<F: Real>(level: i32, value: F) -> F {
    match level {
        0 => value,
        1 => F::select(value.lt_mask(F::splat(0.0)), F::splat(0.0), value),
        2 => F::select(value.lt_mask(F::splat(1e-10)), F::splat(1e-10), value),
        other => panic!(
            "unreachable ForcePositive level {other}: the parser refuses anything outside 0..=2"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use grid::SubGrid;

    fn sample_subgrid() -> SubGrid {
        SubGrid {
            x: vec![0.1, 0.5],
            q2: vec![10.0, 100.0],
            flavors: vec![-1, 1, 21, 22],
            xf: vec![0.0; 2 * 2 * 4],
        }
    }

    /// Mirrors LHAPDF's `PDF::xfxQ2` switch (`src/PDF.cc`): level 0 touches
    /// nothing, level 1 floors only negatives, level 2 floors below `1e-10`
    /// (including a value straddling it), and NaN passes through unchanged at
    /// every level (`if (xfx < floor)` is false for NaN).
    #[test]
    fn force_positive_clamp_matches_lhapdfs_switch() {
        assert_eq!(force_positive_clamp(0, 0.5), 0.5);
        assert_eq!(force_positive_clamp(0, -0.5), -0.5);
        assert!(force_positive_clamp(0, f64::NAN).is_nan());

        assert_eq!(force_positive_clamp(1, -0.5), 0.0);
        assert_eq!(force_positive_clamp(1, 0.5), 0.5);
        assert!(force_positive_clamp(1, f64::NAN).is_nan());

        assert_eq!(force_positive_clamp(2, 9.4e-11), 1e-10);
        assert_eq!(force_positive_clamp(2, 1.34e-10), 1.34e-10);
        assert!(force_positive_clamp(2, f64::NAN).is_nan());
    }

    /// `PDF.cc`'s `if (!hasFlavor(id2)) return 0.0;` runs ahead of the clamp:
    /// a level-2 member must return exactly zero for a flavor its subgrids do
    /// not carry, in range and out of it, never the `1e-10` floor. The
    /// all-flavor reading has to make the same distinction, since it clamps a
    /// whole row at once.
    #[test]
    fn an_absent_flavour_is_zero_and_not_the_floor() {
        let member = PdfMember::from_subgrids(vec![sample_subgrid()]).with_force_positive(2);
        let in_range: f64 = member.xfx_q2(5, 0.2, 50.0);
        assert_eq!(in_range, 0.0);
        let out_of_range: f64 = member.xfx_q2(5, 0.2, 1000.0);
        assert_eq!(out_of_range, 0.0);

        let mut row = [0.0; FLAVOR_SLOTS];
        member.xfx_all(0.2, 50.0, &mut row);
        assert_eq!(row[flavor_slot(5).unwrap()], 0.0);
        assert_eq!(row[flavor_slot(1).unwrap()], 1e-10);
    }

    /// The all-flavor row is the single-flavor reading flavor by flavor, bit for
    /// bit, on both sides of the grid boundary and with the positivity clamp on:
    /// the cross section reads rows while every oracle reads single flavors, so
    /// a difference between the two would be an ungated production path.
    #[test]
    fn a_flavor_row_is_the_single_flavor_readings() {
        let n = 8;
        let geom = |a: f64, b: f64| -> Vec<f64> {
            let (la, lb) = (a.ln(), b.ln());
            (0..n)
                .map(|i| (la + (lb - la) * i as f64 / (n - 1) as f64).exp())
                .collect()
        };
        let x = geom(1e-5, 1.0);
        let q2 = geom(1.0, 1e6);
        let flavors = vec![-2, -1, 1, 2, 21, 22];
        let mut xf = vec![0.0; n * n * flavors.len()];
        for (ix, &xv) in x.iter().enumerate() {
            for (iq, &q2v) in q2.iter().enumerate() {
                for (ifl, &fl) in flavors.iter().enumerate() {
                    xf[(ix * n + iq) * flavors.len() + ifl] =
                        (0.4 * xv.ln() - 0.13 * q2v.ln() + 0.05 * fl as f64).exp();
                }
            }
        }
        let member = PdfMember::from_subgrids(vec![SubGrid {
            x,
            q2,
            flavors: flavors.clone(),
            xf,
        }])
        .with_force_positive(2);

        let mut row = [0.0; FLAVOR_SLOTS];
        // In the grid, below its x floor, above its Q² ceiling, and below its
        // Q² floor — every branch the reading can take.
        for &(xv, q2v) in &[(0.011, 55.0), (1e-7, 55.0), (0.011, 1e9), (0.011, 0.1)] {
            member.xfx_all(xv, q2v, &mut row);
            for &fl in &flavors {
                let one = member.xfx_q2(fl, xv, q2v);
                let all = row[flavor_slot(fl).unwrap()];
                assert_eq!(
                    one.to_bits(),
                    all.to_bits(),
                    "fl={fl} x={xv} Q²={q2v}: xfx_q2 {one:e} vs row {all:e}"
                );
            }
        }
    }

    /// A point with no reading refuses through both entry points alike.
    #[test]
    fn a_row_is_refused_where_a_single_reading_is() {
        let member = PdfMember::from_subgrids(vec![sample_subgrid()]);
        let mut row = [0.0; FLAVOR_SLOTS];
        assert!(member.try_xfx_all(f64::NAN, 50.0, &mut row).is_err());
        assert!(member.try_xfx_all(-0.1, 50.0, &mut row).is_err());
        assert!(member.try_xfx_all(0.2, -1.0, &mut row).is_err());
        // Above the last x knot the continuation has nothing to continue into,
        // for a whole row exactly as for one flavor.
        assert!(member.try_xfx_all(2.0, 50.0, &mut row).is_err());
        assert!(member.try_xfx_q2(1, 2.0, 50.0).is_err());
    }

    #[test]
    fn gluon_zero_aliases_to_21() {
        assert_eq!(normalize_flavor_pdg(0), 21);
        assert_eq!(normalize_flavor_pdg(21), 21);
        assert_eq!(normalize_flavor_pdg(-1), -1);
    }

    /// The slot map is a bijection on the codes a density is tabulated for, the
    /// gluon alias included — a collision would silently make two flavors read
    /// each other's luminosity.
    #[test]
    fn flavor_slots_are_distinct_and_alias_the_gluon() {
        let codes: Vec<i32> = (-6..=-1).chain(1..=6).chain([21, 22]).collect();
        let mut seen = std::collections::BTreeSet::new();
        for &pdg in &codes {
            let slot = flavor_slot(pdg).unwrap_or_else(|| panic!("no slot for {pdg}"));
            assert!(slot < FLAVOR_SLOTS);
            assert!(seen.insert(slot), "slot {slot} claimed twice, at {pdg}");
        }
        assert_eq!(flavor_slot(0), flavor_slot(21));
        assert_eq!(flavor_slot(23), None);
    }

    #[test]
    fn flavor_index_resolves_gluon_alias() {
        let sg = sample_subgrid();
        assert_eq!(sg.flavor_index(21), Some(2));
        assert_eq!(sg.flavor_index(0), Some(2));
        assert_eq!(sg.flavor_index(22), Some(3));
        assert_eq!(sg.flavor_index(5), None);
    }

    #[test]
    fn load_missing_set_is_io_error() {
        let dir = std::env::temp_dir().join("vibegraph_pdf_test_missing_set");
        let err = PdfSet::load(&dir, "NoSuchSet").unwrap_err();
        assert!(matches!(err, GridError::Io { .. }), "{err:?}");
    }

    /// The digests a loaded set carries are the SHA-256 of the files' bytes as
    /// they are on disk, and a byte that changes no parsed value still
    /// changes the member's digest.
    #[test]
    fn a_loaded_set_records_the_digest_of_the_bytes_it_parsed() {
        let dir = tempfile::tempdir().unwrap();
        let info = "SetDesc: \"test\"\nSetIndex: 900000\nFormat: lhagrid1\nNumMembers: 1\n\
Particle: 2212\nFlavors: [21]\nOrderQCD: 0\nErrorType: none\nXMin: 0.01\nXMax: 1\nQMin: 1\n\
QMax: 100\nAlphaS_MZ: 0.118\nAlphaS_OrderQCD: 0\nAlphaS_Type: ipol\nAlphaS_Qs: [1.0]\n\
AlphaS_Vals: [0.5]\nAlphaS_Lambda4: 0.3\nAlphaS_Lambda5: 0.2\n";
        let dat = "PdfType: central\nFormat: lhagrid1\n---\n0.01 1\n1 100\n21\n1\n2\n3\n4\n---\n";
        std::fs::write(dir.path().join("T.info"), info).unwrap();
        std::fs::write(dir.path().join("T_0000.dat"), dat).unwrap();

        let set = PdfSet::load(dir.path(), "T").unwrap();
        assert_eq!(set.info_file().name, "T.info");
        assert_eq!(set.info_file().sha256, digest_bytes(info.as_bytes()));
        assert_eq!(set.info.set_index(), Some(900000));
        let member = set.member(0).unwrap();
        let file = member.file().unwrap();
        assert_eq!(file.name, "T_0000.dat");
        assert_eq!(file.sha256, digest_bytes(dat.as_bytes()));

        let commented = format!("# a comment\n{dat}");
        std::fs::write(dir.path().join("T_0000.dat"), &commented).unwrap();
        let again = set.member(0).unwrap();
        assert_eq!(again.subgrids(), member.subgrids());
        assert_eq!(
            again.file().unwrap().sha256,
            digest_bytes(commented.as_bytes())
        );
        assert!(PdfMember::from_subgrids(member.subgrids().to_vec())
            .file()
            .is_none());
    }

    /// `PdfSet::member` lays each member's own header over the set's `.info`:
    /// a member that overrides `AlphaS_MZ`, `AlphaS_Vals` and `ForcePositive`
    /// reads its own coupling and clamp level, and the set's other member
    /// keeps the set's.
    #[test]
    fn a_member_reads_its_own_coupling_and_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let info = "SetDesc: \"test\"\nSetIndex: 900000\nFormat: lhagrid1\nNumMembers: 2\n\
Particle: 2212\nFlavors: [21]\nOrderQCD: 0\nErrorType: hessian\nXMin: 0.01\nXMax: 1\nQMin: 1\n\
QMax: 100\nAlphaS_MZ: 0.118\nAlphaS_OrderQCD: 0\nAlphaS_Type: ipol\nAlphaS_Qs: [1.0, 2.0, 3.0]\n\
AlphaS_Vals: [0.5, 0.4, 0.3]\nAlphaS_Lambda4: 0.3\nAlphaS_Lambda5: 0.2\n";
        let grid = "---\n0.01 1\n1 100\n21\n-1\n2\n3\n4\n---\n";
        std::fs::write(dir.path().join("M.info"), info).unwrap();
        std::fs::write(
            dir.path().join("M_0000.dat"),
            format!("PdfType: central\nFormat: lhagrid1\n{grid}"),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("M_0001.dat"),
            format!(
                "AlphaS_Vals: [0.6, 0.45, 0.35]\nAlphaS_MZ: 0.120\nPdfType: central\n\
                 Format: lhagrid1\nForcePositive: 2\n{grid}"
            ),
        )
        .unwrap();
        let set = PdfSet::load(dir.path(), "M").unwrap();
        let central = set.member(0).unwrap();
        let varied = set.member(1).unwrap();
        assert_eq!(central.alpha_s_info().unwrap().mz, 0.118);
        assert_eq!(central.force_positive(), 0);
        assert_eq!(varied.alpha_s_info().unwrap().mz, 0.120);
        assert_eq!(varied.alpha_s_info().unwrap().vals, [0.6, 0.45, 0.35]);
        assert_eq!(varied.force_positive(), 2);
        let set_alpha = super::alphas::GridAlphaS::from_info(&set.info.alpha_s).unwrap();
        let own_alpha =
            super::alphas::GridAlphaS::from_info(varied.alpha_s_info().unwrap()).unwrap();
        assert_eq!(set_alpha.eval(1.0), 0.5);
        assert_eq!(own_alpha.eval(1.0), 0.6);
    }

    #[test]
    fn member_out_of_range_is_typed_error() {
        let dir = std::env::temp_dir().join(format!("vibegraph_pdf_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let info_path = dir.join("Tiny.info");
        std::fs::write(
            &info_path,
            "SetDesc: \"test\"\nFormat: lhagrid1\nNumMembers: 1\nParticle: 2212\n\
Flavors: [21]\nOrderQCD: 0\nErrorType: none\nXMin: 0.01\nXMax: 1\nQMin: 1\nQMax: 100\n\
AlphaS_MZ: 0.118\nAlphaS_OrderQCD: 0\nAlphaS_Type: ipol\nAlphaS_Qs: [1.0]\n\
AlphaS_Vals: [0.5]\nAlphaS_Lambda4: 0.3\nAlphaS_Lambda5: 0.2\n",
        )
        .unwrap();

        let set = PdfSet::load(&dir, "Tiny").expect("info should parse");
        let err = set.member(5).unwrap_err();
        assert!(matches!(err, GridError::MemberOutOfRange { .. }), "{err:?}");

        std::fs::remove_dir_all(&dir).ok();
    }
}
