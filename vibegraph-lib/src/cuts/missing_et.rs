//! The missing-transverse-momentum cut, `misset` and `missetmax`.
//!
//! `cuts.f:346-383` sums the momenta of the final-state legs `setcuts.f:235-237`
//! marks `is_a_nu`, which are `|PDG|` 12, 14 and 16 and nothing else, and rejects
//! a point whose sum has a transverse momentum below `misset` or, where
//! `missetmax ≥ 0`, above it. A final state without such a leg is not cut at all
//! (`:370`). The flag `do_cuts` is not read, so a neutrino from a decay counts
//! under `cut_decays = F` too.
//!
//! `pdgs_as_neutrinos` is a run-card entry of this crate's own: further PDG codes
//! to mark the same way, which MadGraph reaches by a line added to `setcuts.f`.
//! The flag is read in three places, so a listed code counts in all of them: here,
//! in the lepton-plus-neutrino mass (`mmnl`, `cuts.f:352`, `:384`) and in the pair
//! transverse momentum (`ptllmin`, `ptllmax`, `setcuts.f:476-478`). It does not
//! touch `do_cuts`: a listed particle below 20 GeV stays open to the cuts a
//! neutrino is exempt from.

use super::{c, transverse, CutError, ExternalLeg, LegInfo, UnmetMinimum};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::Real;
use crate::runcard::RunCard;

/// The run-card entry naming the codes that count beside the neutrinos.
pub(super) const EXTRA_CODES: &str = "pdgs_as_neutrinos";

/// The neutral colourless particles of the Standard Model. MadGraph counts the
/// neutrinos among them and no other, and a card's author means no other by it.
const STANDARD_MODEL_NEUTRALS: &[u32] = &[12, 14, 16, 22, 23, 25];

/// The codes the entry cannot list: the quarks, charged leptons, gluon, photon and
/// W. A jet, lepton or photon is cut by its own class, and a listed one would be
/// counted as seen and as missing at once.
const VISIBLE_CODES: &[u32] = &[1, 2, 3, 4, 5, 6, 11, 13, 15, 21, 22, 24];

/// The `|PDG|` codes that count as missing momentum.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CountedCodes(Vec<u32>);

impl CountedCodes {
    /// The neutrinos, and the codes the card's `pdgs_as_neutrinos` lists
    /// (comma- or space-separated, brackets allowed). A code is a positive number
    /// and stands for the antiparticle too; [`VISIBLE_CODES`] are refused.
    pub(super) fn from_card(rc: &RunCard) -> Result<Self, CutError> {
        let text = rc.get(EXTRA_CODES).map_or("", |v| v.as_str());
        let refuse = |reason: String| CutError::PdgCutRefused {
            field: EXTRA_CODES,
            value: format!("'{text}'"),
            reason,
        };
        let mut codes = vec![12, 14, 16];
        let listed = text.trim().trim_start_matches('[').trim_end_matches(']');
        for word in listed
            .split(|x: char| x == ',' || x.is_whitespace())
            .filter(|w| !w.is_empty())
        {
            let code: u32 = word.parse().ok().filter(|&c| c > 0).ok_or_else(|| {
                refuse(format!(
                    "'{word}' is not a positive PDG code (one code names the particle and \
                     its antiparticle)"
                ))
            })?;
            if VISIBLE_CODES.contains(&code) {
                return Err(refuse(format!(
                    "PDG {code} is a quark, charged lepton, gluon, photon or W, which a \
                     detector sees"
                )));
            }
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
        Ok(CountedCodes(codes))
    }

    pub(super) fn contains(&self, pdg: i32) -> bool {
        self.0.contains(&pdg.unsigned_abs())
    }
}

/// Whether the card sets a missing-momentum bound some event of a collision can
/// fail. A maximum at or above half the beams' summed energy is not one: the missing
/// momentum balances the rest of the final state, so it stays below `√ŝ/2`.
pub(super) fn missing_et_is_set(rc: &RunCard) -> bool {
    let ceiling = 0.5 * (rc.ebeam1 + rc.ebeam2);
    rc.float("misset") > 0.0 || (0.0..ceiling).contains(&rc.float("missetmax"))
}

/// Whether the card's missing-momentum cut rejects nothing on final states of the
/// outgoing PDG codes `finals`: it is set ([`missing_et_is_set`]) and none of the
/// codes counts (`cuts.f:370`).
pub fn missing_et_has_no_leg(
    rc: &RunCard,
    finals: impl IntoIterator<Item = i32>,
) -> Result<bool, CutError> {
    let counted = CountedCodes::from_card(rc)?;
    Ok(missing_et_is_set(rc) && !finals.into_iter().any(|pdg| counted.contains(pdg)))
}

/// Bounds on the transverse momentum of the counted legs' momentum sum.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MissingEtCut {
    /// Indices of the counted final-state legs, never empty.
    members: Vec<usize>,
    /// Indices of the other final-state legs.
    visible: Vec<usize>,
    /// `misset`; at or below zero it rejects nothing.
    min: f64,
    /// `missetmax`; < 0 = inactive.
    pub(super) max: f64,
}

