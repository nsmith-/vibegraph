//! The terms the group draw's calibration factors are formed over: every
//! flavour group's term and raw prior at each calibration point.
//!
//! The points are taken in blocks. A block's points are first drawn, cut and
//! given their priors one after another. The matrix elements of the groups on
//! the single-evaluation path, which read nothing but the point's momenta and
//! one fixed coupling, are then evaluated in packs of [`PACK`] points across
//! the thread pool. Last, every term is finished through its scalar path, in
//! point order and in group order within a point, so the carried jet memos
//! pass through the same sequence of clusterings as in a point-by-point loop.
//!
//! A pack's lanes are bit-identical to the scalar evaluation, and a span of
//! points is fixed by the block and not by the pool, so the terms depend on
//! neither the block size nor the thread count.

use super::*;

use crate::hadronic::LaneSubprocess;
use crate::helas::eval::LaneField;

/// Points evaluated together.
const PACK: usize = 4;

/// Points of one group a pool task evaluates. Each task binds its own lane
/// copy of the group's amplitude, so this is long enough to make the binding
/// small against the evaluations.
const SPAN: usize = 64;

/// Points whose `AMP2` are held at once: a block holds one `f64` per point and
/// per configuration of every group.
const BLOCK: usize = 256;

/// One calibration point between its cuts and its terms.
struct CalibrationPoint {
    channel: usize,
    /// The configuration draw's uniform.
    v: f64,
    outer: OuterPoint,
    cm: Vec<V>,
    lab: Vec<V>,
    filter_passes: Vec<[u64; 2]>,
    prior: Vec<f64>,
    /// The clustering the prior made, for the term that clusters alike.
    kept: KeptClustering,
}

/// A group's matrix element and `AMP2` at a span of points.
struct SpanTerms {
    m2: Vec<f64>,
    /// `n_configs` per point.
    amp2: Vec<f64>,
}

/// One group's spans over a block, read in point order.
struct GroupTerms {
    spans: Vec<Option<SpanTerms>>,
    n_configs: usize,
    next: usize,
}

impl GroupTerms {
    /// The next point's matrix element, or `None` where the group's amplitude
    /// has no lane form and the term evaluates it itself.
    fn take(&mut self) -> Option<BoundTerm<'_>> {
        let (span, i) = (self.next / SPAN, self.next % SPAN);
        self.next += 1;
        let terms = self.spans[span].as_ref()?;
        Some(BoundTerm {
            m2: terms.m2[i],
            amp2: &terms.amp2[i * self.n_configs..(i + 1) * self.n_configs],
        })
    }
}

/// The points `pack` of `block` as lanes, a short pack padded with its first.
fn gather(block: &[CalibrationPoint], pack: &[usize]) -> Vec<LorentzVector<LaneField<PACK>>> {
    let at = |k: usize| &block[pack[if k < pack.len() { k } else { 0 }]].cm;
    (0..block[pack[0]].cm.len())
        .map(|e| {
            let lane = |c: fn(&V) -> f64| {
                LaneField::from_lanes(&std::array::from_fn::<f64, PACK, _>(|k| c(&at(k)[e])))
            };
            LorentzVector::new(
                lane(|p| p.e()),
                lane(|p| p.px()),
                lane(|p| p.py()),
                lane(|p| p.pz()),
            )
        })
        .collect()
}

impl<'a> ProtonIntegrand<'a> {
    /// Per flavour group, its `(term, prior)` at each accepted calibration
    /// point, in point order ([`GROUP_CALIBRATION_POINTS`] of them at most).
    ///
    /// Called inside one jet-memo scope.
    pub(super) fn calibration_pairs(&self) -> Vec<Vec<(f64, f64)>> {
        let n = self.groups.groups().len();
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(GROUP_CALIBRATION_SEED);
        let mut pairs: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
        let mut draws = 0..GROUP_CALIBRATION_DRAWS;
        let mut accepted = 0;
        while accepted < GROUP_CALIBRATION_POINTS {
            let want = BLOCK.min(GROUP_CALIBRATION_POINTS - accepted);
            let block: Vec<CalibrationPoint> = draws
                .by_ref()
                .filter_map(|draw| self.calibration_point(draw, &mut rng))
                .take(want)
                .collect();
            accepted += block.len();
            let terms = self.block_terms(&block);
            self.finish_block(block, terms, &mut pairs);
            if draws.is_empty() {
                break;
            }
        }
        pairs
    }

