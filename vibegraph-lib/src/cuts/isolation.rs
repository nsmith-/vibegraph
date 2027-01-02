//! Frixione's photon isolation (hep-ph/9801442), as `cuts.f:1104-1222` applies it.
//!
//! On at any `ptgmin ≠ 0`. Every photon needs `p_T ≥ ptgmin`, and for every
//! partner at a distance `ΔR ≤ R0gamma` from it the transverse momenta of the
//! partners at least as near may add up to at most
//!
//! ```text
//!   χ(ΔR) = epsgamma · p_T^γ · ((1 − cos ΔR) / (1 − cos R0gamma))^|xn|.
//! ```
//!
//! The condition is read against two sets separately: the jet-class legs (gluons
//! and the quarks up to `maxjetflavor`, so a b quark at 4 is in neither) and, at
//! `isoEM = T`, the charged leptons and the other photons. `do_cuts` is not read:
//! a decay product takes part on either side under `cut_decays = F` too. Against the
//! second set `cuts.f` reads the limit at the wrong distance, and so does this module:
//! see [`Isolation::electromagnetic_ok`].
//!
//! **Distance.** `ΔR² = Δφ² + Δη²` in pseudorapidity (`iso_getdr`), where every
//! other separation here is in rapidity. `cuts.f` reads the momenta of the
//! partonic centre of mass. Between massless legs a boost along the beam leaves
//! `Δη` alone; next to a massive one (a tau, a b quark at `maxjetflavor = 5`) it
//! does not, so the momenta are taken to that frame here.
//!
//! `cuts.f` holds `ΔR` in single precision, which moves it by up to 6·10⁻⁸ of its
//! value. A point whose `ΔR` is that near `R0gamma`, or whose sum is that near its
//! limit, can be decided the other way there; it is not reproduced.

use super::{c, transverse, LegInfo, Letter};
use crate::helas::repr::lanewise::Mask;
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::{debug_assert_log_domain, debug_assert_log_domain_all, Real};
use crate::runcard::{ParamValue, RunCard};

/// The compiled isolation of one final state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Isolation {
    /// Indices of the incoming legs, whose sum is the partonic frame.
    incoming: Vec<usize>,
    /// Indices of the photons, never empty.
    photons: Vec<usize>,
    /// Indices of the jet-class legs.
    hadronic: Vec<usize>,
    /// Indices of the photons and charged leptons, empty at `isoEM = F`.
    electromagnetic: Vec<usize>,
    radius: f64,
    /// `|xn|`.
    exponent: f64,
    epsilon: f64,
}

impl Isolation {
    /// The isolation the card asks for, `None` where `ptgmin = 0` or the final
    /// state has no photon. The photons' `ptgmin` itself is a single-leg cut.
    pub(super) fn compile(rc: &RunCard, incoming: &[usize], infos: &[LegInfo]) -> Option<Self> {
        if rc.float("ptgmin") == 0.0 {
            return None;
        }
        let of = |classes: &[Letter]| -> Vec<usize> {
            infos
                .iter()
                .filter(|i| i.letter.is_some_and(|l| classes.contains(&l)))
                .map(|i| i.idx)
                .collect()
        };
        let photons = of(&[Letter::Photon]);
        let em = matches!(rc.get("isoem"), Some(ParamValue::Bool(true)));
        (!photons.is_empty()).then(|| Isolation {
            incoming: incoming.to_vec(),
            photons,
            hadronic: of(&[Letter::Jet]),
            electromagnetic: if em {
                of(&[Letter::Photon, Letter::Lepton])
            } else {
                Vec::new()
            },
            radius: rc.float("r0gamma"),
            exponent: rc.float("xn").abs(),
            epsilon: rc.float("epsgamma"),
        })
    }

    /// Whether the cone keeps the collinear limit of legs `i` and `j` integrable:
    /// one is a photon and the other a partner it is isolated from, inside a cone
    /// of positive radius, with a limit that vanishes at its centre.
    ///
    /// The limit then leaves a partner at distance `ΔR` a share `∝ ΔR^(2|xn|)` of
    /// transverse momentum, which takes the logarithm out of `∫ dΔR²/ΔR²`. At
    /// `xn = 0` it is the same at every distance and a partner of up to `epsgamma`
    /// times the photon's momentum may sit on top of it.
    pub(super) fn regulates(&self, i: usize, j: usize) -> bool {
        let covers = |photon: usize, partner: usize| {
            self.photons.contains(&photon)
                && (self.hadronic.contains(&partner) || self.electromagnetic.contains(&partner))
        };
        self.radius > 0.0
            && (self.exponent > 0.0 || self.epsilon <= 0.0)
            && (covers(i, j) || covers(j, i))
    }

