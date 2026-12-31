//! Accept/reject on an integrand of both signs whose integrals are known in
//! closed form, and on its modulus.

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::{ChannelIntegrand, MaxRule, Unweighter};
use crate::vegas::VegasGrid;

/// One channel of [`SignedRegions`]: `positive·(x − cut)·(½ + y)` above
/// `x = cut` and `−negative·(cut − x)` below it.
#[derive(Clone, Copy)]
pub(crate) struct Region {
    pub(crate) positive: f64,
    pub(crate) negative: f64,
    pub(crate) cut: f64,
}

/// A sum of [`Region`]s, one per channel, over the unit square, or its modulus.
///
/// Built from sums and products alone, so its values, and the points accepted on
/// them, do not depend on a platform's elementary functions.
#[derive(Clone)]
pub(crate) struct SignedRegions {
    pub(crate) regions: Vec<Region>,
    pub(crate) modulus: bool,
}

impl SignedRegions {
    /// Two channels: one of net integral `+0.71`, one of `−0.12`.
    pub(crate) fn standard() -> Self {
        SignedRegions {
            regions: vec![
                Region {
                    positive: 4.0,
                    negative: 6.0,
                    cut: 0.3,
                },
                Region {
                    positive: 3.0,
                    negative: 2.0,
                    cut: 0.6,
                },
            ],
            modulus: false,
        }
    }
}

impl ChannelIntegrand for SignedRegions {
    fn channel_count(&self) -> usize {
        self.regions.len()
    }
    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        2
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let r = self.regions[channel];
        if u[0] >= r.cut {
            r.positive * (u[0] - r.cut) * (0.5 + u[1])
        } else if self.modulus {
            r.negative * (r.cut - u[0])
        } else {
            -r.negative * (r.cut - u[0])
        }
    }
}

pub(crate) fn flat_grids(integrand: &SignedRegions) -> Vec<VegasGrid> {
    (0..integrand.channel_count())
        .map(|_| VegasGrid::new(2, 50, 0.0))
        .collect()
}

pub(crate) fn scanned(
    integrand: &SignedRegions,
    draws: usize,
    seed: u64,
    rule: MaxRule,
) -> Unweighter {
    let grids = flat_grids(integrand);
    Unweighter::scan_with(integrand, grids.iter().map(|g| (g, draws)), seed, rule)
}

/// The closed-form integrals of a [`SignedRegions`], by the sign of the integrand,
/// each a modulus.
#[derive(Clone, Copy, Default)]
pub(crate) struct Exact {
    /// `[∫f₊, ∫f₋]`.
    pub(crate) sigma: [f64; 2],
    /// `[∫x f₊, ∫x f₋]`.
    x: [f64; 2],
    /// `[∫y f₊, ∫y f₋]`.
    y: [f64; 2],
}

impl Exact {
    pub(crate) fn net(&self) -> f64 {
        self.sigma[0] - self.sigma[1]
    }
    pub(crate) fn modulus(&self) -> f64 {
        self.sigma[0] + self.sigma[1]
    }
    pub(crate) fn negative_share(&self) -> f64 {
        self.sigma[1] / self.modulus()
    }
    /// The signed means `[∫x f/∫f, ∫y f/∫f]`.
    pub(crate) fn means(&self) -> [f64; 2] {
        [self.x, self.y].map(|o| (o[0] - o[1]) / self.net())
    }
}

/// The integrals of `regions` summed.
///
/// `∫(½ + y)dy = 1` and `∫y(½ + y)dy = 7/12`; over `x`, `∫(x − c)` and `∫x(x − c)` on
/// `[c, 1]` are `(1 − c)²/2` and `1/3 − c/2 + c³/6`, and `∫(c − x)` and `∫x(c − x)` on
/// `[0, c]` are `c²/2` and `c³/6`.
pub(crate) fn exact(regions: &[Region]) -> Exact {
    let mut out = Exact::default();
    for r in regions {
        let c = r.cut;
        let sigma = [
            r.positive * (1.0 - c) * (1.0 - c) / 2.0,
            r.negative * c * c / 2.0,
        ];
        out.sigma[0] += sigma[0];
        out.sigma[1] += sigma[1];
        out.x[0] += r.positive * (1.0 / 3.0 - c / 2.0 + c * c * c / 6.0);
        out.x[1] += r.negative * c * c * c / 6.0;
        out.y[0] += sigma[0] * 7.0 / 12.0;
        out.y[1] += sigma[1] / 2.0;
    }
    out
}

