//! [`ProtonIntegrand`]'s evaluation of a window of lane packs: consecutive
//! packs of `N` points of one channel, each point the scalar
//! [`ProtonIntegrand::value_in_channel`] at that point bit for bit.
//!
//! Where the scales read no integration configuration (a constant or a
//! closed-form prescription), a window runs in two stages. The first takes
//! each pack through the outer map, the channel draw, the flux, the frames and
//! the cuts. The second regroups the points that passed, in point order, into
//! packs of passing points only, and takes those through the scales, `αs`, the
//! parton densities, the luminosities, the matrix element and the channel
//! weight, so a point the cuts reject costs no density or amplitude
//! evaluation. Where the scale is clustered in a configuration drawn per point,
//! each pack is drawn on the lanes and each point's shape (the whole sum over
//! groups) is the scalar one, evaluated lane by lane. A group whose matrix
//! element has marked lines or pairing weights, or whose amplitude takes the
//! reference path, is evaluated lane by lane through the scalar copy inside
//! the pack.
//!
//! A first-stage lane that drops out (below the incoming threshold, degenerate
//! momenta) keeps flowing through the frames and cuts with a live lane's
//! kinematics in its place, so the pack's arithmetic stays finite, and its
//! result is discarded. A second-stage pack holds passing points only, so it
//! needs no such stand-in: only its padding, a copy of its lane 0, is
//! discarded. Every side effect (the census, a kept fault, the configuration
//! split) is applied for the window's live points only, in point order, as
//! their scalar evaluations one after another would.

use super::*;

use crate::hadronic::{components, enhancement_weights, vetoed_of, LaneSubprocess};
use crate::helas::eval::{LaneField, LaneSlots, Lanes, SupportedLanes};
use crate::phasespace::ScaledChannelSource;

/// [`ProtonIntegrand`]'s channels, rebuilt at another scalar field: the same
/// maps from the same diagrams, in the scalar combiner's channel order.
pub(super) struct ProtonChannels<'i, 'a, 'm> {
    pub(super) integrand: &'i ProtonIntegrand<'a>,
    pub(super) model: &'m EvaluatedModel,
}

impl ScaledChannelSource for ProtonChannels<'_, '_, '_> {
    fn channels<F: Real>(&self) -> Vec<Box<dyn ScaledChannel<F>>> {
        let integ = self.integrand;
        let bounds = UnionBounds(&integ.filters);
        let sqrt_s_had: F = cast(integ.beams.sqrt_s());
        integ
            .channel_ids
            .iter()
            .map(|id| {
                let g = &integ.groups.groups()[id.group];
                let d = channel_diagrams(g.diagrams(), self.model)[id.channel];
                let channel = integ.maps.channel(d, self.model, sqrt_s_had, &bounds);
                let channel = if integ.bound_transfer {
                    channel
                } else {
                    channel.without_transfer_bound()
                };
                Box::new(channel) as Box<dyn ScaledChannel<F>>
            })
            .collect()
    }
}

/// One thread's lane state, per width: built on the thread's first lane group
/// at that width.
#[derive(Default)]
pub(super) struct LaneScratches<'a> {
    two: RefCell<Option<LaneScratch<'a, 2>>>,
    four: RefCell<Option<LaneScratch<'a, 4>>>,
    eight: RefCell<Option<LaneScratch<'a, 8>>>,
}

impl<'a> LaneSlots for LaneScratches<'a> {
    type Slot<const N: usize>
        = RefCell<Option<LaneScratch<'a, N>>>
    where
        Lanes<N>: SupportedLanes<N>;

    fn slot2(&self) -> &Self::Slot<2> {
        &self.two
    }

    fn slot4(&self) -> &Self::Slot<4> {
        &self.four
    }

    fn slot8(&self) -> &Self::Slot<8> {
        &self.eight
    }
}

type Bits<const N: usize> = <LaneField<N> as Lanewise>::Bits<u64>;