impl MissingEtCut {
    /// The card's cut on this final state, `None` where it sets none or no leg
    /// counts.
    ///
    /// A neutral colourless leg from outside the Standard Model that does not count
    /// is refused while the card sets the cut. MadGraph runs such a card and leaves
    /// the particle out of the sum, which for a dark-matter sample is a cross section
    /// without the cut its author asked for.
    pub(super) fn compile(
        rc: &RunCard,
        legs: &[ExternalLeg],
        infos: &[LegInfo],
    ) -> Result<Option<Self>, CutError> {
        let (min, max) = (rc.float("misset"), rc.float("missetmax"));
        if !(min > 0.0 || max >= 0.0) {
            return Ok(None);
        }
        let unseen = |i: &&LegInfo| {
            legs[i.idx].neutral_colourless
                && !i.counts_as_neutrino
                && !STANDARD_MODEL_NEUTRALS.contains(&i.pdg.unsigned_abs())
        };
        if let Some(leg) = infos.iter().find(unseen).filter(|_| missing_et_is_set(rc)) {
            return Err(CutError::UncountedInvisible { pdg: leg.pdg });
        }
        let (members, visible): (Vec<&LegInfo>, Vec<&LegInfo>) =
            infos.iter().partition(|i| i.counts_as_neutrino);
        let index = |legs: Vec<&LegInfo>| legs.iter().map(|i| i.idx).collect::<Vec<usize>>();
        Ok((!members.is_empty()).then(|| MissingEtCut {
            members: index(members),
            visible: index(visible),
            min,
            max,
        }))
    }

    /// Whether `momenta` pass.
    pub(super) fn ok<F: Real>(&self, momenta: &[LorentzVector<F>]) -> F::Mask {
        let mut sum = LorentzVector::<F>::new(F::zero(), F::zero(), F::zero(), F::zero());
        for &i in &self.members {
            sum = sum + momenta[i];
        }
        let met = transverse(sum);
        let low = met.lt_mask(c::<F>(self.min));
        if self.max >= 0.0 {
            !(low | met.gt_mask(c::<F>(self.max)))
        } else {
            !low
        }
    }

    /// Whether a point without any transverse momentum fails.
    pub(super) fn has_min(&self) -> bool {
        self.min > 0.0
    }

    /// The minimum no point passes: with every outgoing leg counted the sum is the
    /// whole final state, whose transverse momentum is zero.
    pub(super) fn unmet(&self) -> Option<UnmetMinimum> {
        (self.has_min() && self.visible.is_empty()).then_some(UnmetMinimum {
            cut: "misset",
            value: self.min,
            needed: 1,
            members: 0,
            class: "particle that does not count as missing momentum",
        })
    }