/// Holds independent estimates `(value, error)` of `exact`, one per seed, to it:
/// the unweighted mean within four of its errors, and the scatter about `exact`
/// at a χ²/dof between 0.1 and 3, the bounds ten seeds leave about once in a
/// thousand draws on either side.
pub(crate) fn assert_seeds_agree(what: &str, estimates: &[(f64, f64)], exact: f64) {
    let n = estimates.len() as f64;
    assert!(estimates.len() >= 5, "{what}: {n} seeds");
    let mean = estimates.iter().map(|e| e.0).sum::<f64>() / n;
    let err = estimates.iter().map(|e| e.1 * e.1).sum::<f64>().sqrt() / n;
    let chi2 = estimates
        .iter()
        .map(|(v, e)| ((v - exact) / e).powi(2))
        .sum::<f64>()
        / n;
    assert!(
        (mean - exact).abs() < 4.0 * err,
        "{what}: mean {mean} ± {err} over {n} seeds against {exact}"
    );
    assert!(
        chi2 > 0.1 && chi2 < 3.0,
        "{what}: χ²/dof {chi2} over {n} seeds against {exact}"
    );
}

/// The mean of `n` draws of which these are the non-zero ones, times `unit`, and
/// its standard error.
fn estimate(unit: f64, sum: f64, squares: f64, n: f64) -> (f64, f64) {
    let mean = sum / n;
    (unit * mean, unit * ((squares / n - mean * mean) / n).sqrt())
}

/// What the pass gives at one seed on a non-negative integrand whose points it
/// accepts by `w > 0` and `w/w_max` alone, with no notion of a sign.
struct Pinned {
    seed: u64,
    total_w_max: f64,
    trials: u64,
    overweight: u64,
    weight_sum: f64,
    /// `Σᵢ (i mod 7 + 1)·(xᵢ + 2yᵢ + 4·channelᵢ)` over the accepted points in
    /// order, which moves if any point changes or two swap places.
    coordinates: f64,
}

const PINNED: [Pinned; 5] = [
    Pinned {
        seed: 1,
        total_w_max: 4.375871854886979,
        trials: 4887,
        overweight: 157,
        weight_sum: 2019.6800766005977,
        coordinates: 23677.863158481945,
    },
    Pinned {
        seed: 2,
        total_w_max: 4.285076133407818,
        trials: 4626,
        overweight: 201,
        weight_sum: 2026.2001931800432,
        coordinates: 23623.72740201408,
    },
    Pinned {
        seed: 3,
        total_w_max: 4.399976372632304,
        trials: 4908,
        overweight: 119,
        weight_sum: 2012.6313980059563,
        coordinates: 24545.415663942204,
    },
    Pinned {
        seed: 4,
        total_w_max: 4.3538996170078015,
        trials: 4741,
        overweight: 183,
        weight_sum: 2021.6569908578122,
        coordinates: 23328.071409144486,
    },
    Pinned {
        seed: 5,
        total_w_max: 4.372246227026075,
        trials: 4765,
        overweight: 167,
        weight_sum: 2019.0179474726142,
        coordinates: 24162.37595748421,
    },
];

fn pinned_pass(seed: u64) -> Pinned {
    let integrand = SignedRegions {
        modulus: true,
        ..SignedRegions::standard()
    };
    let mut pass = scanned(&integrand, 2_000, seed, MaxRule::default());
    let mut rng = ChaCha8Rng::seed_from_u64(seed + 1_000);
    let (mut weight_sum, mut coordinates) = (0.0, 0.0);
    for i in 0..2_000 {
        let p = pass
            .next_event(&integrand, &mut rng, 10_000)
            .expect("an event within the budget");
        weight_sum += p.weight;
        coordinates += (i % 7 + 1) as f64 * (p.u[0] + 2.0 * p.u[1] + 4.0 * p.channel as f64);
    }
    Pinned {
        seed,
        total_w_max: pass.total_w_max(),
        trials: pass.stats().trials,
        overweight: pass.stats().overweight,
        weight_sum,
        coordinates,
    }
}