/// One thread's buffers for a lane group at width `N`.
pub(super) struct LaneScratch<'a, const N: usize>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// This thread's lane copies of the integrand's amplitudes, per group.
    subs: Vec<LaneSubprocess<'a, N>>,
    grid: Vec<LaneField<N>>,
    cm: Vec<LorentzVector<LaneField<N>>>,
    lab: Vec<LorentzVector<LaneField<N>>>,
    exchanged: Vec<LorentzVector<LaneField<N>>>,
    scale_in: Vec<[LaneField<N>; 4]>,
    /// Per cut filter, its `[direct, mirrored]` pairing words.
    words: Vec<[Bits<N>; 2]>,
    /// Per group, each lane's term.
    terms: Vec<[f64; N]>,
    /// Per group, whether its matrix element was evaluated on the pack.
    evaluated: Vec<bool>,
    /// Per group and lane (group-major), a lane-by-lane group's configuration
    /// weights, kept for the split.
    fills: Vec<Vec<f64>>,
    /// Per group, the pack's `AMP2` off its evaluation, kept for the split.
    amp2: Vec<Vec<LaneField<N>>>,
    /// Per lane, its point's configuration split, held until its value is known.
    parts: [Vec<f64>; N],
    written: [bool; N],
    scalar_cm: Vec<V>,
    scalar_out: Vec<V>,
    scalar_scale_u: Vec<f64>,
    /// A gathered pack's channel draw, for its channel weight.
    sampled: Vec<LorentzVector<LaneField<N>>>,
    sampled_sqrt_shat: LaneField<N>,
    /// Per point of the window, in point order: its first-stage outcome.
    outcome: Vec<Outcome>,
    passing: Passing,
}

impl<'a, const N: usize> LaneScratch<'a, N>
where
    Lanes<N>: SupportedLanes<N>,
{
    fn new(integ: &ProtonIntegrand<'a>) -> Self {
        let n_groups = integ.groups.groups().len();
        let widest = integ
            .groups
            .groups()
            .iter()
            .map(|g| g.evaluator().n_configs())
            .max()
            .unwrap_or(0);
        LaneScratch {
            subs: integ.subs.iter().map(SubprocessProto::bind_lanes).collect(),
            grid: Vec::new(),
            cm: Vec::new(),
            lab: Vec::new(),
            exchanged: Vec::new(),
            scale_in: Vec::new(),
            words: vec![[Bits::<N>::splat(0); 2]; integ.filters.len()],
            terms: vec![[0.0; N]; n_groups],
            evaluated: vec![false; n_groups],
            fills: vec![vec![0.0; widest]; n_groups * N],
            amp2: integ
                .groups
                .groups()
                .iter()
                .map(|g| vec![LaneField::splat(0.0); g.evaluator().n_configs()])
                .collect(),
            parts: std::array::from_fn(|_| Vec::new()),
            written: [false; N],
            scalar_cm: Vec::new(),
            scalar_out: Vec::new(),
            scalar_scale_u: Vec::new(),
            sampled: Vec::new(),
            sampled_sqrt_shat: LaneField::splat(0.0),
            outcome: Vec::new(),
            passing: Passing::default(),
        }
    }
}

/// Lane `k` of `p`.
fn vector_lane<const N: usize>(p: &LorentzVector<LaneField<N>>, k: usize) -> V
where
    Lanes<N>: SupportedLanes<N>,
{
    LorentzVector::new(
        p.e().lane(k),
        p.px().lane(k),
        p.py().lane(k),
        p.pz().lane(k),
    )
}

/// `x` where `keep`, lane `from`'s value elsewhere.
fn fill<F: Real>(keep: F::Mask, x: F, from: usize) -> F {
    F::select(keep, x, F::splat(x.lane(from)))
}

/// `p` where `keep`, lane `from`'s momentum elsewhere.
fn fill_vector<F: Real>(keep: F::Mask, p: &LorentzVector<F>, from: usize) -> LorentzVector<F> {
    LorentzVector::new(
        fill(keep, p.e(), from),
        fill(keep, p.px(), from),
        fill(keep, p.py(), from),
        fill(keep, p.pz(), from),
    )
}

/// The first of lanes `0..live` set in `m`.
fn first_lane<M: Mask>(m: M, live: usize) -> Option<usize> {
    (0..live).find(|&k| m.lane(k))
}

/// Where a window's points and shares sit in the arrays it is handed: pack
/// `p`'s coordinates are rows `p·point..p·point + n` of `u`, where `n` is the
/// integrand's own point dimension, and its shares rows
/// `p·share + at..p·share + at + count` of `shares`, `count` the integrand's
/// share count.
#[derive(Clone, Copy)]
pub(crate) struct WindowLayout {
    pub(crate) point: usize,
    pub(crate) share: usize,
    pub(crate) at: usize,
}

