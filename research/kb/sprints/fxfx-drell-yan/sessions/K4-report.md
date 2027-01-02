---
type: Session Report
title: "K4 report: Drell–Yan with one and two jets at fixed order"
description: "integrate runs p p > e+ e- j and j j over FKS sectors; the one-jet row agrees with aMC@NLO; the two-jet gate is written and needs the manager's run."
status: draft
tags: [nlo, fks, jets, loops, integration, validation, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: library, resource: "https://github.com/nsmith-/vibegraph/commit/19a274c", title: "Borns with partons in the final state in the integrand"}
  - {id: command, resource: "https://github.com/nsmith-/vibegraph/commit/bad17cf", title: "The command over FKS sectors, its gate"}
  - {id: engine, resource: "https://github.com/nsmith-/vibegraph/commit/ad5973d", title: "The engine measures its error where the bound gives up"}
  - {id: ratio, resource: "https://github.com/nsmith-/vibegraph/commit/da3a3d3", title: "The fitted stand-in for the one-loop amplitude"}
  - {id: merge, resource: "https://github.com/nsmith-/vibegraph/commit/381e04a", title: "Merge of M2, and the draw of emissions from a beam"}
  - {id: sectors, resource: "https://github.com/nsmith-/vibegraph/commit/596e252", title: "Sectors drawn by their variance; the two-jet gate"}
---
**State.** `p p > e+ e- j [QCD]` and `p p > e+ e- j j [QCD]` run through
`vibegraph integrate`. The one-jet row agrees with aMC@NLO (the manager's
run). The two-jet row has **not been compared**: its density set is not here
and its reference was still running. What is here for two jets is pointwise and
self-consistent evidence, and a gate that is ready to run.

Every cross section below that says *synthetic* uses made-up densities. Those
numbers measure errors, scatter, cost and independence of parameters. They say
nothing about agreement with aMC@NLO.

# How the two integrands are chosen

`SectorRun::takes` (`vibegraph-cli/src/integrate/nlo/sectors.rs`): proton beams
*and* a coloured leg in the final state of a Born go over FKS sectors.
Everything else keeps the dipoles, which refuse exactly these. The record says
which (`result.subtraction`: `fks_sectors` or `dipoles`) and lists the
parts. The sectors need `--virtual loops`, a jet algorithm and one `μ_F` for
both beams, and say so when refused.

Touched under `vibegraph-cli/src/integrate/`: `nlo.rs` (an enum over the two
integrands, parts of the record), the new `nlo/sectors.rs`, and one help line in
`integrate.rs`. `matched.rs` is as M2 and X3 left it.

# Signatures

```rust
// fks/point.rs
impl FksProcess { pub fn folded(&[DiagramSet], &EvaluatedModel, &dyn VirtualProvider) -> Result<Self, _>; n_f(), real_count() }
impl BornTerm   { pub fn copies(&self) -> &[FlavourMap]; }        // the identity first
pub enum VirtualSample { Exact, Near { ratio }, Corrected { ratio, probability } }
impl BoundFks   { pub fn born_terms_sampled(.., VirtualSample, &mut Vec<Contribution>) -> bool; } // has its value
// fks/integrand.rs
pub struct Settings { .., virtual_share: f64 /* 1 */, beam_draw: bool /* true */ }
pub enum Part { Virtual, Integrated, Real /* minus counter-events */, Remnants }
pub struct Survey { points, rounds, one_loop_points }
impl FksIntegrand { pub fn train(&mut self, Survey, seed: u64); pub fn map_shares(&self) -> Vec<&[f64]>; }
// pub(in crate::nlo): draw_born(channel, u), born_ndim(channel), Weigher::new(copies)
// oneloop/amplitude: RenormalisedAmplitude::accurate, exact_poles; LoopContent::quark_flavours
```

# For downstream sessions

- **Training changes three things**: the shares of the Born's maps, the shares
  of the sectors, and the fit of the one-loop stand-in. An untrained integrand
  is correct and much slower to converge with two jets.
- **A folded process stands for several flavours.** Its contributions name the
  partons of the first copy. `MatchedIntegrand::new` panics on one, because an
  event has one flavour. Two-jet events need a draw of the copy by its
  luminosity.
- **The matched integrand draws emissions with the plain map.** Comparing it
  with the fixed-order one *at one point* needs `beam_draw: false`; M2's and
  X3's tests set it.
- `born_terms` and `born_terms_sampled` return whether the point *has* its
  virtual, in X3's sense. At `381e04a` the second returned the opposite.
- The stand-in's fit and the sector shares are not stored anywhere. Events from
  an artifact need them stored, or `virtual_share = 1`.

# One jet