    /// Draw `draw`'s point, up to and including its priors; `None` where it
    /// does not count towards the calibration.
    fn calibration_point(
        &self,
        draw: usize,
        rng: &mut rand_chacha::ChaCha8Rng,
    ) -> Option<CalibrationPoint> {
        use rand::Rng;
        let channel = draw % self.channel_ids.len();
        let u: Vec<f64> = (0..self.channel_grid_ndim())
            .map(|_| rng.random::<f64>())
            .collect();
        let v: f64 = rng.random();
        let outer = self.map_point(&u);
        self.inverse_flux(outer.sqrt_shat)?;
        let pt = self
            .combiner
            .draw_in_channel_at(channel, outer.sqrt_shat, &u[OUTER_NDIM..]);
        if !pt.momenta.iter().all(physical_outgoing) {
            return None;
        }
        let sc = self.scratch();
        self.build_frames(sc, &outer, &pt.momenta);
        let cm = sc.cm_buf.borrow().clone();
        if !self.cut_point(sc, &outer, &cm) {
            return None;
        }
        let mut prior = Vec::with_capacity(self.groups.groups().len());
        if self.group_prior(sc, &outer, &cm, &mut prior) == 0 {
            return None;
        }
        Some(CalibrationPoint {
            channel,
            v,
            outer,
            cm,
            lab: sc.lab_buf.borrow().clone(),
            filter_passes: sc.filter_passes.borrow().clone(),
            prior,
            kept: sc.kept_clustering.take(),
        })
    }

    /// Whether group `gi`'s term at `point` takes its matrix element from
    /// outside: a group on the single-evaluation path that the cuts accept.
    fn takes_bound_term(&self, point: &CalibrationPoint, gi: usize) -> bool {
        let passes = point.filter_passes[self.group_filter[gi]];
        self.group_alpha_s_power[gi].is_some()
            && !self.groups.groups()[gi].vanishes()
            && cut_indicators::<f64>(passes).contains(&true)
    }

    /// The matrix elements and `AMP2` the block's terms take, per group.
    fn block_terms(&self, block: &[CalibrationPoint]) -> Vec<GroupTerms> {
        let groups = self.groups.groups();
        let open: Vec<Vec<usize>> = (0..groups.len())
            .map(|gi| {
                (0..block.len())
                    .filter(|&i| self.takes_bound_term(&block[i], gi))
                    .collect()
            })
            .collect();
        let tasks: Vec<(usize, &[usize])> = open
            .iter()
            .enumerate()
            .flat_map(|(gi, points)| points.chunks(SPAN).map(move |span| (gi, span)))
            .collect();
        let mut spans = tasks
            .into_par_iter()
            .with_max_len(1)
            .map(|(gi, span)| self.span_terms(block, gi, span))
            .collect::<Vec<_>>()
            .into_iter();
        groups
            .iter()
            .zip(&open)
            .map(|(g, points)| GroupTerms {
                spans: spans.by_ref().take(points.len().div_ceil(SPAN)).collect(),
                n_configs: g.evaluator().n_configs(),
                next: 0,
            })
            .collect()
    }

    /// Group `gi`'s matrix element and `AMP2` at the points `span` of `block`,
    /// at the configuration draw's coupling.
    fn span_terms(
        &self,
        block: &[CalibrationPoint],
        gi: usize,
        span: &[usize],
    ) -> Option<SpanTerms> {
        let mut sub: LaneSubprocess<'a, PACK> = self.subs[gi].bind_lanes();
        if !sub.batched() {
            return None;
        }
        if let Some(alpha_s) = self.amp2_alpha_s {
            sub.set_alpha_s_lanes([alpha_s; PACK]);
        }
        let n_configs = self.groups.groups()[gi].evaluator().n_configs();
        let mut lanes = vec![LaneField::<PACK>::splat(0.0); n_configs];
        let mut terms = SpanTerms {
            m2: Vec::with_capacity(span.len()),
            amp2: Vec::with_capacity(span.len() * n_configs),
        };
        for pack in span.chunks(PACK) {
            let m2 = sub.eval_m2(&gather(block, pack));
            sub.filled_amp2(&mut lanes);
            for k in 0..pack.len() {
                terms.m2.push(m2.lane(k));
                terms.amp2.extend(lanes.iter().map(|a| a.lane(k)));
            }
        }
        Some(terms)
    }

    /// Every group's term at each of the block's points, in point order and
    /// then group order.
    fn finish_block(
        &self,
        block: Vec<CalibrationPoint>,
        mut terms: Vec<GroupTerms>,
        pairs: &mut [Vec<(f64, f64)>],
    ) {
        let sc = self.scratch();
        for mut point in block {
            // A term reads the lab momenta and the cut words off the scratch.
            sc.lab_buf.borrow_mut().clone_from(&point.lab);
            sc.filter_passes
                .borrow_mut()
                .copy_from_slice(&point.filter_passes);
            sc.kept_clustering.replace(std::mem::take(&mut point.kept));
            self.reset_group_slots(sc);
            for (gi, pair) in pairs.iter_mut().enumerate() {
                let bound = if self.takes_bound_term(&point, gi) {
                    terms[gi].take()
                } else {
                    None
                };
                let term = self.drawn_group_term(
                    sc,
                    &point.outer,
                    &point.cm,
                    point.channel,
                    gi,
                    point.v,
                    bound,
                );
                pair.push((term, point.prior[gi]));
            }
        }
    }
}
