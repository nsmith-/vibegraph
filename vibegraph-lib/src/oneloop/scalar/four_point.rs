//! The four-point integral with massless propagators.

use std::f64::consts::PI;

use num_complex::Complex64;

use super::dilog::li2_one_minus;
use super::{log_over_one_minus, segment_mean, unsupported, ClosedForm};
use crate::oneloop::laurent::Laurent;
use crate::oneloop::ScalarIntegralError;

/// The pairs of propagators the six invariants belong to, in the order of
/// [`crate::oneloop::ScalarIntegrals::d0`].
pub(super) const PAIRS: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 3), (0, 3), (0, 2), (1, 3)];

/// The box kinematics of EZ sec. 4.4: `p₁² … p₄²` are the legs in cyclic order,
/// `s = s₁₂`, `t = s₂₃`.
struct Legs {
    p2: f64,
    p3: f64,
    p4: f64,
    s: f64,
    t: f64,
}

impl ClosedForm {
    /// `D_0` with massless propagators.
    ///
    /// The Feynman-parameter integral depends on the invariants through
    /// `Σ a_j a_k p_jk`, which is symmetric under every permutation of the
    /// propagators, so the set of vanishing invariants alone selects the
    /// formula and any permutation that brings it to that formula's pattern
    /// will do.
    pub(super) fn four_point(&self, invariants: [f64; 6]) -> Result<Laurent, ScalarIntegralError> {
        let refuse = |reason: &str| {
            Err(unsupported(
                "D0",
                format!("{reason} (invariants {invariants:?})"),
            ))
        };
        if invariants.iter().all(|&x| x == 0.0) {
            return Ok(Laurent::ZERO);
        }
        if invariants.iter().all(|&x| x != 0.0) {
            return refuse("four off-shell legs");
        }
        let on_shell = |zero: &'static [usize]| canonical(invariants, zero);

        // Indices into the invariants: legs p₁² … p₄² are 0 … 3, s is 4, t is 5.
        let series = if let Some(k) = on_shell(&[0, 1, 2, 3]) {
            self.box_massless(k)
        } else if let Some(k) = on_shell(&[0, 1, 2]) {
            self.box_one_leg(k)
        } else if let Some(k) = on_shell(&[0, 1]) {
            self.box_two_adjacent_legs(k)
        } else {
            let k = match on_shell(&[0, 2]) {
                Some(k) => k,
                None => match on_shell(&[0]) {
                    Some(k) => k,
                    None => {
                        return refuse(
                            "degenerate kinematics: the light-like separations between \
                             propagators contain a triangle or a three-pointed star",
                        )
                    }
                },
            };
            let sheet = (self.log(k.p2) + self.log(k.p4) - self.log(k.s) - self.log(k.t)).im;
            if k.s * k.t == k.p2 * k.p4 && sheet != 0.0 {
                return refuse("on the leading Landau singularity");
            }
            if k.p3 == 0.0 {
                self.box_two_opposite_legs(k)
            } else {
                self.box_three_legs(k)
            }
        };
        Ok(series)
    }

    /// EZ box 1.
    fn box_massless(&self, k: Legs) -> Laurent {
        let (ls, lt) = (self.log(k.s), self.log(k.t));
        Laurent {
            double_pole: 4.0.into(),
            single_pole: (ls + lt) * -2.0,
            finite: ls * lt * 2.0 - PI * PI,
        } * (1.0 / (k.s * k.t))
    }

    /// EZ box 2, `p₄² ≠ 0`.
    fn box_one_leg(&self, k: Legs) -> Laurent {
        let (ls, lt, l4) = (self.log(k.s), self.log(k.t), self.log(k.p4));
        Laurent {
            double_pole: 2.0.into(),
            single_pole: (ls + lt - l4) * -2.0,
            finite: ls * lt * 2.0
                - l4 * l4
                - (self.li2_ratio(k.p4, k.s) + self.li2_ratio(k.p4, k.t)) * 2.0
                - PI * PI / 3.0,
        } * (1.0 / (k.s * k.t))
    }

    /// EZ box 4 (eq. (box4)), `p₃², p₄² ≠ 0`: the "hard" two-mass box.
    fn box_two_adjacent_legs(&self, k: Legs) -> Laurent {
        let (ls, lt) = (self.log(k.s), self.log(k.t));
        let (l3, l4) = (self.log(k.p3), self.log(k.p4));
        let soft = l3 + l4 - ls;
        Laurent {
            double_pole: 1.0.into(),
            single_pole: l3 + l4 - ls - lt * 2.0,
            finite: ls * lt * 2.0 - l3 * l3 - l4 * l4 + soft * soft * 0.5
                - (self.li2_ratio(k.p3, k.t) + self.li2_ratio(k.p4, k.t)) * 2.0,
        } * (1.0 / (k.s * k.t))
    }