Per point nothing was missing: K3's 381 banked points cover Born, event,
counter-events, remnants and the virtual. Added: flavour folding changes no
term of any point (`folding_flavours_changes_no_term_of_a_point`), and every
term sits on its own kinematics under the new draw.

**Against R6's row** (`dy13_4f_j_ptj30`), run by the manager at `bad17cf`,
8 × 2 000 000 points, seeds 11 to 15. Not run by me:

| | this library | χ²/dof | aMC@NLO | pull |
|---|---|---|---|---|
| σ_LO (pb) | 224.860 ± 0.079 | 1.25 | 224.555 ± 0.161 | +1.70 |
| σ_NLO (pb) | 307.90 ± 0.29 | 0.35 | 308.10 ± 0.30 | −0.48 |
| K | 1.3693 ± 0.0013 | | 1.3720 ± 0.0017 | −1.32 |

That run is from **before** the engine's and the sampling's changes; the gate
should be repeated on the final state.

**The +1.7 on σ_LO** was checked here for a bias of the sector run. Synthetic
densities, ordinary leading-order integration of the same process against the
leading-order part of the sector run:

| | seeds × points | σ_LO (pb) |
|---|---|---|
| ordinary | 10 × 8M | 223.504 ± 0.028 |
| sectors, before | 5 × 16M | 223.610 ± 0.075 |
| sectors, 381e04a | 5 × 16M | 223.593 ± 0.072 (spread 0.100) |
| **sectors, final** | 5 × 16M | 223.475 ± 0.068 |
| sectors, 24 more seeds | 24 × 1.2M | 223.460, χ²/dof 0.65 |

The final sector run is 0.4σ below the ordinary one. A bias of 0.14%, what the
gate reads, would show as 4σ and does not. The remaining candidates are chance and aMC@NLO's own side.

**Synthetic, per seed**, 8 × 2M:

| seed | σ_LO | σ_NLO | K | sampled virtuals, lost |
|---|---|---|---|---|
| 11 | 223.506 ± 0.127 | 318.653 ± 0.581 | 1.4257 ± 0.0025 | 45152, 0 |
| 12 | 223.557 ± 0.122 | 317.868 ± 0.515 | 1.4219 ± 0.0023 | 45042, 0 |
| 13 | 223.613 ± 0.231 | 317.874 ± 0.888 | 1.4215 ± 0.0039 | 48668, 0 |
| 14 | 223.406 ± 0.128 | 318.209 ± 0.681 | 1.4244 ± 0.0030 | 46119, 0 |
| 15 | 223.293 ± 0.126 | 318.133 ± 0.567 | 1.4247 ± 0.0025 | 45244, 0 |
| unweighted mean | 223.475 | 318.147 | 1.4236 | |
| quoted / spread of the mean | 0.068 / 0.057 | 0.295 / 0.144 | 0.0013 / 0.0008 | |
| χ²/dof | 0.78 | 0.29 | 0.45 | |

Before the changes of the next sections the same seeds gave 318.68 ± 0.35
(χ²/dof 0.09). That low value was chance: 24 seeds at 1.2M points have 1.14
(quoted 0.702, spread 0.756), and 20 at 2.4M with the draw in `y` 1.03.

**Independence of ξ_cut, δ_I, δ_O, the counter-events' ranges and Q**:
`a_jet_cross_section_does_not_depend_on_the_subtraction` integrates the
difference of two settings point by point, five seeds, three settings, with an
error below 0.5 pb on terms that move by tens of pb. |pull| < 4.

# Two jets

Before any cross section, as the brief asks (`two_jet_tests.rs`, all hermetic):

| check | result |
|---|---|
| sectors of all 122 real processes (34 Borns of two flavours) sum to the real \|M\|² | worst 8.4e-14 |
| event + counter-events as ξ→0, y→1 and both, in all 7 splitting classes | fall to ≤ 2.0e-2 (collinear), ≤ 7e-6 (soft) of the event at the last step |
| poles: the Ellis–Sexton scale drops out of virtual + integrated, 7 kinds of Born | 8 digits, three scales |

