//! [`FixedBeamIntegrand`]'s evaluation of a window of lane packs: consecutive
//! packs of `N` points of one channel, each point the scalar
//! [`FixedBeamIntegrand::value_in_channel`] at that point, up to the few ulp
//! the lane pack's vector `exp`/`ln`/`powf` differ from glibc's.
//!
//! Where the coupling reads no integration configuration drawn per point, a
//! window runs in two stages. The first takes each pack through the channel
//! draw, the beams and the cuts. The second regroups the points that passed,
//! in point order, into packs of passing points only, and takes those through
//! the scales, `αs`, the matrix element and the channel weight, so a point the
//! cuts reject costs no amplitude or density evaluation. Where the coupling is
//! read at a configuration drawn per point, each pack is drawn on the lanes
//! and each point's matrix element is the scalar one, evaluated lane by lane.
//! A matrix element with marked lines or pairing weights, or one whose
//! amplitude takes the reference path, is evaluated lane by lane through the
//! scalar copy in the second stage.
//!
//! The flat map is drawn lane by lane: RAMBO's massive rescaling solves for its
//! scale factor iteratively, and has no lane form here.
//!
//! Every side effect (the census, a kept fault, the configuration-draw
//! fallbacks, the configuration split) is applied for the window's live points
//! only, in point order, as their scalar evaluations one after another would.

use super::*;

use crate::helas::eval::LaneSlots;
use crate::helas::repr::lanewise::{Lanewise, Mask};
use crate::phasespace::{ScaledChannel, ScaledChannelSource, ScaledMultiChannel};

/// [`FixedBeamIntegrand`]'s channels, rebuilt at another scalar field: the same
/// maps from the same diagrams at the same fixed energy, in the scalar
/// combiner's channel order ([`FixedBeamIntegrand::build_channels`]).
pub(super) struct FixedBeamChannels<'s> {
    pub(super) diagrams: &'s [Diagram],
    pub(super) model: &'s EvaluatedModel,
    pub(super) maps: &'s MapChoices,
    pub(super) sqrt_s: f64,
    pub(super) cuts: &'s Cuts,
}

impl ScaledChannelSource for FixedBeamChannels<'_> {
    fn channels<F: Real>(&self) -> Vec<Box<dyn ScaledChannel<F>>> {
        let sqrt_s: F = F::splat(self.sqrt_s);
        channel_diagrams(self.diagrams, self.model)
            .into_iter()
            .map(|d| {
                Box::new(self.maps.channel(d, self.model, sqrt_s, self.cuts))
                    as Box<dyn ScaledChannel<F>>
            })
            .collect()
    }
}

/// One thread's lane state, per width: built on the thread's first window at
/// that width.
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

/// A window's passing points, one entry each in point order, with what the
/// second stage reads: scalars, so the second stage can regroup them into
/// packs of passing points only.
#[derive(Default)]
struct Passing {
    /// Per point: its index in the window.
    point: Vec<usize>,
    /// Per point, its outgoing momenta, `n_out` each.
    momenta: Vec<V>,
    /// Per point: the weight its own channel gave it (read under the flat map).
    own: Vec<f64>,
    /// Per point: its `Σ_sub S |M|²`.
    m2: Vec<f64>,
    /// Per point: its configuration split, held until its value is known.
    parts: Vec<Vec<f64>>,
    written: Vec<bool>,
}

/// One thread's buffers for a window at width `N`.
pub(super) struct LaneScratch<'a, const N: usize>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// This thread's lane copies of the integrand's amplitudes, per subprocess.
    subs: Vec<LaneSubprocess<'a, N>>,
    /// Whether a pack's matrix element is evaluated on the lanes: no marked
    /// lines, no pairing weights, and no amplitude on the reference path.
    batched: bool,
    grid: Vec<LaneField<N>>,
    /// The pack's outgoing momenta, and the weight each lane's own channel gave
    /// its point.
    momenta: Vec<LorentzVector<LaneField<N>>>,
    own: [f64; N],
    /// Per subprocess, the pack's `AMP2` off its evaluation, kept for the split.
    amp2: Vec<Vec<LaneField<N>>>,
    /// Per subprocess, each lane's term.
    terms: Vec<[f64; N]>,
    /// Per point of the window: the index among its passing points, or `None`
    /// where the cuts rejected it.
    outcome: Vec<Option<usize>>,
    passing: Passing,
    /// Per lane of a gathered pack: whether the cuts rejected it, its
    /// `Σ_sub S |M|²`, and its split.
    rejected: [bool; N],
    m2: [f64; N],
    parts: [Vec<f64>; N],
    written: [bool; N],
    scalar_u: Vec<f64>,
    scalar_out: Vec<V>,
    scalar_ext: Vec<V>,
}

