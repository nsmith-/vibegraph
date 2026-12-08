//! [`ProtonIntegrand`]'s evaluation of a lane group: `N` points of one channel
//! at once, each lane the scalar [`ProtonIntegrand::value_in_channel`] at its
//! point bit for bit.
//!
//! The outer map, the channel draw and the channel weight run on the lane
//! pack. Where the scales read no integration configuration (a constant or a
//! closed-form prescription) so do the flux, the frames, the cuts, the scales,
//! `αs`, the parton densities, the luminosities and the matrix element. Where
//! the scale is clustered in a configuration drawn per point, each point's
//! shape (the whole sum over groups) is the scalar one, evaluated lane by lane.
//! A group whose matrix element has marked lines or pairing weights, or whose
//! amplitude takes the reference path, is evaluated lane by lane through the
//! scalar copy inside the lane body.
//!
//! A lane that drops out early (below the incoming threshold, degenerate
//! momenta, cut, or no weight) keeps flowing through the later stages with a
//! live lane's kinematics in its place, so the pack's arithmetic stays finite
//! (the combined channel density stays positive, the matrix element's lanes
//! stay kinematically homogeneous), and its result is selected out. Every side
//! effect (the census, a kept fault, the configuration split) is applied for
//! the group's live lanes only, in lane order, as their scalar evaluations one
//! after another would.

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

impl<'a> ProtonIntegrand<'a> {
    /// The integration's lane width.
    pub(crate) fn lane_width(&self) -> LaneWidth {
        self.lane_width
    }

    /// [`value_in_channel`](Self::value_in_channel) at the `live` points of a
    /// lane group (`shares: None`), or
    /// [`value_in_channel_shared`](Self::value_in_channel_shared) with each
    /// lane's split added into its column of `shares`.
    ///
    /// # Panics
    ///
    /// If the integrand was not set to evaluate `N` points at a time
    /// ([`set_lane_width`](Self::set_lane_width)).
    pub(crate) fn value_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        shares: Option<&mut [[f64; N]]>,
        out: &mut [f64; N],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let combiner = self
            .lane_combiner
            .at::<N>()
            .unwrap_or_else(|| panic!("the integrand evaluates no lane group of {N} points"));
        let grid_ndim = self.channel_grid_ndim();
        assert_eq!(
            u.len(),
            grid_ndim + self.scale_draw_ndim(),
            "a point is {} map coordinates and {} scale-draw uniforms",
            grid_ndim,
            self.scale_draw_ndim()
        );
        let sc = self.scratch();
        let mut slot = <Lanes<N> as SupportedLanes<N>>::slot(&sc.lanes).borrow_mut();
        let ls = slot.get_or_insert_with(|| LaneScratch::new(self));
        let shared = shares.is_some();

        ls.grid.clear();
        ls.grid
            .extend(u[..grid_ndim].iter().map(|c| LaneField::from_lanes(c)));
        let m = self.map_point::<LaneField<N>>(&ls.grid);
        let point = combiner.draw_in_channel_at(channel, m.sqrt_shat, &ls.grid[OUTER_NDIM..]);

        let mut shape = [0.0; N];
        if self.scales.draws_configuration() {
            // Gathered: each point's shape is the scalar one.
            for k in 0..live {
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
                shape[k] = self.shape(sc, &m_k, &ls.scalar_out, channel, &ls.scalar_scale_u);
                if shared {
                    ls.written[k] = sc.shares.suspend(&mut ls.parts[k]);
                }
            }
        } else {
            self.shared_scale_shape(
                sc,
                ls,
                &m,
                &point.momenta,
                channel,
                live,
                shared,
                &mut shape,
            );
        }

        // The channel weight on the lanes that carry a value; the rest take
        // such a lane's kinematics and are discarded.
        *out = [0.0; N];
        let carries =
            <<LaneField<N> as Lanewise>::Mask as Mask>::from_lanes(&std::array::from_fn::<
                bool,
                N,
                _,
            >(|k| {
                k < live && shape[k] != 0.0
            }));
        if let Some(f) = first_lane(carries, live) {
            let sqrt_shat = fill(carries, m.sqrt_shat, f);
            let momenta: Vec<_> = point
                .momenta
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

        if let Some(shares) = shares {
            for k in 0..live {
                ShareSplit::finish_saved(ls.written[k], &ls.parts[k], out[k], |s, share| {
                    shares[s][k] += share;
                });
                ls.written[k] = false;
            }
        }
    }

    /// [`shape`](Self::shape) of each live lane where every group reads the
    /// same scales ([`shared_scale_sum`](Self::shared_scale_sum)), on the pack.
    #[allow(clippy::too_many_arguments)]
    fn shared_scale_shape<const N: usize>(
        &self,
        sc: &ProtonScratch<'a>,
        ls: &mut LaneScratch<'a, N>,
        m: &OuterPoint<LaneField<N>>,
        out: &[LorentzVector<LaneField<N>>],
        channel: usize,
        live: usize,
        shared: bool,
        shape: &mut [f64; N],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        type M<const N: usize> = <LaneField<N> as Lanewise>::Mask;
        let lanes_live = M::<N>::from_lanes(&std::array::from_fn::<bool, N, _>(|k| k < live));
        let (open, flux) = inverse_flux_value(self.initial_masses, m.sqrt_shat);
        let physical = out
            .iter()
            .fold(M::<N>::splat(true), |ok, p| ok & physical_outgoing(p));
        let alive = open & physical & lanes_live;

        let mut passed = M::<N>::splat(false);
        let mut scaled = M::<N>::splat(false);
        let mut value = LaneField::<N>::splat(0.0);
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
            ls.cm.extend(out.iter().map(|p| fill_vector(alive, p, f)));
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

            if passed.any() {
                value = self.passed_value(
                    sc,
                    ls,
                    &mf,
                    flux,
                    passed,
                    (channel, live, shared),
                    &mut scaled,
                );
            }
        }

        // The census, and each lane's shape, in lane order.
        for (k, s) in shape.iter_mut().enumerate().take(live) {
            if !open.lane(k) {
                sc.census.rejected();
            } else if !physical.lane(k) {
                sc.census.degenerate();
                sc.census.rejected();
            } else if !passed.lane(k) {
                sc.census.rejected();
            } else {
                let v = if scaled.lane(k) { value.lane(k) } else { 0.0 };
                sc.census.passed(v);
                *s = v;
            }
        }

        if shared {
            self.split_lanes(sc, ls, scaled, live);
        }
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