/// On an integrand that is never negative the pass gives, seed for seed, the
/// maxima, trials, points and weights of one that reads `w` itself ([`Pinned`]).
///
/// Catches a changed draw order, a maximum or an acceptance read off anything
/// but `w`, and a point gained or lost. The tolerances are rounding's; blind to a
/// change that only a negative value would show.
#[test]
fn a_non_negative_integrand_gives_the_pinned_points() {
    let close = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-11;
    for want in &PINNED {
        let got = pinned_pass(want.seed);
        assert_eq!(got.trials, want.trials, "seed {}", want.seed);
        assert_eq!(got.overweight, want.overweight, "seed {}", want.seed);
        assert!(close(got.total_w_max, want.total_w_max));
        assert!(close(got.weight_sum, want.weight_sum));
        assert!(close(got.coordinates, want.coordinates));
    }
}

/// A signed integrand is unweighted as its modulus is: at each seed the same
/// maxima bit for bit, the same trials accepted at the same points, and the same
/// weights but for the sign, which is the integrand's at the point.
///
/// Catches a maximum taken over `w` instead of `|w|` (the last channel's
/// negative values are its largest by far), an acceptance that treats the signs
/// differently, and a sign dropped or flipped. Blind to an error the modulus pass
/// shares, which the pinned points and the closed forms are for.
#[test]
fn a_signed_integrand_is_unweighted_as_its_modulus() {
    let mut signed = SignedRegions::standard();
    signed.regions.push(Region {
        positive: 0.5,
        negative: 8.0,
        cut: 0.7,
    });
    let modulus = SignedRegions {
        modulus: true,
        ..signed.clone()
    };
    for rule in [MaxRule::default(), MaxRule::Extremum] {
        for seed in 1..=5 {
            let mut a = scanned(&signed, 2_000, seed, rule);
            let mut b = scanned(&modulus, 2_000, seed, rule);
            let bits = |w: Vec<f64>| w.into_iter().map(f64::to_bits).collect::<Vec<_>>();
            assert_eq!(bits(a.w_max()), bits(b.w_max()), "seed {seed}, {rule:?}");
            assert_eq!(a.total_w_peak().to_bits(), b.total_w_peak().to_bits());
            let mut rng_a = ChaCha8Rng::seed_from_u64(seed);
            let mut rng_b = rng_a.clone();
            for _ in 0..20_000 {
                let (p, q) = (a.trial(&signed, &mut rng_a), b.trial(&modulus, &mut rng_b));
                assert_eq!(p.is_some(), q.is_some());
                let (Some(p), Some(q)) = (p, q) else { continue };
                assert_eq!((p.channel, &p.u), (q.channel, &q.u));
                let negative = p.u[0] < signed.regions[p.channel].cut;
                assert_eq!(p.weight, if negative { -q.weight } else { q.weight });
            }
            let (s, t) = (a.stats(), b.stats());
            assert_eq!(s.accepted, t.accepted);
            assert_eq!(s.vanishing, t.vanishing);
            assert_eq!(s.ratio_sum.to_bits(), t.ratio_sum.to_bits());
            assert_eq!(s.excess_share().to_bits(), t.excess_share().to_bits());
            assert_eq!((t.accepted_negative, t.negative_weight_share()), (0, 0.0));
            assert_eq!(b.sigma_from_events(), b.sigma_abs_from_events());
            assert!((a.sigma_abs_from_events() / b.sigma_from_events() - 1.0).abs() < 1e-12);
        }
    }
}