    /// A lower bound on ŝ (GeV²) from `misset`, zero where it implies none.
    ///
    /// In the partonic centre of mass the counted legs and the others carry
    /// opposite transverse momenta of size `p_T ≥ misset`. A set of legs of masses
    /// `m_i` has `Σ E_i ≥ Σ √(p_Ti² + m_i²) ≥ √(p_T² + (Σ m_i)²)`, the last step
    /// being the triangle inequality in the plane of `(p_T, m)`, and `√ŝ` is the
    /// sum of the two sets' energies.
    pub(super) fn shat_floor(&self, legs: &[ExternalLeg]) -> f64 {
        if !self.has_min() || self.visible.is_empty() {
            return 0.0;
        }
        let energy = |set: &[usize]| {
            let mass: f64 = set.iter().map(|&i| legs[i].mass.max(0.0)).sum();
            self.min.hypot(mass)
        };
        (energy(&self.members) + energy(&self.visible)).powi(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cuts::Cuts;

    type V = LorentzVector<f64>;

    fn card(text: &str) -> RunCard {
        RunCard::parse(&format!("6500 = ebeam1\n6500 = ebeam2\n0 = ptl\n{text}")).unwrap()
    }

    /// `u u~` into `out`, each a PDG code and a mass.
    fn legs(out: &[(i32, f64)]) -> Vec<ExternalLeg> {
        [2, -2]
            .map(|pdg| ExternalLeg::incoming(pdg, 0.0))
            .into_iter()
            .chain(out.iter().map(|&(pdg, m)| ExternalLeg::outgoing(pdg, m)))
            .collect()
    }

    /// A momentum of transverse components `px`, `py` and longitudinal `pz`.
    fn leg(px: f64, py: f64, pz: f64, mass: f64) -> V {
        let e = (px * px + py * py + pz * pz + mass * mass).sqrt();
        V::new(e, px, py, pz)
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

    const CHI: i32 = 1000022;

    /// The sum is a vector sum: two neutrinos of 100 GeV back to back are no
    /// missing momentum, and both bounds keep a point at the bound.
    #[test]
    fn the_neutrinos_momenta_add_as_vectors() {
        let set = legs(&[(12, 0.0), (-12, 0.0), (21, 0.0)]);
        let cuts = Cuts::compile(&card("50 = misset\n80 = missetmax\n0 = ptj\n"), &set).unwrap();
        let met = |x: f64| {
            point(&[
                leg(100.0 + x, 0.0, 30.0, 0.0),
                leg(-100.0, 0.0, -5.0, 0.0),
                leg(-x, 0.0, 12.0, 0.0),
            ])
        };
        assert!(!cuts.pass(&met(0.0)));
        assert!(!cuts.pass(&met(49.999)));
        assert!(cuts.pass(&met(50.0)));
        assert!(cuts.pass(&met(80.0)));
        assert!(!cuts.pass(&met(80.001)));
    }

    /// `cuts.f:370` tests nothing without a neutrino.
    #[test]
    fn a_final_state_without_a_counted_leg_is_not_cut() {
        let idle = |text: &str, finals: &[i32]| {
            missing_et_has_no_leg(&card(text), finals.iter().copied()).unwrap()
        };
        assert!(idle("50 = misset\n", &[11, -11, 1000022]));
        assert!(!idle("50 = misset\n", &[11, -12]));
        assert!(!idle(
            "50 = misset\n1000022 = pdgs_as_neutrinos\n",
            &[1000022]
        ));
        assert!(!idle("", &[11, -11]));
        let set = legs(&[(11, 0.0), (-11, 0.0)]);
        let plain = Cuts::compile(&card(""), &set).unwrap();
        for text in ["50 = misset\n", "0 = missetmax\n"] {
            assert_eq!(Cuts::compile(&card(text), &set).unwrap(), plain, "{text}");
        }
    }

    /// An unset or unbindable bound is off; a maximum of zero is a bound.
    #[test]
    fn which_values_are_bounds() {
        assert!(missing_et_is_set(&card("1 = misset\n")));
        assert!(missing_et_is_set(&card("0 = missetmax\n")));
        assert!(missing_et_is_set(&card("6499.9 = missetmax\n")));
        for text in [
            "",
            "-1 = misset\n",
            "6500 = missetmax\n",
            "1e5 = missetmax\n",
        ] {
            assert!(!missing_et_is_set(&card(text)), "{text}");
        }
    }

    /// A listed code counts, with its antiparticle, in all three places the flag is
    /// read, and stays open to the cuts neutrinos are exempt from.
    #[test]
    fn a_listed_code_counts_wherever_the_flag_is_read() {
        let set = legs(&[(CHI, 5.0), (-CHI, 5.0), (21, 0.0)]);
        let listed = |cut: &str| {
            Cuts::compile(
                &card(&format!(
                    "{cut}[1000022, 52] = pdgs_as_neutrinos\n0 = ptj\n"
                )),
                &set,
            )
            .unwrap()
        };
        // Missing momentum 30, pair momentum 30, pair mass √(4·5² + 4·40²) at pz = 0.
        let p = point(&[
            leg(15.0, 40.0, 0.0, 5.0),
            leg(15.0, -40.0, 0.0, 5.0),
            leg(-30.0, 0.0, 0.0, 0.0),
        ]);
        let mass = (4.0_f64 * (25.0 + 1600.0)).sqrt();
        for (name, value) in [("misset", 30.0), ("ptllmin", 30.0), ("mmnl", mass)] {
            let at = |x: f64| listed(&format!("{x} = {name}\n")).pass(&p);
            assert!(at(value * 0.999) && !at(value * 1.001), "{name}");
        }
        let pdg_cut = Cuts::compile(
            &card("{1000022: 42} = pt_min_pdg\n1000022 = pdgs_as_neutrinos\n0 = ptj\n"),
            &set,
        )
        .unwrap();
        assert!(pdg_cut.pass(&p));
        assert!(!pdg_cut.pass(&point(&[
            leg(15.0, 30.0, 0.0, 5.0),
            leg(15.0, -30.0, 0.0, 5.0),
            leg(-30.0, 0.0, 0.0, 0.0),
        ])));
    }

    #[test]
    fn the_entry_refuses_what_is_no_code_of_an_unseen_particle() {
        for text in ["-52", "0", "x", "1.5", "22", "[52, 5]", "24", "11"] {
            let error = Cuts::compile(
                &card(&format!("{text} = pdgs_as_neutrinos\n")),
                &legs(&[(12, 0.0), (-12, 0.0)]),
            )
            .unwrap_err();
            assert!(error.to_string().contains("pdgs_as_neutrinos"), "{error}");
        }
        for text in ["[]", "52 53", "52,1000022", "12"] {
            CountedCodes::from_card(&card(&format!("{text} = pdgs_as_neutrinos\n"))).unwrap();
        }
    }

    /// A neutral colourless particle beyond the Standard Model is refused by name
    /// where a bound is set and the card does not list it, beside neutrinos too; a
    /// Z, a Higgs or a charged or coloured particle is not.
    #[test]
    fn an_unseen_particle_that_does_not_count_is_refused() {
        let with = |pdg: i32| {
            let mut set = legs(&[(12, 0.0), (-12, 0.0), (pdg, 90.0), (21, 0.0)]);
            set[4] = set[4].with_neutral_colourless(true);
            set
        };
        let error = Cuts::compile(&card("50 = misset\n"), &with(-CHI)).unwrap_err();
        assert!(matches!(
            error,
            CutError::UncountedInvisible { pdg: -1000022 }
        ));
        let text = error.to_string();
        assert!(text.contains("1000022 = pdgs_as_neutrinos"), "{text}");
        assert!(Cuts::compile(&card("50 = missetmax\n"), &with(CHI)).is_err());
        Cuts::compile(
            &card("50 = misset\n1000022 = pdgs_as_neutrinos\n"),
            &with(CHI),
        )
        .expect("listed, it counts");
        for text in ["", "-1 = misset\n", "1e5 = missetmax\n"] {
            Cuts::compile(&card(text), &with(CHI)).expect("no bound, nothing to miss");
        }
        for pdg in [23, 25] {
            Cuts::compile(&card("50 = misset\n"), &with(pdg)).expect("a Standard Model particle");
        }
        let mut charged = with(CHI);
        charged[4] = charged[4].with_neutral_colourless(false);
        Cuts::compile(&card("50 = misset\n"), &charged).expect("a visible particle");
    }

    /// The ŝ floor is attained: the counted and the other legs back to back at
    /// `pz = 0`, each side at rest within itself.
    #[test]
    fn the_shat_floor_is_reached_and_never_passed() {
        let set = legs(&[(CHI, 97.0), (CHI, 97.0), (24, 80.4)]);
        let text = "150 = misset\n1000022 = pdgs_as_neutrinos\n";
        let cuts = Cuts::compile(&card(text), &set).unwrap();
        let touching = point(&[
            leg(75.0, 0.0, 0.0, 97.0),
            leg(75.0, 0.0, 0.0, 97.0),
            leg(-150.0, 0.0, 0.0, 80.4),
        ]);
        assert!(cuts.pass(&touching));
        let shat = (touching[0] + touching[1]).m2();
        assert!((cuts.shat_min() / shat - 1.0).abs() < 1e-12);
        // Unequal sharing, or longitudinal motion, costs energy.
        for (x, z) in [(60.0, 0.0), (75.0, 40.0)] {
            let p = point(&[
                leg(x, 0.0, z, 97.0),
                leg(150.0 - x, 0.0, 0.0, 97.0),
                leg(-150.0, 0.0, 0.0, 80.4),
            ]);
            assert!(cuts.pass(&p) && (p[0] + p[1]).m2() > cuts.shat_min());
        }
    }

    /// With every outgoing leg counted nothing passes, and the filter says so.
    #[test]
    fn neutrinos_alone_cannot_pass_a_minimum() {
        let cuts = Cuts::compile(&card("20 = misset\n"), &legs(&[(12, 0.0), (-12, 0.0)])).unwrap();
        assert_eq!(cuts.unmet_minimum().unwrap().cut, "misset");
        assert!(cuts.rejects_zero_transverse_momentum());
        let maximum =
            Cuts::compile(&card("20 = missetmax\n"), &legs(&[(12, 0.0), (-12, 0.0)])).unwrap();
        assert_eq!(maximum.unmet_minimum(), None);
        assert!(!maximum.rejects_zero_transverse_momentum());
    }
}