    /// Whether every photon is isolated.
    pub(super) fn ok<F: Real>(&self, momenta: &[LorentzVector<F>]) -> F::Mask {
        let mut total = LorentzVector::<F>::new(F::zero(), F::zero(), F::zero(), F::zero());
        for &i in &self.incoming {
            total = total + momenta[i];
        }
        let root_s = (total.e() * total.e() - total.pz() * total.pz()).sqrt();
        let to_partonic = |p: LorentzVector<F>| {
            let e = (p.e() * total.e() - p.pz() * total.pz()) / root_s;
            let pz = (p.pz() * total.e() - p.e() * total.pz()) / root_s;
            LorentzVector::new(e, p.px(), p.py(), pz)
        };
        let mut ok = F::Mask::splat(true);
        for &photon in &self.photons {
            let gamma = to_partonic(momenta[photon]);
            let near = |set: &[usize]| -> Vec<(F, F)> {
                set.iter()
                    .filter(|&&k| k != photon)
                    .map(|&k| {
                        let p = to_partonic(momenta[k]);
                        (distance(gamma, p), transverse(p))
                    })
                    .collect()
            };
            ok = ok & self.hadronic_ok(transverse(gamma), &near(&self.hadronic));
            if !ok.any() {
                break;
            }
            ok = ok & self.electromagnetic_ok(transverse(gamma), &near(&self.electromagnetic));
            if !ok.any() {
                break;
            }
        }
        ok
    }

    /// `χ(ΔR)` for a photon of transverse momentum `pt`.
    fn limit<F: Real>(&self, pt: F, dr: F) -> F {
        let scale = c::<F>(self.epsilon) * pt;
        if self.exponent == 0.0 {
            return scale;
        }
        let share = (F::one() - dr.cos()) / c::<F>(1.0 - self.radius.cos());
        // A whole exponent by multiplication: a lane pack's `powf` takes its base's
        // logarithm, which at zero distance has none.
        if self.exponent == 1.0 {
            scale * share
        } else if self.exponent == 2.0 {
            scale * share * share
        } else {
            let at_centre = share.le_mask(F::zero());
            // `1 − cos ΔR` is zero or at least an ulp of one, and the cone's own is
            // of order one.
            debug_assert_log_domain(share, !at_centre);
            F::select_with(
                at_centre,
                || F::zero(),
                || scale * share.powf(c::<F>(self.exponent)),
            )
        }
    }

    /// The jet-class partners, `(ΔR, p_T)` each: at every partner inside the cone,
    /// the summed transverse momentum out to its distance against the limit there.
    /// Of partners at one distance every one is held to the sum of them all, which
    /// is the condition on the last of them in a sorted walk and implies the rest.
    fn hadronic_ok<F: Real>(&self, pt: F, near: &[(F, F)]) -> F::Mask {
        self.sums_within(near, |dr| self.limit(pt, dr))
    }

    /// The electromagnetic partners, as `cuts.f` decides them and not as the run
    /// card documents it.
    ///
    /// MadGraph defect, reproduced (`cuts.f:1203-1207`): the partners are sorted by
    /// distance with the photon itself first, at zero, and the loop that compares the
    /// partial sums starts one entry early. The sum out to the nearest partner is so
    /// held to the limit at distance zero, which is zero unless `xn = 0`. Any partner
    /// inside the cone rejects the point, however soft, and no later comparison can
    /// undo that; at `xn = 0` the limit is the same at every distance and the sums
    /// decide. Both are the limit at zero for every partner.
    fn electromagnetic_ok<F: Real>(&self, pt: F, near: &[(F, F)]) -> F::Mask {
        self.sums_within(near, |_| self.limit(pt, F::zero()))
    }