/// The unweighted sample of a signed integrand against its closed forms, over ten
/// seeds: the signed integral, off the events and off every trial, the integral of
/// the modulus, the signed means of both coordinates, and the negative share, off
/// the trials and, where no trial is above its maximum, as a fraction of the
/// events.
///
/// A mean `ō` is tested as `∫(o − ō)f = 0`, which has a plain statistical error
/// where a quotient of two sums does not. Catches a dropped sign (σ would be the
/// modulus's integral), a lost negative region, and overweights kept at the wrong
/// weight. Blind to a wrong statement about which *seed* gives which points.
#[test]
fn a_signed_sample_reproduces_the_closed_forms() {
    let integrand = SignedRegions::standard();
    let want = exact(&integrand.regions);
    let means = want.means();
    let trials = 100_000;
    let n = trials as f64;
    for (rule, safety) in [(MaxRule::default(), 1.0), (MaxRule::Extremum, 1.5)] {
        let (mut sigma, mut modulus, mut share) = (Vec::new(), Vec::new(), Vec::new());
        let (mut centred, mut fraction) = ([Vec::new(), Vec::new()], Vec::new());
        let mut from_trials = Vec::new();
        for seed in 1..=10 {
            let mut pass = scanned(&integrand, 2_000, seed, rule);
            pass.scale_maxima(safety);
            let mut rng = ChaCha8Rng::seed_from_u64(0x51 + seed);
            // Σ and Σ² of w, |w|, w(x − x̄), w(y − ȳ).
            let mut sums = [(0.0, 0.0); 4];
            for _ in 0..trials {
                let Some(p) = pass.trial(&integrand, &mut rng) else {
                    continue;
                };
                let w = p.weight;
                let terms = [w, w.abs(), w * (p.u[0] - means[0]), w * (p.u[1] - means[1])];
                for (s, t) in sums.iter_mut().zip(terms) {
                    s.0 += t;
                    s.1 += t * t;
                }
            }
            let [w, abs, x, y] = sums.map(|(s, q)| estimate(pass.total_w_max(), s, q, n));
            assert!((pass.sigma_from_events() / w.0 - 1.0).abs() < 1e-9);
            assert!((pass.sigma_abs_from_events() / abs.0 - 1.0).abs() < 1e-9);
            sigma.push(w);
            modulus.push(abs);
            centred[0].push(x);
            centred[1].push(y);
            // The trials' estimate has the smaller variance, so its own error is
            // below the events'; only its mean is held to them.
            from_trials.push(pass.sigma_from_trials());
            let s = pass.stats();
            let f = want.negative_share();
            let accepted = s.accepted as f64;
            share.push(s.negative_weight_share());
            assert!((s.negative_weight_share() + s.positive_weight_share() - 1.0).abs() < 1e-12);
            fraction.push((
                s.negative_event_fraction(),
                (f * (1.0 - f) / accepted).sqrt(),
            ));
            assert_eq!(s.overweight == 0, safety > 1.0);
        }
        assert_seeds_agree("σ from events", &sigma, want.net());
        assert_seeds_agree("∫|f| from events", &modulus, want.modulus());
        assert_seeds_agree("∫(x − x̄)f", &centred[0], 0.0);
        assert_seeds_agree("∫(y − ȳ)f", &centred[1], 0.0);
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let err = sigma.iter().map(|e| e.1 * e.1).sum::<f64>().sqrt() / sigma.len() as f64;
        assert!((mean(&from_trials) - want.net()).abs() < 4.0 * err);
        let share_err = 4.0 * err / want.modulus();
        assert!((mean(&share) - want.negative_share()).abs() < share_err);
        if safety > 1.0 {
            assert_seeds_agree("negative fraction", &fraction, want.negative_share());
        }
    }
}

/// An integrand that keeps no negative value is sampled on its positive part: no
/// event is negative, and σ is `∫f₊`.
///
/// Catches a scan or a trial that reads the modulus without asking. Blind to
/// which integrands ask for it.
#[test]
fn an_integrand_may_refuse_its_negative_values() {
    struct PositivePart(SignedRegions);
    impl ChannelIntegrand for PositivePart {
        fn channel_count(&self) -> usize {
            self.0.channel_count()
        }
        fn channel_grid_ndim(&self, channel: usize) -> usize {
            self.0.channel_grid_ndim(channel)
        }
        fn keeps_negative_values(&self) -> bool {
            false
        }
        fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
            self.0.value_in_channel(channel, u)
        }
    }
    let integrand = PositivePart(SignedRegions::standard());
    let want = exact(&integrand.0.regions);
    let grids = flat_grids(&integrand.0);
    let mut sigma = Vec::new();
    for seed in 1..=10 {
        let draws = grids.iter().map(|g| (g, 2_000));
        let mut pass = Unweighter::scan_with(&integrand, draws, seed, MaxRule::Extremum);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let (mut sum, mut squares) = (0.0, 0.0);
        for _ in 0..50_000 {
            if let Some(p) = pass.trial(&integrand, &mut rng) {
                assert!(p.weight > 0.0 && p.u[0] >= integrand.0.regions[p.channel].cut);
                sum += p.weight;
                squares += p.weight * p.weight;
            }
        }
        assert_eq!(pass.stats().accepted_negative, 0);
        assert!(pass.stats().vanishing > 0);
        sigma.push(estimate(pass.total_w_max(), sum, squares, 50_000.0));
    }
    assert_seeds_agree("∫f₊", &sigma, want.sigma[0]);
}