impl<'a, const N: usize> LaneScratch<'a, N>
where
    Lanes<N>: SupportedLanes<N>,
{
    fn new(integ: &FixedBeamIntegrand<'a>) -> Self {
        let subs: Vec<LaneSubprocess<'a, N>> =
            integ.subs.iter().map(SubprocessProto::bind_lanes).collect();
        let batched = integ.vetoes.iter().all(Option::is_none)
            && !integ.cuts.is_pairing_weighted()
            && subs.iter().all(LaneSubprocess::batched);
        LaneScratch {
            amp2: integ
                .subs
                .iter()
                .map(|s| vec![LaneField::splat(0.0); s.evaluator().n_configs()])
                .collect(),
            terms: vec![[0.0; N]; subs.len()],
            subs,
            batched,
            grid: Vec::new(),
            momenta: Vec::new(),
            own: [0.0; N],
            outcome: Vec::new(),
            passing: Passing::default(),
            rejected: [false; N],
            m2: [0.0; N],
            parts: std::array::from_fn(|_| Vec::new()),
            written: [false; N],
            scalar_u: Vec::new(),
            scalar_out: Vec::new(),
            scalar_ext: Vec::new(),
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

/// The pack whose lane `k` is `points[k]` for `k < live` and `points[0]`
/// beyond, each point `n` momenta.
fn pack_momenta<const N: usize>(
    points: &[V],
    n: usize,
    live: usize,
    out: &mut Vec<LorentzVector<LaneField<N>>>,
) where
    Lanes<N>: SupportedLanes<N>,
{
    out.clear();
    out.extend((0..n).map(|j| {
        let at = |k: usize| points[(if k < live { k } else { 0 }) * n + j];
        let lanes = |f: fn(&V) -> f64| {
            LaneField::from_lanes(&std::array::from_fn::<f64, N, _>(|k| f(&at(k))))
        };
        LorentzVector::new(
            lanes(|p| p.e()),
            lanes(|p| p.px()),
            lanes(|p| p.py()),
            lanes(|p| p.pz()),
        )
    }));
}

/// `p` where `keep`, lane `from`'s momentum elsewhere.
fn fill_vector<const N: usize>(
    keep: <LaneField<N> as Lanewise>::Mask,
    p: &LorentzVector<LaneField<N>>,
    from: usize,
) -> LorentzVector<LaneField<N>>
where
    Lanes<N>: SupportedLanes<N>,
{
    let fill = |x: LaneField<N>| LaneField::select(keep, x, LaneField::splat(x.lane(from)));
    LorentzVector::new(fill(p.e()), fill(p.px()), fill(p.py()), fill(p.pz()))
}

impl<'a> FixedBeamIntegrand<'a> {
    /// [`value_in_channel`](Self::value_in_channel) at the `live` points of a
    /// window of packs, `out.len()` of them, each pack's coordinates `point`
    /// rows of `u` (`shares: None`), or
    /// [`value_in_channel_shared`](Self::value_in_channel_shared) with each
    /// point's split added into its column of `shares`, `share` rows per pack.
    ///
    /// # Panics
    ///
    /// Under the multichannel map, if the integrand was not set to evaluate
    /// `N` points at a time ([`set_lane_width`](Self::set_lane_width)).
    pub(super) fn value_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        (point, share): (usize, usize),
        live: usize,
        mut shares: Option<&mut [[f64; N]]>,
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let combiner =
            match &self.sampler {
                Sampler::Flat(_) => None,
                Sampler::Multi(_) => Some(self.lane_combiner.at::<N>().unwrap_or_else(|| {
                    panic!("the integrand evaluates no lane group of {N} points")
                })),
            };
        let grid_ndim = self.channel_grid_ndim();
        let n = grid_ndim + self.scale_draw_ndim();
        assert!(
            point >= n && u.len() >= (out.len() - 1) * point + n,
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

        if self.alpha_s_dependent && self.scale_draw_ndim() > 0 {
            for (p, out) in out.iter_mut().enumerate() {
                let pack_live = live.saturating_sub(p * N).min(N);
                let pu = &u[p * point..p * point + n];
                self.gathered_pack(sc, ls, combiner, channel, pu, pack_live, shared, out);
                if let Some(shares) = shares.as_deref_mut() {
                    for k in 0..pack_live {
                        sc.shares
                            .finish_saved(ls.written[k], &ls.parts[k], out[k], |s, v| {
                                shares[p * share + s][k] += v;
                            });
                        ls.written[k] = false;
                    }
                }
            }
            return;
        }

        // The first stage, pack by pack.
        ls.outcome.clear();
        ls.passing.point.clear();
        ls.passing.momenta.clear();
        ls.passing.own.clear();
        for p in 0..out.len() {
            let pack_live = live.saturating_sub(p * N).min(N);
            let pu = &u[p * point..p * point + grid_ndim];
            self.cut_pack(ls, combiner, channel, pu, pack_live, p * N);
        }

        // The second stage, on packs of passing points.
        let passed = ls.passing.point.len();
        ls.passing.m2.clear();
        ls.passing.m2.resize(passed, 0.0);
        ls.passing.written.clear();
        ls.passing.written.resize(passed, false);
        if ls.passing.parts.len() < passed {
            ls.passing.parts.resize_with(passed, Vec::new);
        }
        let prefactor = self.prefactor();
        for first in (0..passed).step_by(N) {
            let pack_live = (passed - first).min(N);
            self.passing_pack(sc, ls, channel, first, pack_live, shared);
            let m2: [f64; N] = std::array::from_fn(|k| {
                if k < pack_live {
                    ls.passing.m2[first + k]
                } else {
                    0.0
                }
            });
            let own: [f64; N] =
                std::array::from_fn(|k| ls.passing.own[first + if k < pack_live { k } else { 0 }]);
            let n_out = self.final_masses.len();
            pack_momenta(
                &ls.passing.momenta[first * n_out..(first + pack_live) * n_out],
                n_out,
                pack_live,
                &mut ls.momenta,
            );
            let weights = weigh(
                combiner,
                channel,
                self.sqrt_s,
                &ls.momenta,
                own,
                pack_live,
                &m2,
            );
            for k in 0..pack_live {
                if m2[k] != 0.0 {
                    let at = ls.passing.point[first + k];
                    out[at / N][at % N] = prefactor * weights[k] * m2[k];
                }
            }
        }

        // The census and the split, in point order.
        for (at, outcome) in ls.outcome.iter().enumerate() {
            match outcome {
                None => sc.census.rejected(),
                Some(_) => {
                    sc.census.passed(out[at / N][at % N]);
                    self.inject_fault();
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
                sc.shares
                    .finish_saved(written[i], &parts[i], out[p][k], |s, v| {
                        shares[p * share + s][k] += v;
                    });
                written[i] = false;
            }
        }
    }

    /// Draw a pack of `live` points in `channel` from its grid coordinates `u`
    /// into `ls.momenta`, with each lane's own channel weight in `ls.own`.
    fn draw_pack<const N: usize>(
        &self,
        ls: &mut LaneScratch<'a, N>,
        combiner: Option<&ScaledMultiChannel<LaneField<N>>>,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        match combiner {
            Some(combiner) => {
                ls.grid.clear();
                ls.grid.extend(u.iter().map(|c| LaneField::from_lanes(c)));
                let point =
                    combiner.draw_in_channel_at(channel, LaneField::splat(self.sqrt_s), &ls.grid);
                ls.momenta = point.momenta;
                ls.own = std::array::from_fn(|k| point.weight.lane(k));
            }
            None => {
                let n_out = self.final_masses.len();
                ls.scalar_out.clear();
                for k in 0..live {
                    ls.scalar_u.clear();
                    ls.scalar_u.extend(u.iter().map(|c| c[k]));
                    let point = self.sampler.draw_in_channel(channel, &ls.scalar_u);
                    ls.scalar_out.extend_from_slice(&point.momenta);
                    ls.own[k] = point.weight;
                }
                for k in live..N {
                    ls.own[k] = ls.own[0];
                }
                let points = std::mem::take(&mut ls.scalar_out);
                pack_momenta(&points, n_out, live, &mut ls.momenta);
                ls.scalar_out = points;
            }
        }
    }

    /// Each of a pack's `live` points through the scalar evaluation after its
    /// draw (the coupling is read at a configuration drawn per point), its
    /// value in `out` and its split held in `ls` when `shared`; the census for
    /// each in lane order.
    #[allow(clippy::too_many_arguments)]
    fn gathered_pack<const N: usize>(
        &self,
        sc: &FixedBeamScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        combiner: Option<&ScaledMultiChannel<LaneField<N>>>,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        shared: bool,
        out: &mut [f64; N],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let grid_ndim = self.channel_grid_ndim();
        self.draw_pack(ls, combiner, channel, &u[..grid_ndim], live);
        for k in 0..live {
            ls.scalar_out.clear();
            ls.scalar_out
                .extend(ls.momenta.iter().map(|p| vector_lane(p, k)));
            ls.scalar_u.clear();
            ls.scalar_u.extend(u[grid_ndim..].iter().map(|c| c[k]));
            if shared {
                sc.shares.begin();
            }
            ls.scalar_ext.clear();
            ls.scalar_ext.extend(self.externals(&ls.scalar_out));
            ls.rejected[k] = !self.passes_cuts(&ls.scalar_ext);
            ls.m2[k] = if ls.rejected[k] {
                0.0
            } else {
                let scale_channel =
                    self.evaluation_channel(sc, &ls.scalar_ext, channel, &ls.scalar_u);
                self.matrix_element_at(sc, &ls.scalar_ext, &ls.scalar_out, scale_channel)
            };
            if shared {
                ls.written[k] = sc.shares.suspend(&mut ls.parts[k]);
            }
        }
        let weights = weigh(
            combiner,
            channel,
            self.sqrt_s,
            &ls.momenta,
            ls.own,
            live,
            &ls.m2,
        );
        let prefactor = self.prefactor();
        for k in 0..live {
            if ls.rejected[k] {
                sc.census.rejected();
                continue;
            }
            if ls.m2[k] != 0.0 {
                out[k] = prefactor * weights[k] * ls.m2[k];
            }
            sc.census.passed(out[k]);
            self.inject_fault();
        }
    }

    /// The first stage at a pack of `live` points, the window's points
    /// `first..first + live`: the channel draw, the beams and the cuts. Each
    /// point's outcome is appended to `ls.outcome`, and a passing point's
    /// momenta and own weight to `ls.passing`, in lane order.
    fn cut_pack<const N: usize>(
        &self,
        ls: &mut LaneScratch<'a, N>,
        combiner: Option<&ScaledMultiChannel<LaneField<N>>>,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        first: usize,
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        self.draw_pack(ls, combiner, channel, u, live);
        let ext = self.externals(&ls.momenta);
        let pass = self.passes_cuts(&ext);
        for k in 0..live {
            debug_assert_eq!(ls.outcome.len(), first + k, "a window's points in order");
            if pass.lane(k) {
                ls.outcome.push(Some(ls.passing.point.len()));
                ls.passing.point.push(first + k);
                ls.passing
                    .momenta
                    .extend(ls.momenta.iter().map(|p| vector_lane(p, k)));
                ls.passing.own.push(ls.own[k]);
            } else {
                ls.outcome.push(None);
            }
        }
    }

    /// The second stage at the passing points `first..first + live`: each
    /// one's `Σ_sub S |M|²` into `ls.passing.m2`, and when `shared` its split
    /// held in `ls.passing`. A refused scale keeps its fault, in point order,
    /// and gives the point no weight.
    fn passing_pack<const N: usize>(
        &self,
        sc: &FixedBeamScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        channel: usize,
        first: usize,
        live: usize,
        shared: bool,
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let n_out = self.final_masses.len();
        if !ls.batched {
            // Lane by lane through the scalar copy.
            for k in 0..live {
                let i = first + k;
                ls.scalar_out.clear();
                ls.scalar_out
                    .extend_from_slice(&ls.passing.momenta[i * n_out..(i + 1) * n_out]);
                ls.scalar_ext.clear();
                ls.scalar_ext.extend(self.externals(&ls.scalar_out));
                if shared {
                    sc.shares.begin();
                }
                ls.passing.m2[i] =
                    self.matrix_element_at(sc, &ls.scalar_ext, &ls.scalar_out, channel);
                if shared {
                    ls.passing.written[i] = sc.shares.suspend(&mut ls.passing.parts[i]);
                }
            }
            return;
        }

        pack_momenta(
            &ls.passing.momenta[first * n_out..(first + live) * n_out],
            n_out,
            live,
            &mut ls.momenta,
        );
        let ext = self.externals(&ls.momenta);

        // The coupling each lane is evaluated at, and the lanes whose scales the
        // prescription refused.
        let mut refused = [false; N];
        match self.lane_alpha_s(sc, ls, channel, first, live, &mut refused) {
            Some(alpha_s) => {
                for sub in &mut ls.subs {
                    sub.set_alpha_s_lanes(alpha_s);
                }
            }
            None => {
                for (lane_sub, sub) in ls.subs.iter_mut().zip(&sc.subs) {
                    if let Some(a) = sub.alpha_s() {
                        lane_sub.set_alpha_s_lanes([a; N]);
                    }
                }
            }
        }

        let mut acc = LaneField::<N>::splat(0.0);
        for (i, (lane_sub, sub)) in ls.subs.iter_mut().zip(&sc.subs).enumerate() {
            let term = LaneField::splat(sub.symmetry_factor()) * lane_sub.eval_m2(&ext);
            if shared && self.config_weights.is_none() {
                lane_sub.filled_amp2(&mut ls.amp2[i]);
            }
            ls.terms[i] = std::array::from_fn(|k| term.lane(k));
            acc = acc + term;
        }
        for k in 0..live {
            ls.passing.m2[first + k] = if refused[k] { 0.0 } else { acc.lane(k) };
        }

        if shared {
            for k in 0..live {
                let i = first + k;
                sc.shares.begin();
                if !refused[k] {
                    ls.scalar_ext.clear();
                    ls.scalar_ext.extend(ext.iter().map(|p| vector_lane(p, k)));
                    for (s, sub) in sc.subs.iter().enumerate() {
                        let n = sub.evaluator().n_configs();
                        let amp2 = &ls.amp2[s];
                        let ext_k = &ls.scalar_ext;
                        sc.shares
                            .split(self.share_offsets[s], n, ls.terms[s][k], |w| {
                                match &self.config_weights {
                                    Some(sets) => enhancement_weights(
                                        None,
                                        sub,
                                        ext_k,
                                        Some((&sets[s], self.sqrt_s * self.sqrt_s)),
                                        w,
                                    ),
                                    None => {
                                        for (wc, a) in w.iter_mut().zip(amp2) {
                                            *wc = a.lane(k);
                                        }
                                    }
                                }
                            });
                        self.count_in_line(sc, s, ls.terms[s][k]);
                    }
                }
                ls.passing.written[i] = sc.shares.suspend(&mut ls.passing.parts[i]);
            }
        }
    }

    /// `αs(μR)` per lane of the pack of passing points `first..first + live`,
    /// or `None` where nothing moves with the scale
    /// ([`apply_scale`](Self::apply_scale)'s early returns). A lane whose
    /// scales the prescription refuses is marked in `refused`, its fault kept
    /// in lane order, and evaluated at another lane's coupling.
    fn lane_alpha_s<const N: usize>(
        &self,
        sc: &FixedBeamScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        channel: usize,
        first: usize,
        live: usize,
        refused: &mut [bool; N],
    ) -> Option<[f64; N]>
    where
        Lanes<N>: SupportedLanes<N>,
    {
        if !self.alpha_s_dependent {
            return None;
        }
        let source = self.scales.as_ref()?;
        if source.constant_scales().is_some() {
            return None;
        }
        let running = source.alpha_s()?;
        let n_out = self.final_masses.len();
        let lane_scales = if let [a, b] = self.incoming[..] {
            let outgoing: Vec<[LaneField<N>; 4]> = ls.momenta.iter().map(components).collect();
            let splat = |p: &V| components(p).map(LaneField::<N>::splat);
            source.closed_form_lanes(&[splat(&a), splat(&b)], &outgoing)
        } else {
            None
        };
        let mut mu_r = [0.0; N];
        let scalar_scales = |k: usize, mu_r: &mut [f64; N], refused: &mut [bool; N]| {
            let i = first + k;
            let momenta = &ls.passing.momenta[i * n_out..(i + 1) * n_out];
            match self.event_scales_of(sc, source, momenta, channel) {
                Ok(scales) => mu_r[k] = scales.mu_r,
                Err(e) => {
                    self.record_fault(SampledPointFault::Scale(e));
                    refused[k] = true;
                }
            }
        };
        match lane_scales {
            Some(Ok(scales)) => {
                for k in 0..live {
                    if scales.ok.lane(k) {
                        mu_r[k] = scales.mu_r.lane(k);
                    } else {
                        // The closed form's refusal of this lane is the scalar
                        // call's at its own momenta, kept in lane order.
                        scalar_scales(k, &mut mu_r, refused);
                        debug_assert!(refused[k], "the closed form refused lane {k}");
                    }
                }
            }
            // A clustered prescription, or one the pack refuses as a whole:
            // each lane's scales are its scalar ones.
            _ => {
                for k in 0..live {
                    scalar_scales(k, &mut mu_r, refused);
                }
            }
        }
        let from = (0..live).find(|&k| !refused[k]).unwrap_or(0);
        for k in 0..N {
            if k >= live || refused[k] {
                mu_r[k] = mu_r[from];
            }
        }
        if refused[from] {
            // Every lane refused: no lane's coupling is read.
            return None;
        }
        let alpha_s = running.eval_lanes(LaneField::<N>::from_lanes(&mu_r));
        Some(std::array::from_fn(|k| alpha_s.lane(k)))
    }
}

/// The channel weight of a pack's `live` points: each lane's own weight under
/// the flat map, and `αⱼ/g` on the pack under the combiner, with a lane whose
/// `m2` is zero (and padding) taking a carrying lane's kinematics in its place.
/// Zero on a lane that carries nothing.
fn weigh<const N: usize>(
    combiner: Option<&ScaledMultiChannel<LaneField<N>>>,
    channel: usize,
    sqrt_s: f64,
    momenta: &[LorentzVector<LaneField<N>>],
    own: [f64; N],
    live: usize,
    m2: &[f64; N],
) -> [f64; N]
where
    Lanes<N>: SupportedLanes<N>,
{
    let Some(combiner) = combiner else {
        return own;
    };
    let carries =
        <<LaneField<N> as Lanewise>::Mask as Mask>::from_lanes(&std::array::from_fn::<bool, N, _>(
            |k| k < live && m2[k] != 0.0,
        ));
    let Some(f) = (0..live).find(|&k| carries.lane(k)) else {
        return [0.0; N];
    };
    let momenta: Vec<_> = momenta.iter().map(|p| fill_vector(carries, p, f)).collect();
    let weight = combiner.channel_weight_at(channel, LaneField::splat(sqrt_s), &momenta);
    debug_assert!(
        (weight.gt_mask(LaneField::splat(0.0)) & weight.finite_mask()).all(),
        "a lane's combined density must be positive: {weight:?}"
    );
    std::array::from_fn(|k| weight.lane(k))
}

#[cfg(test)]
mod tests;