X3 has since compared the weights of whole two-parton points with R3's bank to
1e-9 (the manager's log), all but the virtual. I did not repeat that.

**σ_LO** (synthetic): ordinary leading-order runs (`drjj = 0.4` in place of the
algorithm), five seeds, 115.18 ± 0.16 pb; the sector runs below agree.

**Synthetic, per seed**, 6 × 4M points:

| seed | σ_LO | σ_NLO | K | virtuals lost, of σ_LO |
|---|---|---|---|---|
| 11 | 115.317 ± 0.154 | 120.07 ± 1.69 | 1.041 ± 0.015 | 1.5e-4 |
| 12 | 115.207 ± 0.165 | 118.96 ± 1.01 | 1.033 ± 0.009 | 1.2e-3 |
| 13 | 115.175 ± 0.156 | 117.85 ± 1.70 | 1.023 ± 0.015 | 5.2e-4 |
| 14 | 115.499 ± 0.141 | 119.31 ± 0.85 | 1.033 ± 0.007 | 3.2e-4 |
| 15 | 115.296 ± 0.162 | 119.47 ± 3.91 | 1.036 ± 0.034 | 1.6e-6 |
| unweighted mean | 115.299 | 119.13 | 1.0333 | |
| quoted / spread of the mean | 0.070 / 0.057 | 0.96 / 0.37 | 0.0083 / 0.0030 | |
| χ²/dof | 0.74 | 0.24 | 0.19 | |

Seed 15 quotes three times the error of the others: one iteration met a heavy
point. Such seeds remain. χ²/dof of 0.24 with them says the quoted errors are
not too small; five seeds cannot say more.

Parts (seed 11, pb): B 115.3, V 33.5 ± 0.6, I 4.4, R − C −85.6 ± 1.6,
remnants 52.5 ± 0.3. The real emission decides the error.

**The trained draw in a real run.** B1's 1.63 is the error per point against the
leading-order integrator, both trained on σ_LO. In the command the draw and the
grids are trained on the whole σ_NLO, and the leading-order part pays for it:
its error per √point is 2.0 times the ordinary run's with two jets and 2.5 with
one. It does not matter: the Born's error is a tenth of the total's.
A run of `u u~ > e+ e- g g [QCD]` alone, to repeat B1's row, is not possible
(Found, 1).

**The collinear-gluon weak spot** does not show. Anti-kT with R = 0.4 and
pT > 30 GeV keeps m_jj of a passing Born above about 12 GeV, and B1's spreads
grow below that. Events whose Born fails reach it: over 3M points they carry 5%
of the sum of squares of the real part, and none of the 20 heaviest points has
close Born partons. No floor per channel was added.

# What made the variance

In the order found, each with what it took:

| cause | change | effect |
|---|---|---|
| virtual − Born·constant grows like a logarithm at high ŝ | the ratio is fitted as constant + Σ c_kl ln(\|s_kl\|/Q²), 200 points a Born | 5 to 10% of the squared difference left with one jet, 4 to 43% with two |
| recoil of a collinear emission from a beam moves a jet across the cut: weights 1/r at probability r, a variance that diverges logarithmically | `1 − y ∝ u³` instead of `u²` for those sectors | seed spread 2.10 → 1.83 pb (one jet, 20 seeds at 2.4M); finite variance by the argument |
| sectors drawn with equal probability; `g → g g` and `q → q g` carry the weight of some twenty | probabilities ∝ root mean square, from the survey | two jets at 7.5M points: quoted error 5.8 → 2.6 pb (median 3.4 → 2.65), seed spread 7.7 → 1.4 (4 and 5 seeds) |

The second effect is small and its seed statistics alone would not prove it.

# Lost points, and a change outside the brief

The first two-jet run was refused by the command: 5% of the sampled virtuals
had no value, 2.1% of σ_LO. Almost all were good values. The engine's rounding
bound overstates the error by up to 10⁷ at five-point loops, as P5 measured.

Where the bound is above the cut, `accurate` now measures the error: the
deviation of the poles from the insertion operator's, plus the change under a
rotation of the momenta, times 10, plus 1e-6. Over 1500 drawn points of each of
7 kinds of Born the bound rejected 5 to 19% of points and 0.4 to 3% of the
weight; what the rotation itself finds unstable at 1e-2 is at most 3e-6 of the
weight, except one point of one Born (2e-3). The worst pole error accepted is
6e-4. **This is V1's and P5's code, outside my brief**; without it no two-jet run
finishes.

- A rotation alone is *not* enough: two existing tests have values wrong in
  every digit that survive it, closest to a collinear limit.
- Two existing tests were moved to harder points, because the engine has good
  values where they expected none.
- Not seen by any test: an error of the finite part alone that also survives a
  rotation. `each_half_of_the_measured_error_sees_what_the_other_does_not` holds the rotation
  half, on numbers.

Lost now: none of 229 000 sampled virtuals with one jet, 1.6e-6 to 1.2e-3 of σ_LO a seed with two.
A point that loses its virtual counts as its stand-in, and the run is refused
above 1% of σ_LO.

# Costs

On one core of this host (`costs_per_point`):

| μs | `u g → u` | `u g → u g` |
|---|---|---|
| draw of the Born | 0.8 | 4.4 |
| Born and colour links | 2.4 | 16 |
| integrated terms | 0.2 | 0.5 |
| virtual | 690 | 23 600 |
| kinematics | 0.6 | 0.6 |
| real emission | 21 | 300 |
| counter-events and remnants | 1.7 | 11 |

Over all Borns with two partons the virtual is about 15 ms.
With the virtual at 0.5% of the points (one parton)
and 0.3% (two) it takes up to a quarter of the time. A whole run: 62 s for 16M
points with one jet, about 20 minutes for 24M with two (four cores). Compiling
two jets takes 27 s: 46 folded Borns, 232 reals, 544 channels.

# Budgets, and the tier

| row | budget | here (4 cores) | error expected |
|---|---|---|---|
| one jet | 5 × 8 × 2M | 6 min | 0.1% |
| two jets | 5 × 8 × 6M | 3.3 h | 0.5% |

Both are in the **long tier** and not in the banked layer the brief asks for:
the density set is fetched by no other gate, and `validate` would pay for the
download and the hours. They are `#[ignore]`d in `validate_nlo_amcatnlo` and run
by `pixi run validate-nlo-jets`. The one-jet row would fit standing validation
by its time alone.

**Enforced** for each row, on σ_LO, σ_NLO and K, unweighted mean with
max(quoted, spread): |pull| < 3, seeds' χ²/dof < 5, and

| row | \|rel\| < | error < |
|---|---|---|
| one jet | 0.003 | 0.0015 |
| two jets | 0.03 | 0.01 |

The two-jet limits were fixed from the synthetic error and R6's first three
seeds' errors, before any comparison. 3% is about 4σ of the expected combined
error, and the limit on the error twice the expected one, for a seed like 15
above; the correction is 8%.

# To run on the manager's host

One jet, then two (row `dy13_4f_jj_ptj30` has to be merged from R6 first):

```sh
cargo test -p vibegraph --profile release-debug --features extended-validation \
  --test validate_nlo_amcatnlo -- --ignored --nocapture --test-threads 1 a_lepton_pair_with_a_jet
cargo test -p vibegraph --profile release-debug --features extended-validation \
  --test validate_nlo_amcatnlo -- --ignored --nocapture --test-threads 1 a_lepton_pair_with_two_jets
```

Detached, with a marker on every exit, the driver's PID and a first checkpoint
after one seed (run from the repository):

```sh
cat > /tmp/k4-jj.sh <<'EOF'
#!/bin/bash
D=/tmp/k4-jj; mkdir -p $D; rm -f $D/marker $D/first; echo $$ > $D/driver.pid
trap 'rc=$?; [ -f $D/marker ] || echo "FAILED rc=$rc line $LINENO" > $D/marker' EXIT
cargo build --release -p vibegraph || { echo "STOP: build" > $D/marker; exit 1; }
for seed in 11 12 13 14 15; do
  LHAPDF_DATA_PATH=validation/pdf target/release/vibegraph --no-network integrate \
    validation/nlo/dy13_4f_jj_nlo_proc_card.dat \
    --run-card validation/nlo/dy13_4f_jets_ptj30_run_card.dat \
    --virtual loops --fixed-budget --neval 6000000 --niter 8 --seed $seed \
    --force --out $D/s$seed > $D/s$seed.out 2> $D/s$seed.err
  rc=$?
  [ $rc = 0 ] && [ -s $D/s$seed/nlo.json ] || { echo "STOP: seed $seed rc=$rc" > $D/marker; exit 1; }
  touch $D/first
done
echo DONE > $D/marker
EOF
nohup setsid bash /tmp/k4-jj.sh > /dev/null 2>&1 < /dev/null &
```

Wake on `first`, on `marker`, or when `kill -0 $(cat /tmp/k4-jj/driver.pid)`
fails. After the first seed read σ_LO (77.7 pb), the error of σ_NLO (below 1%)
and `virtual.fraction_without_value`.

# One Born at a time

`result.by_born` of the record has what each Born and the radiation off it add to
σ_NLO (`FksCrossSection::borns`), with the PDG codes of the subprocesses it stands
for. It costs nothing: every channel has one Born, and the sampling is unchanged
(the seeds above come out digit for digit). With two jets the 46 Borns are one to
one the 46 `P0_*` directories of R6's row (by particle content, 116 subprocesses).
The share of the real emission that a Born gets follows from the partition `S_ij`,
which K3 and X3 compared with aMC@NLO's points, so the numbers can be compared
directory by directory. `lo` has σ_LO of the same Born and points.

**The error of one Born from one seed is not to be trusted at small budgets.**
With 5 × 1.5M points, two jets, `u d` read above `d u` in all of five seeds,
0.567 ± 0.171 pb, where exchanging the beams must change nothing. It is chance:
every term of every sector is the same from behind to 3e-14
(`exchanging_the_beams_changes_no_term`), and with the channels of these two Borns
alone, 8 × 6M points, the difference is 0.019 ± 0.016 pb (library's toy densities).
Over all 18 such pairs the five seeds have χ² = 22.3. Read a Born over several
seeds, with their spread, and add the two beam orders first. One jet, 4 × 16M:
χ² = 4.1 for 6 pairs.

# Is the Born part of the sector run high?

Asked by the manager: with the real densities it reads 78.059 ± 0.033 pb (five
seeds), vibegraph's ordinary tree level 77.949 ± 0.023 (two seeds), +0.14%.
**Nothing found in the sector run that makes it so.** All of this is with made-up
densities:

1. **The weight is the same.** At the same momenta and fractions the weight of a
   Born (flux, densities, averages, copies) is the ordinary integrand's to 1e-9 for
   all 46 Borns, and the same points are cut
   (`the_weight_of_a_born_is_the_leading_order_one`; run with two flavours of one
   charge in the suite, once with all four).
2. **The draw is unbiased to 0.03%.** A throwaway build that evaluates only the Born
   of the sector run, with its own maps, shares, grids and cards, 10 × 48M points,
   against the ordinary integration of each class, 10 × 8M points a class. Errors:
   the larger of quoted and spread.

   | pb | ordinary | sector run's Borns | difference |
   |---|---|---|---|
   | q g | 85.993 ± 0.031 | 85.955 ± 0.017 | −0.04%, −1.1σ |
   | g g | 7.7534 ± 0.0018 | 7.7508 ± 0.0048 | −0.03%, −0.5σ |
   | q q̄ → g g | 4.4572 ± 0.0013 | 4.4624 ± 0.0039 | +0.12%, +1.3σ |
   | four quarks | 17.061 ± 0.008 | 17.065 ± 0.008 | +0.02%, +0.3σ |
   | all | 115.265 ± 0.032 | 115.233 ± 0.019 | −0.027 ± 0.032% |

3. **Nothing selects by result.** A fixed warm-up is dropped and the other iterations
   are averaged with equal weights; grids and allocation come from earlier
   iterations only. The full run's grids follow σ_NLO and not the Born, which costs
   error, not bias. Full runs at the row's size are the weak spot of this check:
   those made here average to 115.27 ± 0.06 pb, 0.5σ above the numbers in the table
   and 2σ below an excess of 0.14%.
4. **The quoted errors are right, not inflated, and the seeds are independent.** Born
   by Born over the ten seeds of 2, χ²/dof is 0.958 over 414 degrees of freedom
   (1 ± 0.07), for the sum 1.23. Four seeds as close as 78.022, 78.087, 78.080,
   78.091 with 0.075 each have χ² = 0.55 for 3, which happens in 9% of cases. At
   7 × 1.8M points the full run is the other way: 1.62 for σ_LO and 2.07 for σ_NLO
   over 276, its errors too small for a single Born.

**Settled since** (the manager's message, R6's runs; not mine): with five seeds a
class the ordinary tree level at the real densities is 78.011 ± 0.026, MadEvent
77.980 ± 0.024, aMC@NLO by points 77.963 ± 0.027. The sector run is 0.05 ± 0.04 pb
above the first, 1.1σ. Over the five seeds of both rows the scatter of σ_LO has
χ² = 1.04 and 2.12 for 4 each, together as low as this in 8% of cases.

The build of 2, should it be wanted again: 4 to 6 minutes a seed on four cores. Its
change, in `FksIntegrand::evaluate` and `virtual_sample`, not committed:

```diff
-        let probability = self.settings.virtual_share;
+        let probability = self.settings.virtual_share.min(1e-15);
@@
         let sectors = sectors.map(|sector| drawn(sector, probability));
+        contributions.retain(|c| c.term == Term::Born);
+        reweighted.truncate(contributions.len());
+        let sectors = sectors.filter(|_| false);
```

# Oracles

| test | compared with | cannot see |
|---|---|---|
| `folding_flavours_changes_no_term_of_a_point` | the unfolded process, term by term | errors common to all flavours |
| `a_sampled_virtual_averages_to_the_virtual` | the exact virtual | the variance |
| `the_fitted_ratio_leaves_little_of_the_one_loop_amplitude` | the best constant, at points not fitted | any bias: a bad ratio changes no result |
| `sectors_drawn_by_their_shares_add_up` | the sum over sectors at one point | the quality of the shares |
| `a_jet_cross_section_does_not_depend_on_the_subtraction` | itself at other parameters | the finite virtual; the event away from its limits |
| `the_events_of_two_jet_borns_add_to_the_real_process` | the real \|M\|² | the counter-events |
| `counter_events_of_two_jet_borns_cancel…` | the event near its limits | finite remainders |
| `the_ellis_sexton_scale_drops_out*` | itself at three scales | the finite part without Q |
| `the_weight_of_a_born_is_the_leading_order_one` | the ordinary integrand at the same point, each copy from its own process line | the draw of the Born |
| `exchanging_the_beams_changes_no_term` | the same point from behind | the draws; what is wrong for both beams alike |
| `every_term_is_counted_on_its_own_kinematics` | the draw and weight written out | the matrix elements |
| `a_good_value_beyond_the_bound_is_given`, `an_inaccurate_answer_is_not_a_number` | double against injected errors | an error of the finite part alone |
| `a_jet_beside_a_lepton_pair_goes_over_the_sectors` | ordinary leading-order run | the correction, which is only bounded |

# Mutations

Each fails the test named, and the unchanged code passes:

| mutation | test |
|---|---|
| one copy's density only | folding |
| difference not divided by its probability | sampled virtual |
| `ln² ξ_cut` dropped from the integrated terms | independence of the subtraction |
| slope of the ξ draw doubled | terms on their own kinematics |
| `ς = 1` | events add to the real process |
| sign of the azimuthal term | counter-events cancel |
| links between outgoing legs dropped | Ellis–Sexton scale (both) |
| a singular pair dropped from the partition | events add to the real process |
| sector drawn by its share, weighted as if equal | sectors add up |
| rescue by the poles without the rotation | `each_half_of_the_measured_error…` |
| rescue by rotation without the poles | `an_inaccurate_answer…`, `the_engine_states…` |
| distances to beam 0 doubled in every sector alike | `exchanging_the_beams_changes_no_term` (and the counter-events); the sum over sectors still holds |
| the first beam's density taken of the copy, the second's of the original | `the_weight_of_a_born_is_the_leading_order_one` |
| a Born given the channels of the next | the CLI test of the jet: beam-exchanged Borns differ |
| `takes` always false | both CLI tests of the jet |
| a lost share never refused | `a_run_that_lost_too_much_is_refused` |
| the fitted ratio on the invariants of the wrong legs | the fitted ratio: 98% is left, the test allows 30% |

The draw in `y` has no mutation of its own.
`every_term_is_counted_on_its_own_kinematics` failed when it was introduced, until
the draw was written out there too.

# Gate

At `a9f9d583`, in a separate worktree without the submodule and without any density
set, CI's hermetic job:

```
$ cargo test --locked --workspace --no-fail-fast          # rc=0
3142 passed, 0 failed, 49 ignored (91 test binaries)
```

After the later commits, at `6f63463d` and in the working checkout, which has
neither submodule nor density set either:

```
$ cargo test --locked --workspace --no-fail-fast          # rc=0
3144 passed, 0 failed, 49 ignored
```

With the leading order per Born, at `e12986f9`, the same command: 3153 passed,
0 failed, 49 ignored; fmt and both clippy lines clean.

In the working checkout at `a9f9d583`:

```
$ cargo fmt --all --check                                  # clean
$ cargo clippy --workspace --all-targets -- -D warnings    # clean
$ cargo clippy --workspace --all-targets --features extended-validation -- -D warnings   # clean
$ cargo test -p vibegraph-lib --features extended-validation --lib nlo:: oneloop::
370 passed, 4 failed, 16 ignored
```

The four fail on inputs that are not here, and are **for the manager to run**:

| test | missing |
|---|---|
| `nlo::fks::nbody::loop_tests::the_ellis_sexton_scale_drops_out_of_engine_amplitudes` | submodule |
| `nlo::fks::term_reference_tests::virtuals_are_those_of_the_reference` | submodule |
| `nlo::fxfx::weight_tests::calls_with_the_engines_virtual_are_those_of_the_reference` | submodule |
| `nlo::fks::point_tests::weights_in_pb_are_those_of_the_reference` | `NNPDF23_lo_as_0130_qed` |

The third and the integration tests `madloop_poles` and `nlo_loop_provider` also
judge the change to the engine's accuracy.

# Not run

- Both rows against aMC@NLO on the final state; no density set here. The
  brief's consent for `NNPDF30_nlo_as_0118_nf_4` was **not used**: the call
  that would have fetched it was refused, and the manager settled that K4 works
  hermetically. Nothing was fetched and the guard was not touched.
- The `extended-validation` tests that read the MadGraph submodule or MadLoop's
  banks. They compile.
- `pixi run validate`; `pixi` is not here.

Commits carry this container's default identity; the manager rewrites it.

# Deviations

- The long tier instead of the banked layer (above).
- The engine's accuracy (above).
- `beam_draw` and `Weigher`: merging M2 and X3 changed how M2's integrand
  reaches the Born's draw, not what it computes. X3's and M2's tests pass, with
  the plain draw in the settings of the comparisons at one point, and one test
  that had the number of shares written in.
- `a_jet_beside_a_lepton_pair…` judged K without its error and failed on a
  2.16 ± 0.59; it now bounds K with its error.

# Errors found in the brief

- "`u u~ > e+ e- g g` in a real run" has no meaning at next-to-leading order
  (Found, 1).
- R0's 104 pb for the two-jet σ_LO; R6 finds 77.7.

# Found

1. **A process line with jets that leaves Borns out is not infrared safe, and
   the command does not refuse it.** `u u~ > e+ e- g g [QCD]` gives
   776 ± 100 pb for a σ_LO of 1.0 pb: the real emission has limits on Borns that
   the line does not have. A check is possible when the process is compiled:
   every singular pair of a real process must lead to a Born of the list.
2. At small budgets with 544 channels most points go to the floor per channel,
   and the quoted error is not worth reading below about 1M points an
   iteration.
3. The matched integrand could use the sector shares and the draw in `y`. X3
   measured the gain of the ξ part for S and H.

# Addendum: the census of two jets, and the correction by class

**The process is made of what aMC@NLO's is.** `nlo/fks/census_tests.rs` builds the
four-flavour `p p > e+ e- j j` as the command does and compares it with R1's
`sectors_two_jets.json` by particle content: 46 evaluated Borns, 116 ordered ones, 180
ordered reals and 944 (real, `i`, `j`, Born) on both sides, in 364 rows there. Equal for
every entry: the folded flavours, all pairs in the denominator of `S_ij`, symmetry
factors, averages of Borns, events and counterterms, and the incoming partons of every
product of densities. Only the lumping differs: emitted quarks of other flavours share a
row there and are sectors of their own here. So the two codes split the reals among the
Borns alike, and the NLO numbers of single Borns can be compared with aMC@NLO's
directories (`validation/nlo/compare_by_directory.py`). The comparison cannot see matrix
elements, fractions and scales, phase space or sampling.

| mutation | caught by |
|---|---|
| no outgoing `g → c c̄` | the tables of whole processes, of single subprocesses, and the ordinary enumeration |
| no sector with `i = c` from a beam, in large processes only | the single subprocesses |
| pairs of `S_ij` not restricted to the Borns of the process | both kinds of tables |
| the ratio of identical-particle factors left out of the counterterms | the factors |
| the second beam not renamed in the copies | the densities |

**By class, made-up densities**, 5 seeds of 1.5M × 8, pb; not comparable with aMC@NLO,
whose banked numbers are not split into parts either:

| | LO | NLO | virtual | integrated | real − counter-events | remnants |
|---|---|---|---|---|---|---|
| g g → q q̄ | 7.778 ± 0.032 | 10.31 ± 0.15 | 0.41 | 0.00 | −4.11 ± 0.14 | 6.23 |
| q g | 85.96 ± 0.11 | 97.0 ± 5.6 | 22.8 ± 0.5 | 2.80 | −57.6 ± 5.6 | 43.0 ± 0.2 |
| four quarks, one flavour | 5.088 ± 0.031 | 3.92 ± 0.20 | 2.85 ± 0.18 | 0.77 | −5.55 ± 0.12 | 0.77 |
| four quarks, two flavours | 11.833 ± 0.049 | 9.91 ± 0.22 | 6.43 ± 0.10 | 1.21 | −11.45 ± 0.21 | 1.89 |
| q q̄ → g g | 4.414 ± 0.060 | 5.39 ± 0.23 | 0.61 ± 0.05 | −0.48 | 0.13 ± 0.23 | 0.72 |

**One point carries the error of the q g class.** Seed 304 gives 146.1 ± 27.5 pb, the
others 118.5 to 123.8. The excess is all in the real emission of one Born, `g d → g d`,
which quotes the size of its excess as its error: one point. The largest event of that
Born is an emission whose event passes the jet cuts while the Born does not, 2.3·10⁵ pb in
one of 544 channels. Such points are part of the answer, and the seed stays in the table;
without it the total would be 121.7 ± 1.5. Points where only the counter-events pass reach
−1.8·10⁶ pb. So at a small budget a seed can be far off in either direction, and a mean
of few seeds, none of which shows such a point, has an error that does not know of them.
Whether this has to do with the 0.7 pb at the real densities is not shown.

Gate at `141ab760`, `cargo test --locked --workspace --no-fail-fast`: 3176 passed,
0 failed, 58 ignored; fmt and both clippy lines clean.

# Addendum: the measure of the radiation with two jets

Asked by the manager: is the integration over the radiation variables and the sectors
behind the excess in `q g`? **Nothing was found wrong, at 0.2 to 0.4% of the leading
order.** Toy densities, no virtual, `α_s` 0.118; the tests are in
`vibegraph-lib/src/nlo/fks/radiation_tests.rs`. Means are unweighted, errors quoted.

**The draw of a sector** is exact: its average over the pick equals the sum over the
sectors to 1e-10 at 1473 points of four Borns, with even and with learnt shares (one 7.83
times the even one). In the suite.

**The subtraction parameters.** `u g → e⁺e⁻ u g`, leading order 14.90 pb; the change of
everything but the virtual against the defaults (`ξ_cut` 0.5, `δ_I` = `δ_O` = 1), at the
same points, 200k × 8 a seed:

| Settings | Seeds | Change (pb) | χ²/dof |
|---|---|---|---|
| wide: `ξ_cut` 1.0, `δ_I` 2.0, `δ_O` 1.6 | 5 | −0.021 ± 0.034 | 0.15 |
| narrow: 0.2, 0.3, 0.5, ranges 0.3 and 0.6 | 5 | −0.053 ± 0.062 | 0.87 |
| `δ_I` 0.2 | 5 | +0.0014 ± 0.0008 | 0.33 |
| `δ_O` 0.2 | 5 | −0.0014 ± 0.0100 | 0.80 |
| `ξ_cut` 0.1 | 5 | +0.139 ± 0.087 | 2.08 |
| `ξ_cut` 0.1, ten other seeds, 400k × 8 | 10 | −0.009 ± 0.041 | 1.17 |
| `g u`, wide | 5 | −0.038 ± 0.056 | 1.70 |

The first `ξ_cut` row scattered more than its errors allow, hence the second. The 0.2% asked
for (0.03 pb) is met by the two `δ` rows only; wide and the second `ξ_cut` row are at
0.23% and 0.27%, narrow at 0.42%, `g u` at 0.37%.

**Part by part**, independent runs, 5 seeds of 1M × 8 (about 60k points a channel and
iteration on average, far above the 512-point floor), pb:

| | Integrated | Real − counter-events | Remnants | Sum | χ²/dof | Largest weight | Beyond 1e4 pb, a run |
|---|---|---|---|---|---|---|---|
| default | 1.249 ± 0.005 | −13.249 ± 0.090 | 8.899 ± 0.020 | −3.101 ± 0.090 | 0.08 | 3.3e6 | 14 000 to 30 000 |
| wide | 1.128 ± 0.006 | −8.559 ± 0.195 | 4.497 ± 0.027 | −2.934 ± 0.194 | 0.73 | 2.3e6 | 12 000 to 32 000 |
| narrow | 2.518 ± 0.006 | −12.253 ± 0.114 | 6.688 ± 0.018 | −3.047 ± 0.114 | 0.48 | 1.6e6 | 8 000 to 27 000 |

The sums are good to 0.6 to 1.3% of the leading order only. Weights are before the
Jacobian of VEGAS.

**Hard radiation**, where there are no counter-events and the parameters cannot show
anything: events of the two-jet sectors with three jets are the leading order of three jets.
Beams of `g` and `u`, `α_s` 0.1123: 21.291 ± 0.048 pb from the sectors (5 seeds of
2M × 8, χ²/dof 0.62), 21.246 ± 0.076 from `vibegraph integrate` of `p p > e+ e- j j j`
(5 seeds of 500k × 8): +0.045 ± 0.090, or 0.2 ± 0.4%.

**Not excluded**: a fault below these errors, one of the virtual, or one that only the real
densities show (the densities and luminosities have their own test, above).

**Mutations.** One build with both the probability of the drawn sector replaced by 1/n and
the measure of event and counter-events times 1.1 fails all three tests: −6.3 ± 0.1 and
+17.3 ± 0.2 pb for zero, 106.5 ± 0.5 pb for 21.25, and the exact test. In the two
statistical tests the limit on the error trips first; the values are off by more than 50σ
as well. The 1.1 was not run alone. It is linear in the real part, so the table above
predicts +0.47 pb for wide, 11σ for the test, and only 0.1 pb for narrow, which would
not see it.

**To run** the two long tests, 14 and 6 minutes, ignored in the suite:
`cargo test -p vibegraph-lib --lib radiation_tests::two_jets -- --ignored` and
`… radiation_tests::radiation_that -- --ignored`. Both pass at these budgets.

**Not run**: `g u` with the narrow settings; the full sum over sectors as an integral, since
the draw is exact point by point.

Outside the test files only `FksIntegrand::sector_shares` changed, to `pub(super)`.

Gate on the merge with the sprint branch at `180211c7`, `cargo test --locked --workspace
--no-fail-fast`: 3178 passed, 0 failed, 64 ignored; fmt and both clippy lines clean.