/// What became of a window's point in the first stage.
#[derive(Clone, Copy)]
enum Outcome {
    /// Below the incoming threshold, or cut.
    Rejected,
    /// Outgoing momenta no frame can be built for.
    Degenerate,
    /// Passed the cuts: its index among the window's passing points.
    Passed(usize),
}

/// A window's passing points, one entry each in point order, with the
/// first stage's results the second reads: scalars, so the second stage can
/// regroup them into packs of passing points only.
#[derive(Default)]
struct Passing {
    /// Per point: its index in the window.
    point: Vec<usize>,
    /// Per point: `x1, x2, √ŝ`, the map's Jacobian and the inverse flux.
    outer: Vec<[f64; 5]>,
    /// Per point, its external momenta in the partonic and the lab frame,
    /// `n` each.
    cm: Vec<V>,
    lab: Vec<V>,
    /// Per point, every cut filter's `[direct, mirrored]` pairing words.
    words: Vec<[u64; 2]>,
    /// Per point: its shape.
    shape: Vec<f64>,
    /// Per point: its configuration split, held until its value is known.
    parts: Vec<Vec<f64>>,
    written: Vec<bool>,
}

impl Passing {
    fn clear(&mut self) {
        self.point.clear();
        self.outer.clear();
        self.cm.clear();
        self.lab.clear();
        self.words.clear();
        self.shape.clear();
        self.written.clear();
    }
}

impl<'a> ProtonIntegrand<'a> {
    /// The integration's lane width.
    pub(crate) fn lane_width(&self) -> LaneWidth {
        self.lane_width
    }

    /// [`value_in_channel`](Self::value_in_channel) at the `live` points of a
    /// window of packs, `out.len()` of them, laid out as `layout` says
    /// (`shares: None`), or
    /// [`value_in_channel_shared`](Self::value_in_channel_shared) with each
    /// point's split added into its column of `shares`.
    ///
    /// Where the scales draw no configuration, the window runs in two stages.
    /// The first takes each pack through the map, the channel draw, the flux,
    /// the frames and the cuts; the second regroups the points that passed,
    /// in point order, into packs of passing points only, and takes those
    /// through the scales, `αs`, the parton densities, the matrix element and
    /// the channel weight. Every lane of a second-stage pack carries its own
    /// passing kinematics except the last pack's padding, a copy of its lane 0.
    /// The census and the configuration split are then applied in point
    /// order; a fault can only arise in the second stage, whose packs are in
    /// point order.
    ///
    /// # Panics
    ///
    /// If the integrand was not set to evaluate `N` points at a time
    /// ([`set_lane_width`](Self::set_lane_width)).
    pub(crate) fn value_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        layout: WindowLayout,
        live: usize,
        mut shares: Option<&mut [[f64; N]]>,
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let combiner = self
            .lane_combiner
            .at::<N>()
            .unwrap_or_else(|| panic!("the integrand evaluates no lane group of {N} points"));
        let grid_ndim = self.channel_grid_ndim();
        let n = grid_ndim + self.scale_draw_ndim();
        assert!(
            layout.point >= n && u.len() >= (out.len() - 1) * layout.point + n,
            "a point is {grid_ndim} map coordinates and {} scale-draw uniforms",
            self.scale_draw_ndim()
        );
        let sc = self.scratch();
        let mut slot = <Lanes<N> as SupportedLanes<N>>::slot(&sc.lanes).borrow_mut();
        let ls = slot.get_or_insert_with(|| LaneScratch::new(self));
        let shared = shares.is_some();
        for o in out.iter_mut() {
            *o = [0.0; N];
        }

        if self.scales.draws_configuration() {
            for (p, out) in out.iter_mut().enumerate() {
                let pack_live = live.saturating_sub(p * N).min(N);
                let pu = &u[p * layout.point..p * layout.point + n];
                let shape = self.gathered_pack(sc, ls, combiner, channel, pu, pack_live, shared);
                self.weigh_pack(ls, combiner, channel, pack_live, &shape, out);
                if let Some(shares) = shares.as_deref_mut() {
                    let at = p * layout.share + layout.at;
                    for k in 0..pack_live {
                        ShareSplit::finish_saved(ls.written[k], &ls.parts[k], out[k], |s, v| {
                            shares[at + s][k] += v;
                        });
                        ls.written[k] = false;
                    }
                }
            }
            return;
        }