    /// EZ box 3 (eq. (box3)), `p₂², p₄² ≠ 0`: the "easy" two-mass box.
    fn box_two_opposite_legs(&self, k: Legs) -> Laurent {
        let (ls, lt) = (self.log(k.s), self.log(k.t));
        let l2 = self.log(k.p2);
        self.over_landau(
            &k,
            2.0,
            |l4| {
                ls * lt * 2.0
                    - l2 * l2
                    - l4 * l4
                    - (self.li2_ratio(k.p2, k.s) + self.li2_ratio(k.p2, k.t)) * 2.0
                    - (self.li2_ratio(k.p4, k.s) + self.li2_ratio(k.p4, k.t)) * 2.0
            },
            |x, l| l * -2.0 / x - (log_slope(x, k.s, l - ls) + log_slope(x, k.t, l - lt)) * 2.0,
        )
    }

    /// EZ box 5 (eq. (box5)), `p₂², p₃², p₄² ≠ 0`.
    fn box_three_legs(&self, k: Legs) -> Laurent {
        let (ls, lt) = (self.log(k.s), self.log(k.t));
        let (l2, l3) = (self.log(k.p2), self.log(k.p3));
        let soft_t = l2 + l3 - lt;
        self.over_landau(
            &k,
            1.0,
            |l4| {
                let soft_s = l3 + l4 - ls;
                ls * lt * 2.0 - l2 * l2 - l3 * l3 - l4 * l4
                    + (soft_t * soft_t + soft_s * soft_s) * 0.5
                    - (self.li2_ratio(k.p2, k.s) + self.li2_ratio(k.p4, k.t)) * 2.0
            },
            |x, l| (l3 - ls - l) / x - log_slope(x, k.t, l - lt) * 2.0,
        )
    }

    /// The boxes whose prefactor is `1/(s t − p₂² p₄²)`: with
    /// `r = p₂² p₄²/(s t)`, the series
    ///
    /// ```text
    /// [ pole · ln r/ε + rest(ln(−p₄²)) + 2 Li₂(1 − r) ] / (s t − p₂² p₄²).
    /// ```
    ///
    /// On the principal sheet of `ln r` the bracket vanishes at `r = 1`. Close
    /// to it the constant is evaluated as a divided difference in `p₄²`, from
    /// the zero `p₄² = s t/p₂²`, with `slope(p₄², ln(−p₄²))` the derivative of
    /// `rest`; EZ give the same limit as an expansion after eqs. (box3) and
    /// (box5). On the other sheets `r = 1` is a singularity of the integral.
    fn over_landau(
        &self,
        k: &Legs,
        pole: f64,
        rest: impl Fn(Complex64) -> Complex64,
        slope: impl Fn(f64, Complex64) -> Complex64,
    ) -> Laurent {
        let l4 = self.log(k.p4);
        let log_r = self.log(k.p2) + l4 - self.log(k.s) - self.log(k.t);
        let st = k.s * k.t;
        let p2p4 = k.p2 * k.p4;
        let gap = st - p2p4;
        let single_pole = log_over_one_minus(p2p4, st, log_r) * (pole / st);
        let finite = if log_r.im == 0.0 && gap.abs() < 0.1 * st.abs() {
            let zero = st / k.p2;
            let mean = segment_mean(zero.into(), k.p4.into(), |x| {
                let x = x.re;
                let log = Complex64::new((x.abs() / self.mu2).ln(), l4.im);
                let principal = Complex64::new((x / zero).ln(), 0.0);
                slope(x, log) + log_slope(x, zero, principal) * 2.0
            });
            -mean / k.p2
        } else {
            (rest(l4) + li2_one_minus(p2p4 / st, log_r) * 2.0) / gap
        };
        Laurent {
            double_pole: Complex64::ZERO,
            single_pole,
            finite,
        }
    }

    /// `Li₂(1 − a/b)` for two invariants.
    fn li2_ratio(&self, a: f64, b: f64) -> Complex64 {
        li2_one_minus(a / b, self.log(a) - self.log(b))
    }
}

/// `d Li₂(1 − x/b)/dx = ln(x/b)/(b − x)`, with `log` the continued `ln(x/b)`.
fn log_slope(x: f64, b: f64, log: Complex64) -> Complex64 {
    log_over_one_minus(x, b, log) / b
}

/// The kinematics after a permutation of the propagators that makes exactly the
/// invariants at the positions `zero` vanish, or `None` if there is none.
fn canonical(invariants: [f64; 6], zero: &[usize]) -> Option<Legs> {
    let between = |a: usize, b: usize| {
        let position = PAIRS
            .iter()
            .position(|&pair| pair == (a.min(b), a.max(b)))
            .expect("two different propagators");
        invariants[position]
    };
    for a in 0..4 {
        for b in (0..4).filter(|&b| b != a) {
            for c in (0..4).filter(|&c| c != a && c != b) {
                let node = [a, b, c, 6 - a - b - c];
                let k = PAIRS.map(|(i, j)| between(node[i], node[j]));
                if (0..6).all(|i| (k[i] == 0.0) == zero.contains(&i)) {
                    return Some(Legs {
                        p2: k[1],
                        p3: k[2],
                        p4: k[3],
                        s: k[4],
                        t: k[5],
                    });
                }
            }
        }
    }
    None
}