    fn sums_within<F: Real>(&self, near: &[(F, F)], limit: impl Fn(F) -> F) -> F::Mask {
        let mut ok = F::Mask::splat(true);
        for &(dr, _) in near {
            let inside = dr.le_mask(c::<F>(self.radius));
            if !inside.any() {
                continue;
            }
            let sum = near.iter().fold(F::zero(), |sum, &(other, pt)| {
                sum + F::select(other.le_mask(dr), pt, F::zero())
            });
            ok = ok & !(inside & sum.gt_mask(limit(dr)));
        }
        ok
    }
}

/// Pseudorapidity `−ln tan(θ/2)` (`iso_getpseudorap`), written as
/// `± ln((|p⃗| + |p_z|)/p_T)`, which loses nothing to cancellation along either
/// beam. Infinite on the axis.
fn pseudorapidity<F: Real>(p: LorentzVector<F>) -> F {
    let pt = transverse(p);
    let along = p.pz().abs();
    let ratio = ((pt * pt + along * along).sqrt() + along) / pt;
    // At least one, whatever the leg.
    debug_assert_log_domain_all(ratio);
    let eta = ratio.ln();
    F::select(p.pz().lt_mask(F::zero()), -eta, eta)
}

/// `iso_getdr`: `√(Δφ² + Δη²)`, the cosine of `Δφ` clamped only to `[−1, 1]`.
fn distance<F: Real>(a: LorentzVector<F>, b: LorentzVector<F>) -> F {
    let cos = (a.px() * b.px() + a.py() * b.py()) / (transverse(a) * transverse(b));
    let dphi = cos.max(-F::one()).min(F::one()).acos();
    let deta = pseudorapidity(a) - pseudorapidity(b);
    (dphi * dphi + deta * deta).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cuts::tests::stitched_subprocess_in;
    use crate::cuts::{CutError, Cuts, ExternalLeg};

    use crate::ufo::sm::SMRestrict;

    type V = LorentzVector<f64>;

    fn card(text: &str) -> RunCard {
        RunCard::parse(&format!("0 = ptj\n0 = ptl\n0 = drjj\n0 = draa\n{text}")).unwrap()
    }

    /// On the Standard Model with a massless b, whose photon emission is then
    /// collinear-singular too.
    fn compile(process: &str, text: &str) -> Result<Cuts, CutError> {
        let (forced, legs) = stitched_subprocess_in(process, SMRestrict::NoBMass);
        Cuts::compile_with(
            &RunCard::parse(&format!("0.4 = drjj\n{text}")).unwrap(),
            &legs,
            &forced,
        )
    }

    fn refusal(process: &str, text: &str) -> String {
        compile(process, text)
            .expect_err("the collinear photon is open")
            .to_string()
    }

    /// Isolation takes the place of `draj` only where it covers the photon's
    /// partner and its limit vanishes on the photon. With `ptgmin > 0` the card's
    /// own `draj` is dropped, so nothing else closes what it leaves open.
    #[test]
    fn isolation_regulates_only_the_partners_it_covers() {
        let on = "20 = ptgmin\n";
        compile("generate u d > a u d", on).expect("light quarks are in the jet class");
        compile("generate u b > a u b", &format!("{on}5 = maxjetflavor\n"))
            .expect("five flavours put the b there");
        compile("generate u u~ > a e+ e-", &format!("{on}0 = dral\n"))
            .expect("isoEM = T covers the leptons");
        // (process, card, what the refusal must advise, what it must not)
        for (process, extra, advice, never) in [
            (
                "generate u b > a u b",
                "20 = ptb\n0 = drab\n4 = maxjetflavor\n",
                "maxjetflavor = 5",
                "draj",
            ),
            (
                "generate u u~ > a e+ e-",
                "0 = dral\nF = isoEM\n",
                "isoEM = T",
                "draj",
            ),
            (
                "generate u d > a u d",
                "0 = R0gamma\n",
                "R0gamma > 0",
                "draj",
            ),
            ("generate u d > a u d", "0 = xn\n", "xn > 0", "draj"),
        ] {
            let error = refusal(process, &format!("{on}{extra}"));
            assert!(error.contains(advice) && !error.contains(never), "{error}");
        }
        // The separations of the partners isolation leaves out still close them.
        compile(
            "generate u b > a u b",
            &format!("{on}20 = ptb\n0.4 = drab\n4 = maxjetflavor\n"),
        )
        .unwrap();
        compile(
            "generate u u~ > a e+ e-",
            &format!("{on}0.4 = dral\nF = isoEM\n"),
        )
        .unwrap();
        // A limit of zero at every distance lets nothing into the cone.
        compile(
            "generate u d > a u d",
            &format!("{on}0 = xn\n0 = epsgamma\n"),
        )
        .unwrap();
    }

    fn leg(pt: f64, eta: f64, phi: f64) -> V {
        V::new(
            pt * eta.cosh(),
            pt * phi.cos(),
            pt * phi.sin(),
            pt * eta.sinh(),
        )
    }

    /// The outgoing momenta behind two beams that carry their sum along the axis.
    fn point(out: &[V]) -> Vec<V> {
        let e: f64 = out.iter().map(|p| p.e()).sum();
        let pz: f64 = out.iter().map(|p| p.pz()).sum();
        let mut all = vec![
            V::new(0.5 * (e + pz), 0.0, 0.0, 0.5 * (e + pz)),
            V::new(0.5 * (e - pz), 0.0, 0.0, -0.5 * (e - pz)),
        ];
        all.extend(out);
        all
    }

    fn legs(out: &[i32]) -> Vec<ExternalLeg> {
        [2, -2]
            .map(|pdg| ExternalLeg::incoming(pdg, 0.0))
            .into_iter()
            .chain(out.iter().map(|&pdg| ExternalLeg::outgoing(pdg, 0.0)))
            .collect()
    }

    /// The limit `χ` for one parton at `ΔR = 0.2`, for whole, fractional, negative
    /// and zero exponents: a parton just under it passes and one just over fails.
    #[test]
    fn the_limit_follows_the_exponent() {
        let share = (1.0 - 0.2f64.cos()) / (1.0 - 0.4f64.cos());
        for (xn, limit) in [
            (1.0, share),
            (-1.0, share),
            (2.0, share * share),
            (0.5, share.sqrt()),
            (0.0, 1.0),
        ] {
            let text = format!("50 = ptgmin\n{xn} = xn\n0.7 = epsgamma\n");
            let cuts = Cuts::compile(&card(&text), &legs(&[22, 21, 21])).unwrap();
            let passes = |factor: f64| {
                cuts.pass(&point(&[
                    leg(100.0, 0.3, 0.0),
                    leg(70.0 * limit * factor, 0.5, 0.0),
                    leg(80.0, -1.0, 3.0),
                ]))
            };
            assert!(passes(1.0 - 1e-9) && !passes(1.0 + 1e-9), "xn = {xn}");
        }
    }

    /// Two partons at one distance are held to their sum, and one on the photon's
    /// own direction to a limit of zero.
    #[test]
    fn partons_at_one_distance_add_up() {
        let cuts = Cuts::compile(&card("50 = ptgmin\n"), &legs(&[22, 21, 21, 21])).unwrap();
        let share = (1.0 - 0.2f64.cos()) / (1.0 - 0.4f64.cos());
        let passes =
            |a: V, b: V| cuts.pass(&point(&[leg(100.0, 0.0, 0.0), a, b, leg(80.0, -1.0, 3.0)]));
        let at = |x: f64, eta: f64| leg(100.0 * share * x, eta, 0.0);
        assert!(passes(at(0.49, 0.2), at(0.49, -0.2)));
        assert!(!passes(at(0.51, 0.2), at(0.51, -0.2)));
        assert!(!passes(leg(1e-3, 0.0, 0.0), leg(30.0, 2.0, 2.0)));
    }

    /// `ptgmin` holds every photon, one from a decay included, whatever
    /// `cut_decays` says; no other cut of the photon class reaches that one.
    #[test]
    fn a_photon_from_a_decay_is_isolated_and_held_above_ptgmin() {
        let (forced, legs) =
            stitched_subprocess_in("generate u u~ > z g, z > e+ e- a", SMRestrict::Default);
        let text = "30 = ptgmin\nF = cut_decays\n2.5 = etaa\n10 = ptj\n";
        let cuts = Cuts::compile_with(&RunCard::parse(text).unwrap(), &legs, &forced).unwrap();
        let photons: Vec<usize> = (0..legs.len()).filter(|&i| legs[i].pdg == 22).collect();
        assert_eq!(photons.len(), 1);
        let single = cuts.single.iter().find(|s| s.idx == photons[0]).unwrap();
        assert_eq!((single.pt_min, single.eta_max), (30.0, -1.0));
        assert_eq!(cuts.isolation.as_ref().unwrap().photons, photons);
    }
}