        // The first stage, pack by pack.
        ls.outcome.clear();
        ls.passing.clear();
        for p in 0..out.len() {
            let pack_live = live.saturating_sub(p * N).min(N);
            let pu = &u[p * layout.point..p * layout.point + grid_ndim];
            self.cut_pack(ls, combiner, channel, pu, pack_live, p * N);
        }

        // The second stage, on packs of passing points.
        let passed = ls.passing.point.len();
        ls.passing.shape.resize(passed, 0.0);
        ls.passing.written.resize(passed, false);
        if ls.passing.parts.len() < passed {
            ls.passing.parts.resize_with(passed, Vec::new);
        }
        for first in (0..passed).step_by(N) {
            let pack_live = (passed - first).min(N);
            let weight = self.passing_pack(sc, ls, combiner, channel, first, pack_live, shared);
            for k in 0..pack_live {
                let i = first + k;
                let shape = ls.passing.shape[i];
                if shape != 0.0 {
                    let point = ls.passing.point[i];
                    out[point / N][point % N] = shape * weight.lane(k);
                }
            }
        }

        // The census and the split, in point order.
        for (point, &outcome) in ls.outcome.iter().enumerate() {
            match outcome {
                Outcome::Rejected => sc.census.rejected(),
                Outcome::Degenerate => {
                    sc.census.degenerate();
                    sc.census.rejected();
                }
                Outcome::Passed(i) => {
                    debug_assert_eq!(
                        ls.passing.point[i], point,
                        "the census replay read another point's shape"
                    );
                    sc.census.passed(ls.passing.shape[i]);
                }
            }
        }
        if let Some(shares) = shares {
            let Passing {
                point,
                parts,
                written,
                ..
            } = &mut ls.passing;
            for i in 0..passed {
                let (p, k) = (point[i] / N, point[i] % N);
                let at = p * layout.share + layout.at;
                ShareSplit::finish_saved(written[i], &parts[i], out[p][k], |s, v| {
                    shares[at + s][k] += v;
                });
                written[i] = false;
            }
        }
    }

    /// The shape of each of a pack's `live` points, the scalar
    /// [`shape`](Self::shape) at each in lane order (the scales draw a
    /// configuration per point), each split held in `ls` when `shared`.
    #[allow(clippy::too_many_arguments)]
    fn gathered_pack<const N: usize>(
        &self,
        sc: &ProtonScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        combiner: &ScaledMultiChannel<LaneField<N>>,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        shared: bool,
    ) -> [f64; N]
    where
        Lanes<N>: SupportedLanes<N>,
    {
        let grid_ndim = self.channel_grid_ndim();
        ls.grid.clear();
        ls.grid
            .extend(u[..grid_ndim].iter().map(|c| LaneField::from_lanes(c)));
        let m = self.map_point::<LaneField<N>>(&ls.grid);
        let point = combiner.draw_in_channel_at(channel, m.sqrt_shat, &ls.grid[OUTER_NDIM..]);
        let mut shape = [0.0; N];
        for (k, s) in shape.iter_mut().enumerate().take(live) {
            let m_k = OuterPoint {
                x1: m.x1.lane(k),
                x2: m.x2.lane(k),
                sqrt_shat: m.sqrt_shat.lane(k),
                jac: m.jac.lane(k),
            };
            ls.scalar_out.clear();
            ls.scalar_out
                .extend(point.momenta.iter().map(|p| vector_lane(p, k)));
            ls.scalar_scale_u.clear();
            ls.scalar_scale_u
                .extend(u[grid_ndim..].iter().map(|c| c[k]));
            if shared {
                sc.shares.begin();
            }
            *s = self.shape(sc, &m_k, &ls.scalar_out, channel, &ls.scalar_scale_u);
            if shared {
                ls.written[k] = sc.shares.suspend(&mut ls.parts[k]);
            }
        }
        ls.sampled.clear();
        ls.sampled.extend(point.momenta);
        ls.sampled_sqrt_shat = m.sqrt_shat;
        shape
    }

    /// `out[k] = shape[k]·g(x_k)` on each of a gathered pack's lanes that
    /// carries a shape, the channel weight formed on the pack with a carrying
    /// lane's kinematics in the others' place.
    fn weigh_pack<const N: usize>(
        &self,
        ls: &LaneScratch<'a, N>,
        combiner: &ScaledMultiChannel<LaneField<N>>,
        channel: usize,
        live: usize,
        shape: &[f64; N],
        out: &mut [f64; N],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let carries =
            <<LaneField<N> as Lanewise>::Mask as Mask>::from_lanes(&std::array::from_fn::<
                bool,
                N,
                _,
            >(|k| {
                k < live && shape[k] != 0.0
            }));
        let Some(f) = first_lane(carries, live) else {
            return;
        };
        let sqrt_shat = fill(carries, ls.sampled_sqrt_shat, f);
        let momenta: Vec<_> = ls
            .sampled
            .iter()
            .map(|p| fill_vector(carries, p, f))
            .collect();
        let weight = combiner.channel_weight_at(channel, sqrt_shat, &momenta);
        debug_assert!(
            (weight.gt_mask(LaneField::splat(0.0)) & weight.finite_mask()).all(),
            "a lane's combined density must be positive: {weight:?}"
        );
        for k in 0..live {
            if carries.lane(k) {
                out[k] = shape[k] * weight.lane(k);
            }
        }
    }

    /// The first stage at a pack of `live` points, the window's points
    /// `first..first + live`: the map, the channel draw, the flux, the frames
    /// and the cuts. Each point's outcome is appended to `ls.outcome`, and a
    /// passing point's results to `ls.passing`, in lane order.
    fn cut_pack<const N: usize>(
        &self,
        ls: &mut LaneScratch<'a, N>,
        combiner: &ScaledMultiChannel<LaneField<N>>,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        first: usize,
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        type M<const N: usize> = <LaneField<N> as Lanewise>::Mask;
        ls.grid.clear();
        ls.grid.extend(u.iter().map(|c| LaneField::from_lanes(c)));
        let m = self.map_point::<LaneField<N>>(&ls.grid);
        let point = combiner.draw_in_channel_at(channel, m.sqrt_shat, &ls.grid[OUTER_NDIM..]);
        let lanes_live = M::<N>::from_lanes(&std::array::from_fn::<bool, N, _>(|k| k < live));
        let (open, flux) = inverse_flux_value(self.initial_masses, m.sqrt_shat);
        let physical = point
            .momenta
            .iter()
            .fold(M::<N>::splat(true), |ok, p| ok & physical_outgoing(p));
        let alive = open & physical & lanes_live;

        let mut passed = M::<N>::splat(false);
        if let Some(f) = first_lane(alive, live) {
            let mf = OuterPoint {
                x1: fill(alive, m.x1, f),
                x2: fill(alive, m.x2, f),
                sqrt_shat: fill(alive, m.sqrt_shat, f),
                jac: fill(alive, m.jac, f),
            };
            let flux = fill(alive, flux, f);
            let massless = self.initial_masses == [0.0, 0.0];
            ls.cm.clear();
            ls.cm
                .extend(partonic_beams(mf.sqrt_shat, self.initial_masses));
            ls.cm
                .extend(point.momenta.iter().map(|p| fill_vector(alive, p, f)));
            ls.lab.clear();
            lab_frame_into(
                [mf.x1, mf.x2],
                self.beams.energies(),
                massless,
                &ls.cm[..2],
                &ls.cm[2..],
                &mut ls.lab,
            );

            // The cuts, every filter on the pack.
            let mut built = false;
            let mut any = M::<N>::splat(false);
            for (k, cuts) in self.filters.iter().enumerate() {
                let direct = cuts.pass_pairings(&ls.lab);
                let mirrored = if !self.filter_mirrored[k] {
                    Bits::<N>::splat(0)
                } else if self.cuts_exchanged_as_sampled() {
                    direct
                } else {
                    if !built {
                        exchanged_lab_frame_into(
                            [mf.x1, mf.x2],
                            self.beams.energies(),
                            massless,
                            &ls.cm,
                            &mut ls.exchanged,
                        );
                        built = true;
                    }
                    cuts.pass_pairings(&ls.exchanged)
                };
                ls.words[k] = [direct, mirrored];
                any = any | !direct.eq_zero() | !mirrored.eq_zero();
            }
            passed = alive & any;

            let pass = &mut ls.passing;
            for k in 0..live {
                if passed.lane(k) {
                    pass.point.push(first + k);
                    pass.outer.push([
                        mf.x1.lane(k),
                        mf.x2.lane(k),
                        mf.sqrt_shat.lane(k),
                        mf.jac.lane(k),
                        flux.lane(k),
                    ]);
                    pass.cm.extend(ls.cm.iter().map(|p| vector_lane(p, k)));
                    pass.lab.extend(ls.lab.iter().map(|p| vector_lane(p, k)));
                    pass.words
                        .extend(ls.words.iter().map(|[d, m]| [d.lane(k), m.lane(k)]));
                }
            }
        }

        let mut next = ls.passing.point.len() - (0..live).filter(|&k| passed.lane(k)).count();
        for k in 0..live {
            ls.outcome.push(if !open.lane(k) {
                Outcome::Rejected
            } else if !physical.lane(k) {
                Outcome::Degenerate
            } else if !passed.lane(k) {
                Outcome::Rejected
            } else {
                next += 1;
                Outcome::Passed(next - 1)
            });
        }
    }

    /// The second stage at the window's passing points `first..first + live`,
    /// regrouped into one pack (its padding a copy of lane 0): their shapes
    /// into `ls.passing.shape` and, when `shared`, their splits held there.
    /// Returns the pack's channel weight.
    #[allow(clippy::too_many_arguments)]
    fn passing_pack<const N: usize>(
        &self,
        sc: &ProtonScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        combiner: &ScaledMultiChannel<LaneField<N>>,
        channel: usize,
        first: usize,
        live: usize,
        shared: bool,
    ) -> LaneField<N>
    where
        Lanes<N>: SupportedLanes<N>,
    {
        type L<const N: usize> = LaneField<N>;
        type M<const N: usize> = <LaneField<N> as Lanewise>::Mask;
        let pass = &ls.passing;
        let next = self.filters.len();
        let ext = pass.cm.len() / pass.point.len();
        // Lane k of the pack is passing point `first + k`, padding lane 0's.
        let at = |k: usize| first + if k < live { k } else { 0 };
        let outer = |j: usize| {
            L::<N>::from_lanes(&std::array::from_fn::<f64, N, _>(|k| pass.outer[at(k)][j]))
        };
        let vector = |store: &[V], e: usize| {
            let lane = |c: fn(&V) -> f64| {
                L::<N>::from_lanes(&std::array::from_fn::<f64, N, _>(|k| {
                    c(&store[at(k) * ext + e])
                }))
            };
            LorentzVector::new(
                lane(|p| p.e()),
                lane(|p| p.px()),
                lane(|p| p.py()),
                lane(|p| p.pz()),
            )
        };
        let m = OuterPoint {
            x1: outer(0),
            x2: outer(1),
            sqrt_shat: outer(2),
            jac: outer(3),
        };
        let flux = outer(4);
        let cm: Vec<_> = (0..ext).map(|e| vector(&pass.cm, e)).collect();
        let lab: Vec<_> = (0..ext).map(|e| vector(&pass.lab, e)).collect();
        for (f, words) in ls.words.iter_mut().enumerate() {
            *words = [0, 1].map(|j| {
                Bits::<N>::from_lanes(&std::array::from_fn::<u64, N, _>(|k| {
                    pass.words[at(k) * next + f][j]
                }))
            });
        }
        ls.cm = cm;
        ls.lab = lab;

        let passed = M::<N>::from_lanes(&std::array::from_fn::<bool, N, _>(|k| k < live));
        let mut scaled = M::<N>::splat(false);
        let value = self.passed_value(
            sc,
            ls,
            &m,
            flux,
            passed,
            (channel, live, shared),
            &mut scaled,
        );
        for k in 0..live {
            ls.passing.shape[first + k] = if scaled.lane(k) { value.lane(k) } else { 0.0 };
        }
        if shared {
            self.split_lanes(sc, ls, scaled, live);
            for k in 0..live {
                std::mem::swap(&mut ls.passing.parts[first + k], &mut ls.parts[k]);
                ls.passing.written[first + k] = ls.written[k];
                ls.written[k] = false;
            }
        }

        let weight = combiner.channel_weight_at(channel, m.sqrt_shat, &ls.cm[2..]);
        debug_assert!(
            (weight.gt_mask(L::<N>::splat(0.0)) & weight.finite_mask()).all(),
            "a passing point's combined density must be positive: {weight:?}"
        );
        weight
    }

    /// The shape on the lanes the cuts passed, with the pack's frames and cut
    /// words in `ls`: zero on a lane whose scales the prescription refused, the
    /// refusal kept as the fault in lane order. `scaled` is set to the lanes
    /// whose scales were taken, the lanes whose terms `ls.terms` holds.
    #[allow(clippy::too_many_arguments)]
    fn passed_value<const N: usize>(
        &self,
        sc: &ProtonScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        m: &OuterPoint<LaneField<N>>,
        flux: LaneField<N>,
        passed: <LaneField<N> as Lanewise>::Mask,
        (channel, live, shared): (usize, usize, bool),
        scaled: &mut <LaneField<N> as Lanewise>::Mask,
    ) -> LaneField<N>
    where
        Lanes<N>: SupportedLanes<N>,
    {
        type L<const N: usize> = LaneField<N>;
        ls.scale_in.clear();
        ls.scale_in.extend(ls.lab.iter().map(components));
        let incoming = [ls.scale_in[0], ls.scale_in[1]];
        let scales = match self
            .scales
            .closed_form_lanes(&incoming, &ls.scale_in[2..])
            .expect("a prescription that draws no configuration is constant or a closed form")
        {
            Ok(scales) => scales,
            Err(e) => {
                // A prescription refused for the whole pack, as it is for
                // every point; the first fault is the one kept.
                self.record_fault(SampledPointFault::Scale(e));
                return L::<N>::splat(0.0);
            }
        };
        // A lane the closed form refuses carries no weight, and its refusal is
        // the scalar call's at its own momenta.
        for k in 0..live {
            if passed.lane(k) && !scales.ok.lane(k) {
                let lab: Vec<V> = ls.lab.iter().map(|p| vector_lane(p, k)).collect();
                let refused = self.scales_at(sc, &lab, self.sampled_channel(channel));
                debug_assert!(refused.is_none(), "the closed form refused lane {k}");
            }
        }
        *scaled = passed & scales.ok;
        ls.terms.fill([0.0; N]);
        ls.evaluated.fill(false);
        if !scaled.any() {
            return L::<N>::splat(0.0);
        }

        let alpha_s = self.running_alpha_s_lanes(scales.mu_r);
        let mut f1 = [L::<N>::splat(0.0); FLAVOR_SLOTS];
        let mut f2 = [L::<N>::splat(0.0); FLAVOR_SLOTS];
        self.pdf
            .try_xfx_all_lanes(m.x1, scales.mu_f[0] * scales.mu_f[0], &mut f1)
            .unwrap_or_else(|e| panic!("{e}"));
        self.pdf
            .try_xfx_all_lanes(m.x2, scales.mu_f[1] * scales.mu_f[1], &mut f2)
            .unwrap_or_else(|e| panic!("{e}"));

        let mut acc = L::<N>::splat(0.0);
        for (gi, (g, sub)) in self.groups.groups().iter().zip(&sc.subs).enumerate() {
            let filter = self.group_filter[gi];
            let [direct, mirrored] = cut_indicators::<L<N>>(ls.words[filter]);
            let need = *scaled & (direct | mirrored);
            if !need.any() {
                continue;
            }
            let lumi = g.symmetry_weighted_luminosity_rows(&f1, &f2);
            let cut = cut_ordering_luminosities([direct, mirrored], lumi);
            let batched = vetoed_of(&sc.vetoed, gi).is_none()
                && sc.pairings[gi].is_none()
                && ls.subs[gi].batched();
            let term = if batched {
                let lane_sub = &mut ls.subs[gi];
                match alpha_s {
                    Some(a) => lane_sub.set_alpha_s_lanes(std::array::from_fn(|k| a.lane(k))),
                    None => {
                        if let Some(a) = sub.alpha_s() {
                            lane_sub.set_alpha_s_lanes([a; N]);
                        }
                    }
                }
                let cm = &ls.cm;
                let evaluated = &mut ls.evaluated[gi];
                let term = group_term_value(g.spin_color_average(), cut, None, || {
                    *evaluated = true;
                    lane_sub.eval_m2(cm)
                });
                for (k, t) in ls.terms[gi].iter_mut().enumerate().take(live) {
                    if need.lane(k) {
                        *t = term.lane(k);
                    }
                }
                if shared && ls.evaluated[gi] && self.config_weights.is_none() {
                    ls.subs[gi].filled_amp2(&mut ls.amp2[gi]);
                }
                term
            } else {
                // Lane by lane through the scalar copy, at each lane's own
                // coupling, densities and cut words.
                for k in 0..live {
                    if !need.lane(k) {
                        continue;
                    }
                    sc.filter_passes.borrow_mut()[filter] =
                        [ls.words[filter][0].lane(k), ls.words[filter][1].lane(k)];
                    ls.scalar_cm.clear();
                    ls.scalar_cm.extend(ls.cm.iter().map(|p| vector_lane(p, k)));
                    self.apply_scale_to(sc, sub, scales.mu_r.lane(k));
                    let f1_k = f1.map(|x| x.lane(k));
                    let f2_k = f2.map(|x| x.lane(k));
                    let term = self.group_term(sc, gi, g, sub, &ls.scalar_cm, &f1_k, &f2_k);
                    ls.terms[gi][k] = term;
                    if term != 0.0 && shared {
                        let n = g.evaluator().n_configs();
                        let cuts = self
                            .config_weights
                            .as_ref()
                            .map(|sets| (&sets[gi], self.s_had));
                        enhancement_weights(
                            vetoed_of(&sc.vetoed, gi),
                            sub,
                            &ls.scalar_cm,
                            cuts,
                            &mut ls.fills[gi * N + k][..n],
                        );
                    }
                }
                L::<N>::from_lanes(&ls.terms[gi])
            };
            acc = L::<N>::select(need, acc + term, acc);
        }
        let product = m.jac * flux * L::<N>::splat(self.lips_2pi) * acc;
        L::<N>::select(acc.eq_mask(L::<N>::splat(0.0)), L::<N>::splat(0.0), product)
    }

    /// Each live lane's split over configurations, recorded in the thread's
    /// [`ShareSplit`] as its scalar evaluation would and held in `ls` until its
    /// value is known.
    fn split_lanes<const N: usize>(
        &self,
        sc: &ProtonScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        scaled: <LaneField<N> as Lanewise>::Mask,
        live: usize,
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        for k in 0..live {
            sc.shares.begin();
            if scaled.lane(k) {
                for (gi, g) in self.groups.groups().iter().enumerate() {
                    let term = ls.terms[gi][k];
                    if term == 0.0 {
                        continue;
                    }
                    let n = g.evaluator().n_configs();
                    let batched = ls.evaluated[gi];
                    sc.shares.split(self.share_offsets[gi], n, term, |w| {
                        if !batched {
                            w.copy_from_slice(&ls.fills[gi * N + k][..n]);
                        } else if let Some(sets) = &self.config_weights {
                            let momenta: Vec<[f64; 4]> = ls
                                .cm
                                .iter()
                                .map(|p| components(&vector_lane(p, k)))
                                .collect();
                            sets[gi].channel_cuts(&momenta, self.s_had, w);
                        } else {
                            for (wc, a) in w.iter_mut().zip(&ls.amp2[gi]) {
                                *wc = a.lane(k);
                            }
                        }
                    });
                }
            }
            ls.written[k] = sc.shares.suspend(&mut ls.parts[k]);
        }
    }

    /// `αs(μR)` on each lane where a per-point coupling has to be bound, `None`
    /// where nothing moves with it ([`running_alpha_s`](Self::running_alpha_s)).
    fn running_alpha_s_lanes<F: Real>(&self, mu_r: F) -> Option<F> {
        if !self.alpha_s_dependent || self.scales.constant_scales().is_some() {
            return None;
        }
        Some(self.scales.alpha_s()?.eval_lanes(mu_r))
    }
}
