---
type: Session Report
title: "I1 report: loop-induced leading order, from the card to a cross section"
description: "g g > a a and p p > a a [noborn=QCD] run; every helicity agrees with closed forms and MadLoop; σ agrees with a quadrature; against MadGraph it is open."
status: draft
tags: [loop-induced, one-loop, cli, photons, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources: [d009253f, 7e6dee1a, f7eac41c, f032203d, 5685d705, 5fd38f9b]
---
Branch `claude/mlh-I1`. `d009253f` is the amplitude, `7e6dee1a` the card, the integrand and
the command, `f032203d` the comparison with MadLoop. `f7eac41c` merges RA's points
(`8c1d8391` of `claude/fxfx-S3`). `5685d705` is the derivation of the rounding bound and a note in
the docs. `5fd38f9b` merges `feat-nlo` with M1 and C1 in it; the gate ran on that commit.

Parts 1 to 3 of [the brief](I1.md) are done. **Open: oracle 3, our side of it.** RB has banked
MadGraph's cross section (`fcfb48a0` on `claude/fxfx-R6`): 2.7944 ± 0.0057 pb for
`g g > a a / t [noborn=QCD]`. It needs `NNPDF30_nlo_as_0118_nf_4`, which is not on this machine and
which I had no consent to fetch, so I have no number to set against it. What stands in is a
quadrature of the closed form, which shares the PDF and the run card with the code under test.

With RB's cards the command passes the process, the run card and the parameter card, and stops at
the missing set. One line of the run card has to change: MadGraph writes `nhel = 1` for a
loop-induced process, which is refused here; `nhel = 0` is the same cross section. Where the set is
installed, for five seeds:

```bash
printf 'import model loop_sm-no_b_mass\ngenerate g g > a a / t [noborn=QCD]\n' > proc_card.dat
sed 's/^\( *\)1\( *= nhel\)/\10\2/' validation/nlo/loop_induced/aa_run_card.dat > run_card.dat
vibegraph integrate proc_card.dat --run-card run_card.dat \
  --param-card validation/nlo/loop_induced/aa_param_card.dat \
  --target-rel 0.003 --seed 1 --out aa_1
```

## What was built

**Amplitude** (`oneloop/amplitude/induced.rs`, `oneloop/diagrams/induced.rs`). The loop diagrams
of a process at given orders; a colour basis made of the structures the diagrams themselves
have; the helicities and the average from the external legs. It is finite: the poles of the sum
are 3e-15 of it, those of a single topology 5e-2 to 4e-1, and the result does not move with the
scale of the integrals (1e-13). Poles above the rounding error are an error (`Divergent`), not
a value, which is what happens if the process has a tree. R2 terms are needed and included;
no UV counterterm contributes, as in MadLoop (5 R2, 0 UV).

**Cost.** Diagrams with the same propagators share one reduction for all helicities and flows
(`oneloop/tensor/batch.rs`), and the covariants built from the offset momenta are shared too:
building them per helicity was 77% of a point. One thread, release without LTO, on a noisy
four-core machine:

| Process | Covariants per helicity | Now |
|---|---|---|
| `g g > a a` | 6.0 ms | 3.3 ms (3.1 to 4.8) |
| `g g > a g` | 12 ms | 7 ms |
| `g g > g g` | 59 ms | 37 to 44 ms |

A reduction is about 48 µs, so one per helicity and flow would add about 10 ms to `g g > a a`
and 190 ms to `g g > g g`. That is an estimate from the counts, not a measured run. Not done,
and likely worth it: parity pairs, one reduction for both directions of a loop, a looser
`TARGET` (1e-9), binding the counterterms once. The command groups subprocesses with the same
squared amplitude, so one evaluation serves them all.

**Card and run** (`diagrams/check.rs`, `diagrams/expand.rs`, `loop_induced/`,
`vibegraph-cli/src/integrate/loop_induced.rs`). `vibegraph integrate` writes
`loop_induced.json` and an ldjson `result` whose `perturbative_order` is `LO loop-induced`.
`generate` and `inspect` refuse that file by name. There is one channel per group, in the
parton luminosity, the rapidity and the scattering angle, and it uses no tree diagram.

- **A third outgoing particle** needs channels made from the loop diagrams with the loop shrunk
  to a point. `n_out ≠ 2` is refused by name.
- **A resonance in the s channel is not mapped** (a Higgs pole in `g g > a a` with massive
  quarks). It does not arise with massless quarks.
- **Also refused by name**: the clustered scale, which is the run card's default and needs tree
  diagrams; fixed-energy beams; a massless outgoing parton without a `p_T` floor; loops of
  massive quarks only; loop-induced lines mixed with others.

## Oracles

| | Result | Tolerance | Cannot see |
|---|---|---|---|
| `g g > a a`, `g a > g a`, 16 helicities at 20 points each, hep-ph/0109078 | 0.12 and 0.20 of the bound at the worst point | see below | phases, averages |
| `g g > a a` against MadLoop (RA's bank, massless), 16 helicities at 29 of 30 points and the sum | 1.6e-7 at worst, 0.07 of the bound | the same | phases, averages, symmetry factor |
| `g g > a g` against MadLoop, 16 helicities at 2 points | 1.3e-12, 8e-14 | the same | phases |
| Ward identities, `g g > a a` and `g g > a g` | 3.2e-12 or less; 1.6e-2 or more without R2 | 1e-9 | an overall factor; a gauge-invariant set left out |
| `αs` power | the square goes as `αs²` and `αs³`; the cross section at a point with `μ = H_T/2` follows `αs(μ)²` | | |
| one point of σ against the closed form and the Jacobian by finite differences | 1e-6 | 1e-6 | the range of the map |
| σ(p p > a a), 13 TeV, toy PDF, `p_T > 40`, `abs(η) < 2.5`, five seeds, against a quadrature | 0.09356 ± 0.00076 pb against 0.09384, −0.36σ | 4σ and 2% | the PDF reading and the cuts, which both sides share |
| `g g > a a / t`, NNPDF30, five seeds, against MadGraph's 2.7944 ± 0.0057 pb | **open**: no PDF set here | | anything both take from the same cards |

The five seeds have χ²/dof 0.75, 0.49, 0.57, 1.42 and 2.12. Their variance is 0.23 of the quoted
one: on the low side, but five seeds cannot calibrate it. No point was lost.

**A tolerance was changed after it was read.** I fixed 1e-9 for the closed forms beforehand, and
`g a > g a` exceeded it once, at 1.2e-9 at its most forward point. The bound is now
`1e-10 + 10 ε x^-4` with `x = p_T²/ŝ`. The derivation is in the test's doc comment: relative to
the size of its terms the Gram determinant of a massless box is `2x`, and the reduction divides by
it once per rank, so four times. The factor 10 is a choice, for the number of terms.

It is not fitted to that point. RA's bank arrived after the bound was written and was not used to
set it. Over its 29 points with a value, `x` runs from 0.0044 to 0.24 and the worst deviation from
1.4e-7 to 1.5e-14. A straight line through the logarithms has slope −3.95, where the derivation
says −4. The largest deviation is 0.73 of `ε x^-4`, and 0.07 of the bound.

**One MadLoop point has no value here**: √s = 5 TeV, `p_T` = 100 GeV, `p_T²/ŝ` = 4·10⁻⁴. Its error
estimate is 2.7%, the cut is 1%, so the amplitude reports `Inaccurate`. Below 10⁻³ that is the
documented limit, and the test allows it for one point at most. Two photons above 40 GeV within
`abs(η) < 2.5` never get there: it takes a separation of about seven units of rapidity. A Higgs
and a jet without a cut on rapidity can.

### Mutations

Made in a copy of the tree, one at a time, never committed. All were caught.

| Mutation | Caught by |
|---|---|
| average over the incoming colours and spins 3 times too large | the point and the integral of σ, and the average's own test; **not** by the closed forms or MadLoop, which compare the sum over states |
| one direction of the quark line dropped (amplitude halved) | closed forms, the point and the integral of σ. The Ward identities of `g g > a a` still hold (3.3e-12), as they must |
| one topology dropped | `Divergent` at the first point; 15 tests |
| R2 dropped | Ward identities, closed forms, the point and the integral of σ |
| one more power of `αs` | the point and the integral of σ |
| no symmetry factor for two photons | the point and the integral of σ |
| lower end of the luminosity range 1.5 times higher | coverage of the map, the integral of σ |
| range of the scattering angle 0.9 of itself | coverage of the map, the integral of σ |

The MadLoop tests were added later and mutated in a second run. With one direction of the quark
line dropped, every `g g > a a` value is a quarter of MadLoop's: the two directions are equal, and
together they double the amplitude. Without R2, `g g > a a` is off by 0.55 and `g g > a g` by 0.51.
Without one topology both are `Divergent`. In `g g > a g` dropping a direction was not tested: the
mutation's own code, which picks the direction, does not handle that process.

## Gate

On `5fd38f9b`, pushed, with `feat-nlo` merged:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | passed |
| `cargo test --workspace --no-fail-fast` | 3234 passed, 0 failed, 65 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 3234 passed, 0 failed, 65 ignored |

`feat-nlo` has moved since, by RA's banks and notes alone (`75b81744`); it merges without conflict
and I did not gate that merge.

None of my tests is behind `extended-validation`. The five-seed integral, the closed forms and the
MadLoop points run in the plain suite; only the timing print is ignored.

`pixi` is absent, so `pixi run kb-lint` did not run.

## Public signatures

```rust
// vibegraph_lib::loop_induced
InducedProcess::new(&SupportedCard, &LoopModel, &EvaluatedModel, &LoopContent)
    -> Result<InducedProcess, InducedProcessError>
// .groups() .with_tree() .without_loops() .quarks_left_out() .alpha_s()
// InducedGroup: .amplitude() .subprocesses() .masses()
InducedIntegrand::new(&InducedProcess, &PdfMember, &AlphaSSource, &RunCard)
InducedIntegrand::with_scales(.., Arc<EventScale>)   // both -> Result<_, InducedIntegrandError>
    .integrate(Budget, seed: u64, &StopSignal) -> InducedCrossSection
type EventScale = dyn Fn(&[Momentum; 4]) -> Option<EventScales> + Send + Sync;

// vibegraph_lib::oneloop::amplitude::induced
InducedAmplitude::compile(&DiagramSet, &BTreeMap<String, i64>, &LoopModel, &EvaluatedModel,
    &LoopContent) -> Result<InducedAmplitude, InducedRefusal>
// .squared(&[p]) .squared_by_helicity(&[p])   -> Result<_, InducedPointError>, not averaged
// .average() .alpha_s_power() .helicities() .flow_amplitudes(&[p], mu2) ...
```

## For downstream sessions

- **H1**: the command passes `LoopContent::massless_coloured` in one line of
  `vibegraph-cli/src/integrate/loop_induced.rs`; change it to M2's full content. The library takes
  the content as an argument. `√(m_H² + p_T²)` is no run-card scale: give it to `with_scales`.
  `g g > h g` has a soft and a collinear limit, so it needs the `p_T` floor.
- **H1**: RA's bank also has `g g > a a` with the top loop, at the same 30 points.
- **Merging M2** (`fb4b022c`) conflicts in `oneloop/diagrams/mod.rs`, where my `LoopContent::allows`
  stands beside the function it renamed: keep both. I did not build that merge.
- **Shared files edited**, all additive unless said: `oneloop/{amplitude,color,diagrams,tensor}/mod.rs`,
  `amplitude/provider.rs` (one visibility), `tensor/contraction.rs`, `helas/eval/{compile,mod}.rs`,
  `coupling/scales.rs`, test helpers of `nlo/integrand/proton.rs`; not additive:
  `vibegraph-cli/src/integrate/nlo.rs`, where the record writing and the sampling loop take their
  file name and integrand as arguments.

## The brief

- RA's and RB's files are on `claude/fxfx-S3` and `claude/fxfx-R6`, not on `claude/mlh-RA` and
  `-RB`.
- `p p > a a [noborn=QCD]` contains `q q~ > a a`, which has a tree. Its squared loop is infrared
  divergent, so it is left out with a warning and the cross section is `g g > a a` alone. RB found by
  a run that MadGraph keeps those subprocesses, and banks `g g > a a / t [noborn=QCD]` instead. That
  is the line to compare; the docs say where the two differ.
- I edited one file outside its list: a table row in `README.md`.
- `g g > a g` has no reference in RA's bank. I generated my two points with the pinned MadGraph
  (a copy of the submodule, `gfortran` from the distribution, `[sqrvirt=QCD]`); the command is in
  the test's comment. `[noborn=QCD]` cannot be written as `output standalone`.

## Found

- The squared amplitude has no value below `p_T²/ŝ` ≈ 10⁻³, where MadLoop goes to quadruple
  precision. This matters for a process without a rapidity cut.
- With massive quarks an s-channel resonance needs a mapped channel.
- MadGraph's own run card for a loop-induced process has `nhel = 1`, which the run card reader
  refuses, so such a card does not run unchanged.
- No run-card setting gives the scale `√(m_H² + p_T²)`.
