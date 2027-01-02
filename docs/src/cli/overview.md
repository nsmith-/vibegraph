# Command line

The `vibegraph` binary has six commands. Two of them are the generator, and
the split between them mirrors MadEvent's survey-and-refine phase followed
by its event-generation phase:

1. **`vibegraph integrate`** enumerates the diagrams, compiles the matrix
   element, adapts one VEGAS grid per phase-space channel, and banks the
   result in `grid.bin.zst`. It runs until the cross section's relative
   uncertainty reaches `--target-rel` (0.1% by default), or for a flat
   `--neval × --niter` under `--fixed-budget`.
2. **`vibegraph generate`** reloads the artifact, unweights against the
   frozen grids by accept/reject, and writes a Les Houches event file. It
   takes the artifact and no card: the cards `integrate` read, the model
   itself and the diagrams are recorded in it, so a worker needs the binary,
   the artifact and, at proton beams, the PDF set, and nothing else.

The third, **`vibegraph check-events`**, reads an event file back and checks
momentum balance, mass shells, weight bounds and the `<init>` cross
references. The fourth, **`vibegraph inspect`**, prints the results a saved
`grid.bin.zst` records (σ, its error, χ²/dof, the factorization scale, each
multiplicity's and each channel's share) without re-running anything, and
with `--ranking` writes its configurations ranked by their share of σ as
JSON ([below](#ranking-the-diagrams)).

The fifth, **`vibegraph enumerate`**, takes a process card and reports every
diagram that contributes, so that a user can check that a card means the
process they intended and nothing more, the way MadGraph's `display diagrams`
is used. It is described [below](#enumerating-diagrams). `integrate` takes
the `diagrams.bin.zst` it writes in place of a proc card, told apart by
content, and then enumerates nothing and reads no UFO directory: the card and
the restricted model are the artifact's.

The sixth, **`vibegraph run-card`**, reads a run card and reports what
`integrate` would make of it, without enumerating or sampling anything: every
parameter resolved, classified and, where `integrate` would refuse it, the
refusal ([below](#inspecting-a-run-card)).

The [command reference](reference.md) lists every option of each command;
this page is about how they fit together. The physics behind each
step is the subject of the [guided tour](../guide/01-pipeline.md).

## Enumerating diagrams

```sh
vibegraph enumerate proc_card.dat --out diagrams/
```

writes these into `--out` (the current directory by default):

- `diagrams.bin.zst`, the diagram artifact: the card, the restricted model it
  was enumerated against, every subprocess's diagrams in enumeration order,
  and a digest of them;
- `diagrams.json`, a summary: per subprocess (`s0`, `s1`, … in enumeration
  order) its label, diagram count, coupling-order histogram, integration
  configurations (`c0`, `c1`, …, MadGraph's `AMP2` grouping) and the contact
  diagrams that have none; per diagram (`s3.d17`) its propagators, vertices,
  coupling orders, configuration and drawing;
- `parameters.json` and `param_card.dat`, the model's parameter report and
  default card, with the parameters entering this process (see
  [reporting a model's parameters](#reporting-a-models-parameters));
- `svg/<set>/<diagram>.svg`, one drawing per diagram, its external legs
  labelled with their particle and their index in the subprocess. `--svg`
  selects them: `all`, `none`, or `first=N` per subprocess (the default is
  `first=500`, which draws every diagram of most cards; drawing costs about a
  millisecond and 5 KB per diagram).

It refuses to overwrite any of these without `--force`, before reading the
card. Given `--run-card` or `--param-card`, the summary also previews the
flavour groups `integrate` would form under those cards (the one not given
takes `integrate`'s default), and records which cards it used; without
either, it reports no grouping, since the grouping depends on both cards.

### Ranking the diagrams

Once a run has integrated (from the card or from `diagrams.bin.zst`),

```sh
vibegraph inspect grid.bin.zst --ranking ranking.json --diagrams diagrams/
```

writes a JSON document that ranks the run's integration configurations
(`s0.c3`: `diagrams.json`'s configuration `c3` of subprocess `s0`) by σ_c,
their share of the cross section under MadEvent's `AMP2` partition, with each
one's diagrams, share and cumulative share, the channels that sample it and,
at proton beams, the flavour group it stands for. Contact diagrams and the
weight no configuration carried are listed apart, and the sampler's own
per-channel σⱼ is reported as a diagnostic, not as a ranking: it measures
which channel drew the points, not which diagrams matter. Everything is read
from the artifact; nothing is integrated again.

`--diagrams` pairs the ranking with an `enumerate` output directory (or its
`diagrams.json`): it is refused unless the two record the same
`diagram_set_digest`, and each diagram's `svg` is then the drawing
`diagrams.json` records, relative to that directory. Without it, each carries
the conventional `svg/<set>/<diagram>.svg`. `--ranking -` writes to stdout,
and an existing file is kept unless `--force` is given. The schema is in the
knowledge bundle (`research/kb/pipeline/ranking-json.md`).

## Reporting a model's parameters

```sh
vibegraph parameters proc_card.dat --out params/
```

reads the card's `import model` (and its `generate` line, if it has one) and
writes `parameters.json` and `param_card.dat` into `--out`. `enumerate` writes
the same two files beside `diagrams.json`, for its own process. Nothing is
sampled; with no `generate` line nothing is enumerated either, and the report
is of the restricted model alone. With `--param-card`, `parameters` binds that
card as `integrate` does (and refuses what `integrate` refuses), and each width
the card sets to `Auto` carries its computation on its record; `enumerate`
does the same with its own `--param-card`.

`param_card.dat` is the card the restriction implies: every external parameter
at its restricted default, then the computed masses and widths a card also
lists. Binding it to the model moves nothing.

`parameters.json` is one object, with `schema_version` (`1`), `version` (the
release that wrote it), `model` (`label`, `digest`), `process` (`null` for a
model-only report), `entering` and `parameters`. Adding a field keeps the
version; removing, renaming or re-meaning one bumps it, so a reader ignores
fields it does not know. `parameters` has one record per external parameter, in
the model's order, then one per internal mass or width that a `MASS` or `DECAY`
entry of a card addresses (class `internal`), in PDG order. A record has:

- `name`, `block` (as the model spells it), `code` (the LHA code, a list) and
  `default`, the value the restricted model takes with no card; for an internal
  parameter, the value computed from the externals' defaults;
- `class`, an object tagged by `kind`: `free`, `zero` (the restriction fixed it
  to zero and removed the vertices it feeds), `one` (left at exactly one, where
  the restriction fixes it), `merged` with `into` and `factor` (the restriction
  tied it to `into`: its value is `factor` times `into`'s) or `internal`;
- `particles`, the particles it is the mass or width of, each with `pdg`,
  `name`, `role` (`mass` or `width`) and `external_in_process` (whether the
  particle is an external leg of some diagram; `null` with no process);
- `constraints`, what the card binder holds the value to, each an object tagged
  by `kind`: `finite`; `minimum` with `value` (a mass is not negative, unless
  the particle is a Majorana fermion); `fixed` with `value` (a `zero` or `one` class); `tied_to` with `to` and
  `factor`; `leads_group` with `members` (each `name` and `factor`: these are
  tied to this one and move only with it);
- `reweight`: `verdict` (`movable`, `locked`, `fixed_one`, `merged`,
  `strong_coupling`, `external_mass`, or `not_applicable` for an internal
  parameter), the verdict `generate --reweight` reaches for a `set` of this
  parameter, `usable_as_coupling` (whether `--reweight-couplings` accepts it)
  and `polynomial`, with `status` (`no_process`, `independent`, `polynomial`,
  `not_polynomial` or `not_applicable`) and `max_degree`: whether the
  process's amplitude is provably a polynomial in this parameter alone, and the
  highest power of it in any subprocess;
- `enters`: `null` with no process, otherwise the list of ways the parameter
  reaches the diagrams, `couplings` (some vertex coupling depends on it, as
  itself or through a computed parameter) and `masses_widths` (the mass or
  width of a leg or propagator does).

`external_mass` needs a process, and a verdict without one is never that.
`entering` is the list of external parameters whose `enters` has `couplings`,
in the model's order (`null` with no process): the Wilson coefficients to offer
for a process. A parameter fixed to zero is not listed, since the vertices it
fed were removed.

`computed_width` is `null` unless the report was made at a card that sets the
parameter's width to `Auto`. Then it has `pdg`, `particle`, `param`, `method`
(`tree_level_two_body`), `total` (the sum of the channels, GeV), `bound` (the
value the run binds: `total` to the seven digits MadGraph writes into the card
it runs from), `channels` (each `daughters`, a list of `pdg` and `name`, and
`width`, by descending width), `below_qcd_scale` (channels of a coloured
particle below 0.1 GeV, set to zero as MadGraph sets them), `closed` (channels
the particle is too light for) and `not_included`, which is always empty: a
particle with a mode beyond two bodies is refused rather than bound. The
`not_auto` constraint is no longer emitted, since `Auto` binds; the schema
version stays 1.

## Inspecting a run card

```sh
vibegraph run-card run_card.dat --proc-card proc_card.dat --output-ldjson
```

resolves the card the way `integrate` reads it and reports, in one JSON
object, every parameter MadGraph's LO template knows. Without `--output-ldjson`
the same object is printed as indented JSON on stdout. Nothing is enumerated
unless `--proc-card` is given, and nothing is ever sampled. Per parameter
(`keys`, in the template's order):

- `mg_default`, MadGraph's LO default, and `card_value` and `line`, what the
  card writes (`null` for a parameter it leaves out);
- `resolved`, the value the run reads after MadGraph's own edits of the card
  (for example `xqcut` rewriting `ptj`), with `moved_by_card` (the card writes a
  value other than the default) and `moved_by_resolution` (the edits moved it);
- `class` (`consumed`, `ignored_benign` or `ignored_physics`), `status`
  (`honoured`, `ignored` or `refused`) and a one-line `note`;
- `refusal`, the message `integrate` emits for this value of this parameter, or
  `null`.

The top-level `refusal` is the first refusal `integrate` emits for the whole
card from the run-card stages (`parse`, `cuts` or `split`): it is a field of the
report, and the command itself succeeds. A refusal that needs the process (the
cut compiler's, the phase-space guards) is outside this view, and `integrate
--check` is the command that reaches it. A line that does not read is listed in
`unknown_keys` with its line, and the remaining parameters are still resolved.
`warnings` carries the notices the resolution logs. With `--proc-card`,
`process_defaults` lists what the process moves from MadGraph's LO template in
the card `integrate` writes for it when no run card is given (the incoming
quark's `maxjetflavor`, a decay's removed cuts, matching under jet
multiplicities), with `overridden_by_card` for those the given card writes
itself; with no run card the report is of that default card.

```sh
vibegraph run-card --table > run-card-table.json
```

prints the table of every known parameter and no card: its `status`, its
`refused_values` where only some values are refused, and a one-line `note`. It
is generated from the same lists the parser and the cut compiler hold, so it
cannot drift from the binary, and it is printed by the binary rather than
shipped as a separate file so that it is always the table of the binary that
prints it (`version` names the release).

## Cards

`integrate` takes MadGraph's own card formats, so the same files drive a
MadGraph reference run unchanged.

The **process card** picks the model and the process. A card with no
`import model` line uses the Standard Model compiled into the binary;
`import model <name>` loads a UFO model directory instead. The `generate`
line is MadGraph's process grammar, multiparticle labels and coupling-order
constraints included:

```text
generate p p > l+ l- j QCD=2 QED=2
```

The **run card** sets the beams, cuts and scales. Every parameter it leaves
out takes MadGraph's LO default, so the shortest useful run card is the one
that turns on fixed-energy partonic beams:

```text
0    = lpp1
0    = lpp2
45.6 = ebeam1
45.6 = ebeam2
```

With no run card at all, a process runs at MadGraph's defaults: 13 TeV
protons, the default jet and lepton cuts, and the default kT-clustered
dynamical scale. As in the card MadGraph's `output` writes for the process,
`maxjetflavor` is 5 when some subprocess has an incoming b (a five-flavour
model such as `sm-no_b_mass`), so its b quarks take the jet cuts; it stays 4
otherwise. One default departs from MadGraph's card: the parton
densities. MadGraph's template says `pdlabel = nn23lo1`, its own built-in
parameterisation; vibegraph reads densities only from LHAPDF6 grids, so its
default is `pdlabel = lhapdf` at `lhaid = 247000`, `NNPDF23_lo_as_0130_qed`,
the set `nn23lo1` is fitted to. A card that omits the lines gets the same. A
proton card naming `nn23lo1` or any other built-in label is refused, with a
message that says to set `pdlabel = lhapdf` and an `lhaid`.

The run card alone chooses the PDF: `lhaid` names the set and the member
(`lhaid` minus the set's first id), found through LHAPDF's `pdfsets.index`.
`integrate` takes no option for it.

```bash
echo 'generate e+ e- > mu+ mu-' > proc_card.dat
vibegraph integrate proc_card.dat --run-card run_card.dat --out ee_to_mumu/
vibegraph generate ee_to_mumu/grid.bin.zst --nevents 10000 --seed 1 -o events.lhe
vibegraph check-events events.lhe
```

The process-card argument accepts `-` for a card on standard input.

A process line ending in `[QCD]` is integrated at
[next-to-leading order](../guide/03-diagrams.md#next-to-leading-order), for the
processes that have one here:

```bash
echo 'generate e+ e- > j j [QCD]' > proc_card.dat
vibegraph integrate proc_card.dat --run-card run_card.dat --out ee_to_jets/
```

The run card may be aMC@NLO's own or a leading-order one
([below](#the-run-card-of-a-qcd-process)). It has to fix its scales, and a
leading-order card has to switch off its cuts on partons; `ptj` and `etaj` stay, as cuts on the jets of `jetalgo` and `jetradius`. The run
prints `σ_LO`, `σ_NLO`, their ratio `K` and each part of `σ_NLO`, and writes
them with the text of the cards to `ee_to_jets/nlo.json`. That file has no
grids and no events: `generate` and `inspect` refuse it. The options that steer
the leading-order sampler (`--map-*`, `--grid-*`, `--min-refine-accepted`,
`--alpha-floor`, `--lanes`, `--allocate by-alpha`) are refused, and the budget
is always split by variance; the budget options, `--seed`, `--param-card` and
`--check` mean what they do at leading order. `--target-rel` is the error
relative to the integral of the weight's modulus, summed over the parts.

`--virtual` chooses where the one-loop amplitudes come from. Without it the run
takes `analytic` where that covers every subprocess, and `loops` elsewhere; the
log and the result say which and why. `analytic`
is the closed form for one massless quark line. `loops` generates the
loop diagrams and reduces them numerically; it is slower, and gives the same
cross sections where both apply. It needs a model with one-loop counterterms:
`sm` then stands for `loop_sm` under the same restriction, as in MadGraph, and
`loop_sm` is built in. A point at which the reduction finds no two certain
digits counts as zero and is reported; a run that loses more than 1% of its
points is refused.

`loops` also reaches processes that `analytic` does not, such as
`e+ e- > j j j [QCD]`. With more than two outgoing partons the run card has to
cut on jets (`ptj` above zero).

A process line ending in `[noborn=QCD]` is loop-induced: it has no tree
diagram, and its leading order is the square of its one-loop amplitude.

```bash
echo 'import model loop_sm-no_b_mass
generate g g > a a / t [noborn=QCD]' > proc_card.dat
vibegraph integrate proc_card.dat --run-card run_card.dat --out gg_to_aa/
```

It is integrated at proton beams, for two outgoing particles. The run card has
to be given: its scales are fixed or `dynamical_scale_choice = 3`, since the
default clusters tree diagrams, and a minimum transverse momentum is needed
where an outgoing parton could otherwise be soft. Only massless quarks are in
the loops: a process with others too runs without them and says so, unless the
line excludes them (`/ t`), and one whose loops are all massive is refused. Of
a line with several subprocesses, such as `p p > a a [noborn=QCD]`, those with
a tree diagram (`u u~ > a a`) are left out with a warning that names them;
MadGraph keeps them, so its cross section of that line is of more processes.
The run prints `σ`
and writes it with the text of the cards to `loop_induced.json`, with no grids
and no events: `generate` and `inspect` refuse it. The same options are refused
as on a `[QCD]` line, and a run that loses more than 1% of its points to
rounding is refused too.

`--matched pythia8` integrates a `[QCD]` process at proton beams for events
instead: as the S and the H events of MC@NLO, with the counterterm of
Pythia 8's shower, as aMC@NLO matches to it. Without the option the run card
decides. A card with a `parton_shower` line, as every card that aMC@NLO writes
has, asks for events matched to that shower; `PYTHIA8` is the only one there
is, and another is refused by name. So does a card with `ickkw = 3`, for an
FxFx-merged run. A card with neither gives a fixed-order cross section, and so
does `--matched none`, whatever the card asks for: aMC@NLO itself chooses a
fixed-order run when it is launched, not in the card.

```bash
echo 'generate p p > e+ e- [QCD]' > proc_card.dat
vibegraph integrate proc_card.dat --run-card run_card.dat --matched pythia8 --out ll/
vibegraph generate ll/matched.bin.zst --nevents 10000 --out ll/events.lhe
```

The run prints the cross section, that of each kind of event and the fraction
of events with a negative weight, and writes `matched.bin.zst`. The sum is
`σ_NLO`; its split and the negative fraction depend on the shower and mean
nothing by themselves. The events have to be showered with the settings
aMC@NLO asks for (`TimeShower:globalRecoil = on` and what belongs to it): any
other setting counts emissions twice or not at all. The run card is that of a
fixed-order run, with one factorisation scale. `--no-maxima-scan` is refused.

A process with a jet, such as `p p > e+ e- j [QCD]`, needs the loops
and a jet cut. The artifact holds the model and its counterterms, so `generate`
needs neither option nor model. The integral evaluates the one-loop amplitude
at a small share of its points and uses a fitted approximation at the others;
every event that is written has the amplitude itself. Points without one keep
the approximation; the limit is 0.5% of the leading-order cross section, not a
number of points.

A sample with a fraction `f` of negative weights needs `(1 − 2f)⁻²` times the
events of one without, for the same error; the results give that factor. `folding`
in the run card lowers `f`, as in aMC@NLO: the weight of an S event becomes the
average of several radiation points, as many as the product of its three numbers
(for the energy, the angle and the azimuth of the radiation; each 1, 2, 4 or 8).

```text
  2, 2, 1 = folding
```

H events are not averaged, so their part of `f` stays. The cross sections do not
change, and a point costs up to as many times more as it has radiation points. The
starting scale written to an S event is that of one of its radiation points, so
folding changes the distribution of that scale.

`True = folding_over_legs` averages an S event over every leg of its Born process that
can emit, where one is drawn otherwise. With a jet in the Born process this lowers `f`
more than further folding does for the same time: `2, 2, 1` over all legs takes less
than `4, 4, 1` over one. aMC@NLO has nothing like it.

With `born = s_event_start` the scale is a function of the Born configuration and a
random number alone, and folding leaves its distribution as it is. Without the line
(`radiation`, as in aMC@NLO) an S event whose radiation point was so hard that it had
no counterterm gets a higher scale. With a jet in the Born process the line also keeps
the counterterm where the radiation is harder than the jet, since the shower does not
know of that veto.

This departs from aMC@NLO 3.7.1, which vibegraph is compared with otherwise: the two
differ in the spectrum of the hardest emission by a relative order `α_s`, so do not
expect agreement with its events. What the option follows is the condition of Frederix
and Torrielli ([arXiv:2611.06769](https://arxiv.org/abs/2611.06769)) that nothing the
shower is told about an S event depends on the radiation point; they find that aMC@NLO
up to 3.8 breaks it. It is not their new construction, whose scales are others, and it
has not been compared with a release that has that. The cross section stays the same,
with `ickkw = 3` up to a relative order `α_s²`.

`ickkw = 3` in the run card merges consecutive numbers of jets in one run, as
FxFx does in aMC@NLO:

```bash
cat > proc_card.dat <<'EOF'
generate p p > e+ e- [QCD] @0
add process p p > e+ e- j [QCD] @1
EOF
vibegraph integrate proc_card.dat --run-card run_card.dat --out ll01/
vibegraph generate ll01/matched.bin.zst --nevents 10000 --out ll01/events.lhe
```

`ptj` is then the merging cut and has to be above zero. The scales come from
the clustering of each event, so `fixed_ren_scale` and `fixed_fac_scale` have
to be `False`, and `jetalgo` and `jetradius` have to be 1. A leading-order card
that says otherwise is refused with the fields named; aMC@NLO's is changed with
a warning for each, as MadGraph changes it. The cross sections of the numbers
of jets are printed apart (`S 0j`, `H 1j`). Their sum is no physical cross
section before the shower's veto: the events carry `npNLO` and a scale per
outgoing leg for Pythia 8's FxFx matching, which rejects a part of them.

Every quark of the model runs in the closed loops, a massive one with its mass
and decoupled from the coupling: with no restriction named the `b` and the `t`
are massive and `αs` runs with four flavours, under `loop_sm-no_b_mass` the `t`
alone is and it runs with five. `/ b t` on the process lines, or `/ t` where the
`b` is massless, takes the massive quarks out of the loops, as it does in
MadGraph. A warning then names them and the result lists them
(`quarks_left_out`). An exclusion takes out all of the model's massive quarks,
the same on every line of the card, and any other one is refused. So is `/ t`
with a massless `b` where a closed quark loop couples to a `Z`: without the `t`
the result would have an axial anomaly and be no prediction of a five-flavour
theory. aMC@NLO computes that case, so a cross section it gives for
`p p > e+ e- j / t [QCD]` under `loop_sm-no_b_mass` has no counterpart here.

### The run card of a `[QCD]` process

MadGraph writes another run card for a `[QCD]` process than for a leading-order
one, with the same file name. A `[QCD]` run reads either. A card is aMC@NLO's if
it sets at least one name that only aMC@NLO's has, such as `req_acc_FO`,
`muR_ref_fixed` or `parton_shower`, and is a leading-order card otherwise. What
aMC@NLO's card leaves out takes aMC@NLO's default: no cut on the separation of
partons, and a mass of at least 30 GeV for a lepton pair of one flavour
(`mll_sf`). A card with names of both is refused, and so is a name that is in
neither.

Of aMC@NLO's fields:

* the scales are `muR_ref_fixed` times `muR_over_ref`, and `muF_ref_fixed` times
  `muF_over_ref` or, for one beam, the `muF1_*` and `muF2_*` fields;
* `mll`, `mll_sf`, `drll` and `drll_sf` act on the pairs they act on in aMC@NLO,
  and are refused for a final state in which that is not possible;
* `req_acc`, `npoints_FO` and the like say how long aMC@NLO integrates, and are
  not read: `--target-rel`, `--neval` and `--niter` do that here;
* `reweight_scale`, `reweight_PDF`, `store_rwgt_info` and `pineappl` ask for
  more output beside the same cross section. It is not written, which a warning
  says;
* the fields of the photon isolation and recombination are read for a process
  with a photon in its final state only, and refused there unless they are off
  (`ptgmin = 0`, `Rphreco = 0`, `gamma_is_j = False`);
* `custom_fcts`, `pdfscheme` other than 0, `event_norm = bias` and `ickkw` of
  -1 or 4 are refused; `shower_scale_factor`, `MCatNLO_DELTA` and `flavour_bias`
  off their defaults for a matched run only, as they change no fixed-order
  cross section.

`vibegraph run-card` reports on leading-order cards only.

A third card is optional: **`--param-card`** takes an SLHA `param_card.dat`
and evaluates the model at its values instead of the restriction's defaults.
A gridpack's `Cards/param_card.dat` is the card to give, since it carries
every edit MadGraph applied before the run. The artifact records each
parameter the card moved off the defaults, and `generate` takes no param card:
it evaluates at the recorded values, and writes the card it evaluated at into
the event file's `<slha>` header block, where a shower reads masses and widths.
A width given as `Auto` is computed, as MadGraph computes it at launch: the
tree-level two-body width, from every three-point vertex of the model that
couples the particle to two lighter ones, summed over the open channels at the
card's other parameters. The run binds that total to the seven digits MadGraph
writes, the decay table below the `DECAY` line is the computed channels', and
the artifact banks the card with the computed width written in place of `Auto`,
so the banked card reproduces the run. Only two-body widths are computed, so a
particle with a three-body mode through a closed two-body channel (`H > W+ e-
ve~` through an off-shell `W-`, for example) is refused, naming every such mode:
MadGraph's default may include them, and vibegraph does not. In the Standard
Model this binds the top quark and the W boson, and refuses the Z boson (for
`Z > W+ e- ve~` through `W-`, a mode MadGraph's default leaves out at these
masses: the rule is conservative) and the Higgs boson. `Auto` is also refused,
naming why, for a channel whose coupling runs with `α_s` (MadGraph runs it to
the particle's mass first), a channel that reads another `Auto` width, a
particle whose width is not a free parameter of the model, and a decay table
below the `Auto` line that lists a mode no tree-level vertex gives.
`integrate` refuses a card it cannot honour: a
non-zero value for a parameter the restriction zeroes, a value other than one
for a parameter the restriction fixes to one, and a value that splits two
parameters the restriction merged. A value for a mass or width the model
computes, such as the W mass in the Standard Model, is ignored, as MadGraph
ignores it, with a warning when it disagrees with the computed one. An entry
the model has no parameter for is ignored with a warning naming its block,
code and value, as MadGraph reads only the model's own parameters: an entry in
a block the model does not define, a code the model lacks inside a block it
does define (a mistyped code among them, so read the warnings), and a `MASS`
or `DECAY` entry at a code no particle of the model has (its decay table, or
its `Auto` width, included).
`integrate` also refuses a result its points do not carry, and writes no
artifact for it. If no point of the integration has weight, the error says how
many points passed the cuts: none means the cuts reject everything the sampler
reaches (the run card's, or the `bwcutoff` window a decay chain holds its
resonances in); some means the matrix element is zero wherever they passed, so
a coupling or width is zero at the parameters in force, or the restriction
removes the process. If some points have weight but fewer than an effective 20
carry it, measured as `(Σw)²/Σw²` over the points the cross section averages,
the estimate and its error are set by those few draws, and the error gives the
counts. A process whose phase space the sampler reaches only by chance, such as
a resonance far narrower than the window a decay chain holds it in, ends this
way.

## The artifact

`grid.bin.zst` is a bincode + zstd snapshot of the adapted per-channel VEGAS
grids together with the run that trained them: the proc card's text, the
process, the model identity (its import label and a SHA-256 digest of the
parsed model), the PDF set, the seed and evaluation counts, the fully
resolved run card, and the run card's generation settings (`nevents`,
`event_norm`, `use_syst` and the systematics request, typed: the scale, PDF
and αs variations MadGraph's systematics module would compute, which
`generate --systematics` can replace). Like a gridpack, it is all
`generate` needs besides the assets: `generate` takes no proc card, run card
or PDF choice, and a command line that passes one is an argument error.

The compiled amplitude is deliberately not banked. Every `generate` job
re-parses the recorded proc card and recompiles, so a worker machine needs
the binary, the artifact, the model if it is not the built-in SM, and, for
proton beams, the PDF set the artifact names. What it reads is checked
against the record: a recorded proc card this build parses to another
process, or a model whose digest is not the recorded one, is refused, with
the advice to re-integrate. In return the expensive adaptive integration
runs once and the artifact is a read-only input to any number of
`generate` jobs. An artifact that records `σ = 0`, which a build without
`integrate`'s refusal could write, is refused: there is nothing to sample. Each job must pass its own `--seed`, which has no default,
so that jobs on one grid cannot write the same events by accident;
`--nevents` and `--event-norm` override the recorded values. The random number generator is a counter-based ChaCha8, so
distinct seeds give independent streams and the resulting files concatenate
into one sample. See [unweighting and event files](../guide/11-unweighting-events.md)
for what a seed reproduces.

## Data the binary does not carry

The Standard Model is compiled in. Two kinds of data are resolved on demand:

| Data | Flag | Environment | Cached at | Last |
|---|---|---|---|---|
| PDF sets (proton beams) | none: the run card's `lhaid` | `$LHAPDF_DATA_PATH`, else `$LHAPATH` | `~/.vibegraph/pdf/<set>/` | a download, with consent |
| UFO models (non-SM) | `--ufo-dir` | `$VIBEGRAPH_UFO_DIR` | `~/.vibegraph/ufo/<model>/` | the working directory |

The PDF variables are read as LHAPDF reads them: a `:`-separated list of
directories, searched in order for `<set>/`, with `$LHAPATH` read only when
`$LHAPDF_DATA_PATH` is unset. A user whose LHAPDF installation works
therefore needs no setting of vibegraph's own. `$VIBEGRAPH_PDF_DIR` is no
longer read, and a run that finds it set says so.

A missing PDF set can be downloaded. The binary shows the URL, the size and
the SHA-256 it will check against, and asks; the checksum is compiled in, so
the data a set name resolves to cannot drift from what the build was
validated against. Nothing is downloaded without consent: without a terminal
to ask on, the answer is no, and the run fails naming the URL, the checksum
and the `-y` that would consent on a rerun. `--no-network` (or
`$VIBEGRAPH_NO_NETWORK`, set to any value) forbids downloads outright and
outranks `-y`. `$VIBEGRAPH_HOME` moves the cache.

UFO models are never downloaded, because FeynRules publishes no per-model
index a name could be pinned against. Unpack the model directory under the
cache or point `--ufo-dir` at it.

`import model <name>-<restrict>` selects `restrict_<restrict>.dat` from inside
the model directory, the way MadGraph does, and the restriction's values become
the model's parameter defaults: a run with no param card of its own computes at
exactly the values MadGraph's generated `param_card.dat` would carry. A card
given to `integrate --param-card` that sets a parameter the restriction zeroes
to anything but zero is refused, because the restriction is also what pruned
the vertices that parameter feeds. The SMEFT model the validation
ladder gates is committed in the repository, so

```bash
printf 'import model SMEFTsim_topU3l_MwScheme_UFO-massless\ngenerate e+ e- > t t~ NP<=1\n' \
  | vibegraph integrate - --ufo-dir validation/ufo --run-card run_card.dat --out ee_to_ttx_smeft/
```

runs it out of a checkout. Every run embeds the restricted model it was built
from in its artifact, with its name, restrict card and digest, and `generate`
rebuilds the model from those bytes: it takes no `--ufo-dir`. Each artifact
also banks |M|² at a few fixed phase-space points per subprocess, and
`generate` refuses a build that no longer reproduces them to 1e-10, since the
banked cross section would then describe another matrix element. Both
artifacts, `diagrams.bin.zst` and `grid.bin.zst`, also record the version of
the diagram enumeration that produced their diagrams, and a build that
enumerates differently (a fixed sign, a diagram added or dropped) refuses
them by name: `enumerate` or `integrate` the card again. Squared-order constraints (`NP^2==1`,
`QCD^2<=2`, `aS=1`) are honoured by splitting each amplitude by coupling order
and keeping only the interference terms they select. `integrate` reports the
cross section of such a selection, which can be negative where only an
interference term is kept; `generate` refuses that case, since its events would
carry negative weights.

## Event weights

`generate --strategy` decides how the accept/reject sample becomes the file's
events. An accepted point has weight one, unless its weight was above its
channel's maximum: then it keeps the ratio as its weight.

- **`quota`** (the default) writes one weight for every event of the file,
  across all parts and processes. An event of weight `w` is written
  `floor(w) + Bernoulli(frac(w))` times, as copies.
  - Under `event_norm = average` (`IDWTUP = -4`) every weight is the
    integration's cross section. Under `sum` (`-3`) it is that over the
    number of events; under `unity` it is one.
  - Each part of a sum over final-state multiplicities (or sets of outgoing
    masses) gets `N·σₖ/σ` events, rounded so the counts sum to `N`: its share
    of the file is its integrated share. Under MLM matching that is the
    pre-shower cross section, as MadEvent's `@N` counts follow it; the shower's
    veto then applies each part's efficiency.
  - Each part is drawn on its own pass, and the parts are interleaved, so any
    first `n` events of the file are a fair sample of it.
- **`unit`** writes the same weight and copies, but leaves each part's share of
  the file to the sample. That is unbiased, because every channel of every part
  is drawn against one summed maximum; the shares scatter as a multinomial does.
- **`buffer`** writes those weights. Each part of a sum over multiplicities is
  normalised to its own integration, under the `IDWTUP` the card's
  `event_norm` names.

`stochastic-rounding` is retired: `quota` writes the same unit weights and
copies, on several parts too.

Shards of one integration generated with different seeds carry one weight under
`event_norm = average` (the default) or `unity`, whatever their sizes, so their
events can be concatenated as they are. Under `sum` each shard's weight is its
own `σ/N`.

A copy repeats an event's kinematics exactly. A detector simulation run on it
costs as much as on a new event, and adds no independent statistic. Since that
cost dwarfs generating the event, `quota` and `unit` buy fewer copies with
acceptance: they truncate the maxima at 0.003 of each channel's scanned cross
section, where `buffer` uses MadGraph's 0.01. Copies are still preferred to
truncating the tail, which would bias σ: showering, hadronisation and detector
simulation add their own randomness, so a copy's downstream record scatters.

Two levers move the copy share further:

- `--max-truncation SHARE` sets the share each channel's maximum leaves above
  itself; `0` takes the largest scanned weight.
- `--max-scale S` multiplies every maximum by a safety factor, dividing the
  acceptance by about `S`.

`integrate` stores its maxima at 0.003, so a `quota` or `unit` run reads them,
and a `buffer` run scans for its own unless it names `--max-truncation 0.003`.
The scan costs seconds, and the log says why it ran. `integrate
--no-maxima-scan` banks an artifact without them, for a run that will not
generate: its scan costs about one more iteration. A stopped run (below)
stores none either. `generate` scans an artifact that stores no maxima.

Measured over ten scan seeds each, as copy share and acceptance (σ unbiased
throughout):

| | `e+ e- > u u~ g g` (16 channels) | `p p > e+ e-` + `p p > e+ e- j`, `ptj = 80` |
|---|---|---|
| `--max-truncation 0.01` | 1.29% / 1.25% | 1.02% / 8.3% |
| `--max-truncation 0.003` (the `quota` and `unit` default) | 0.68% / 0.90% | 0.36% / 5.2% |
| `--max-truncation 0.001` | 0.49% / 0.84% | 0.15% / 3.5% |
| `--max-scale 2` at 0.01 | 0.54% / 0.62% | 0.20% / 4.2% |

The two levers trade about equally at equal acceptance.
`--scan-points share*K` (K times the integration's per-channel scan) steadies
the summed maximum from seed to seed, but barely moves the copy share.

The result's `duplicates` counts the records that are copies, and
`duplicate_share` is their share of the file; `parts` gives, per part, its
quota, the events drawn and written, its copies and its own pass's cross
section. The file carries the same numbers in a closing comment,
`vibegraph sample record`, after the last event, and every copy after an
event's first record carries a `#vibegraph copy k of m` line after its
particles, so an analysis can find them. A file concatenated from shards keeps
each shard's record, each describing its own shard.

## Watching a run

Standard output carries the result and nothing else, at every verbosity:
the `σ` line, the path written, the `check-events` report. The cross section
and its error are printed under the one SI-prefixed barn unit σ's magnitude
picks, the error to two significant figures and σ to the same decimal place:
`σ = 8.6812 ± 0.0023 ab`, `σ = 1.23457 ± 0.00012 pb`. The per-multiplicity
lines of a mixed-multiplicity card follow the same rule.
Everything the run has to say about itself goes to standard error, at a
level chosen by `-v`/`-q`/`--log-level`, with `--log-file` recording
everything at `trace` regardless, and `RUST_LOG` as the per-module override.

On a terminal, `integrate` and `generate` draw a status pane pinned below
the log: the process brief, the stage in progress and its bar, the running
σ ± err or the unweighting efficiency, and the cost of an integrand
evaluation. The integration bar is a projection, not a plan: a run
converging to a target error does not know how many iterations it needs, so
the bar's total is re-estimated from the current error every iteration, and
can move in either direction. Arrow keys change the visible level and
module scope; `q` or `^C` asks for a graceful stop, which finishes the
iteration, banks what completed, and writes a usable artifact. A second
press quits at once.

`integrate` takes the same request from a signal, with or without the pane:
the first SIGTERM or SIGINT, once the iterations have started, finishes the
iteration in flight, writes the artifact and ends the run with a result whose
`stop_reason` is `stopped`; a second signal takes the default action. The
stopped run skips the unweighting-maxima scan, and a request during the scan
abandons it, so the result follows the last iteration at once. That is
the signal a batch system sends before it kills a job. A signal before the
first iteration (during enumeration, compilation or the channel survey) takes
the default action at once, and so does any signal to `generate`; a stop
before an iteration is kept ends in a `support` refusal, since nothing was
measured. `generate` writes its event file under a hidden temporary name
beside it and renames it once complete, so a killed run leaves nothing under
the requested name.

`integrate --check` runs everything `integrate` does before its first
sampling point (every card, the model and the parton densities, enumeration,
flavour groups, cuts and the phase-space guards) and then reports `check ok`,
or fails with the refusal the full run would have ended in. It draws no
point and writes no artifact. Under `--output-ldjson` its `result` is
`{"check": "ok", "process", "model", "seed"}`.

## Output modes

A run picks one output mode, which formats its log lines, its progress and
its result or refusal together:

| mode | when | log | progress | result or refusal |
|---|---|---|---|---|
| plain | not a terminal, or `--no-tui` | text lines on standard error | not shown | text lines |
| rich | a terminal on both streams, or `--tui` | the pane's scrollback | the status pane | text lines, after the pane comes down |
| ldjson | `--output-ldjson` | one object per event | one object per event | one final object |

`--output-ldjson` is for a program reading the run. Standard output then
carries one JSON object per line and nothing else, in the order the run
produced them; the status pane is never drawn, and `--tui` with it is a
usage error. Every object has a `kind` and a `schema_version` (currently
`3`); a reader refuses a version it does not know. A new field can appear in
any object without a version bump, so a reader ignores fields it does not
know; removing, renaming or re-meaning a field, or changing the list of error
kinds, bumps the version.

- `log`: an event at the visible level, as `tracing-subscriber`'s JSON
  formatter writes it: `timestamp`, `level`, `target`, the event's `fields`
  (its text is `fields.message`) and, inside a stage, the `span` it ran in.
- `progress`: a progress measurement, at any level, in the same layout. Its
  `fields` are the progress stream's own: `stage`, `done`, `total` when the
  stage knows it, and the stage's extras. The `enumerate` stage counts the
  candidate particle assignments of one process line's alias expansion, those
  pruned as duplicates or charge-violating included, out of the expansion's
  size; its extras are `line` of `lines` (the process line, from 1),
  `subprocesses` enumerated in this line's walk and the running `diagrams`
  count over the card. The count restarts for each line, for each further
  coupling-order bound the automatic search tries, and for each core of a
  decay chain. The VEGAS stage's running `sigma`
  and `err` are in the integrand's natural units (GeV⁻² for a cross section,
  GeV for a width). The run's place in its phases (`phase`, `phases`) and a
  multi-group card's group (`group`, `groups`, `label`, `channels`) ride in
  `fields` too; both are described under [Where a run is](#where-a-run-is).
- `result`: the command's final object. `integrate`'s carries `process`,
  `model` (`label`, `digest`), `observable` and `unit` (`pb`, or `GeV` for a
  decay's width), `sigma`, `sigma_err`, `sigma_abs` (`Σ|w|`, the integral of
  the weight's modulus: `sigma` where no weight is negative, larger where an
  interference term cancels; `null` from `inspect` on an artifact older than
  format 30), `chi2_per_dof` (`null` over fewer than
  two iterations), `mu_f` (tagged by `type`: `no_densities`, `constant` with
  `gev`, `per_beam` with two, `per_event` with the `dynamical_scale_choice`),
  `seed`, `stop_reason` (`fixed_budget`, `target_met`, `target_forecast`,
  `max_iters`, `max_evals`, `stopped`, or `constant` for an integrand that is
  constant by construction; `target_forecast` is a `--target-rel` run whose
  pilot met the target and whose reported stage, sized to meet it in
  expectation, quotes an error above it), `target_rel` (the `--target-rel` asked for, `null` under
  `--fixed-budget`), `rel_err_quoted` (σ's relative error as `sigma_err`
  quotes it), `rel_err_scaled` (σ's error with each channel's variance
  widened to the scatter its iterations show, relative to `sigma_abs`: the
  number `--target-rel` is compared with) and `stop_denominator`
  (`sigma_abs`, what that relative error is relative to; `null` under
  `--fixed-budget`), `multiplicities` (each final-state phase space of a proton run:
  `final_state`, `process_ids`, `final_masses`, `channels` and its σ),
  `channels` (each channel's `key`, `alpha`, `neval` and σ), the `artifact`
  path and its `format_version`, its `enumeration_version` (the enumeration
  that produced the diagrams it banks, which a build must share to read it),
  its `model_reader_version` (how the UFO reader read the model it embeds,
  which a build must also share to read it; `1` for a format-24 or format-25
  artifact, which predates the field), `writer_version` (the vibegraph release, the crate version, that wrote the
  artifact; `null` for a format-24 artifact, which predates the field, records
  no writer and is still read as before; a commit hash is not recorded, so two
  builds of one source write the same bytes), `vibegraph_version` (the full
  version string of the binary that ran `integrate`; `null` from `inspect`),
  the `diagram_set_digest` of the diagrams it integrated, and
  `param_card` (whether a param card's text is banked).
  On a `[QCD]` card the object has `perturbative_order` (`NLO QCD`; a
  leading-order result has no such field), and its `sigma` and `sigma_err` are
  `σ_NLO`. Beside them are `lo` (`sigma`, `sigma_err`), `k_factor`,
  `k_factor_err`, `subtraction` (`dipoles`, or `fks_sectors` for a proton
  process with a parton in its final state), `parts` (each with `part`,
  `sigma`, `sigma_err`, `sigma_abs`, `chi2_per_dof`; by dipoles one of `born`,
  `virtual_plus_insertion`, `real_minus_dipoles` and, at proton beams,
  `collinear`; over sectors one of `born`, `virtual`, `integrated`,
  `real_minus_counterevents` and `remnants`, whose last two fields are `null`),
  `by_born` (over sectors, what each Born and the radiation off it add to `σ_NLO`:
  `subprocesses`, lists of PDG codes with the incoming partons first, `sigma`, `sigma_err`,
  `lo` with the same two, and `parts`, the same two for each part of the correction by
  its name; `null` by dipoles),
  `mu_r`,
  `alpha_s` at it, `n_f`, `sqrt_s`, `pdf` (`lhaid`, `set`, `member`, or `null`),
  `mode` (`run`, `fixed_order` or `matched`; `shower`, `pythia8` or `null`;
  `merging`, `fxfx` or `null`; `because`, the option or the run-card line that
  decided it),
  `virtual` (`provider`, `analytic` or `loops`; `because`, the option or what of
  the process decided it; `quarks_left_out`, the massive quarks whose closed
  loops the process card excludes, by name; `points`, those a one-loop
  amplitude was asked for at; `points_without_value`, how many of them had none;
  `fraction_without_value`, what those are of all the points asked by dipoles, and
  of `σ_LO` over sectors),
  `iterations` and `points`. It has no channels, no format versions and no
  digests; `artifact` is the path of `nlo.json`, whose `result` is this object.
  On a `[noborn=QCD]` card `perturbative_order` is `LO loop-induced`, and `sigma`
  is that cross section. The object has `subprocesses` (each with `label`, `pdg`,
  `sigma`, `sigma_err`; they sum to `sigma`), `alpha_s_powers` (the power of `αs`
  in the cross section, one for each that occurs), `amplitudes` (`diagrams`;
  `quarks_left_out`, the massive ones not in the loops; `subprocesses_with_tree`,
  those left out; `points` and `points_without_value` as above), `mu_r` and
  `alpha_s` (`null` where the scale is chosen per event, by
  `dynamical_scale_choice`, which is `null` where every scale is fixed), and
  `chi2_per_dof`; `artifact` is the path of `loop_induced.json`.
  A matched run has `matched` (`pythia8`), `mode` as above, `sigma_abs`,
  `negative_fraction` (of the events `generate` writes),
  `leading_order_without_virtual` (the share of the leading-order cross section
  at points without a one-loop amplitude), `parts` (each with
  `events`, `S` or `H`; `born_multiplicity`; `sigma`, `sigma_err`, `sigma_abs`), `virtual` as
  above, `iterations` and `artifact`, the path of `matched.bin.zst`.
  `inspect --output-ldjson` prints the same
  object for a saved artifact, with `stop_reason`, `target_rel`,
  `rel_err_quoted`, `rel_err_scaled` and `stop_denominator` `null`, since the artifact does not
  record how its run ended; with `--ranking <file>` its result carries
  `ranking_path` and the document under `ranking` instead. `generate`'s carries `events_written`,
  `events_drawn`, the `output` file, the `artifact` it read, the sample's own
  `sample_sigma` ± `sample_sigma_err`, the integration's `integration_sigma` ±
  `integration_sigma_err`, the `pull` between them, `maxima` (`stored` when
  the unweighting maxima `integrate` stored were read, `scanned` when this
  run scanned the frozen grids: a different `--scan-points` or
  `--max-truncation`, `--rescan`, or an artifact older than format 27) and
  `overweight_share` (the share of the sample's cross section carried by
  events above their channel's maximum), the `strategy` the file was written
  with, and `duplicate_share` (the share of the written records that repeat an
  event already written: the overweight tail under `stochastic-rounding` and
  `unit`, `0` under `buffer`); for matched next-to-leading-order events it also
  has `signs`, with the number of `negative_events` and the
  `integration_sigma_abs` that every event weighs up to its sign. `enumerate`'s carries
  the `artifact` and `summary_path` it wrote, with the `parameters_path` and
  `param_card_path` of the files described under
  [reporting a model's parameters](#reporting-a-models-parameters), the `svg_dir` (`null` when
  nothing was drawn) and the number of `drawings`, and the whole of
  `diagrams.json` under `summary`. `generate -o` writes `.gz` and `.zst`
  names compressed and any other name as plain text, and refuses another
  compression extension (`.xz`, `.bz2`, ...) by name.
- `refusal`: in place of a result, `error_kind` and `message`. A refused
  run writes no artifact, so this is its only record. An `artifact` refusal
  also carries `reason`, an object tagged by `kind`, so a caller never parses
  the message: `enumeration_version` (`found`, `expected`: the diagrams were
  enumerated by another version, so integrate again from the cards),
  `model_reader_version` (`found`, `expected`: the embedded model was read
  from its UFO by another reader version, so integrate again from the cards),
  `format_version` (`found`, `oldest`, `expected`), `model_digest`
  (`recorded`, `embedded`) and `diagram_set_digest` (`recorded`, `computed`),
  both a corrupt or edited file, `collider_energy` (`recorded`, `rebuilt`,
  `beams`: the cards no longer give the energy the artifact was integrated
  at), `process_reparsed` (`recorded`, `reparsed`), `unreadable` (not a
  decodable file) and `other`, for a disagreement the message alone describes.
  A new reason is a new value of the field, not a new error kind. Other kinds
  have no `reason`.

Values are at full precision in base units: picobarns and GeV, never an SI
prefix. The `error_kind` is one of a fixed list, which only a schema version
bump changes: `usage` (the flags), `card` (a proc, run or param card),
`model`, `process` (enumeration, compilation, or a process shape the
integrator refuses), `pdf` (the parton densities), `network` (a download
refused or failed), `support` (an integration whose points do not support a
result), `artifact` (a saved artifact unreadable or inconsistent), `io`
(another file or directory), and `run` (anything else that failed once the
inputs were accepted). `check-events` prints a report for a person and
refuses `--output-ldjson`.

### Phase timing

Under `--output-ldjson`, `integrate` and `generate` also write a `phase`
object when each phase of the run starts and another when it ends, at any
verbosity. Each is written and flushed as it happens, so a run killed from
outside (a batch system's `SIGKILL` at its time limit) still names the phase
it was in: the last `phase` record without its `end`. A `phase` is a new
`kind` under `schema_version` 1; a reader skips kinds it does not know.

| field | on | meaning |
|---|---|---|
| `event` | both | `start` or `end` |
| `phase` | both | the phase's name, below |
| `elapsed_s` | both | seconds since the process started, on a monotonic clock |
| `wall_s` | end | the phase's own wall time, `elapsed_s` at the end less at the start |
| `outcome` | end | `ok`, or `failed` when the phase ended in the run's refusal |
| `sizes` | end | the counts that explain the time, by phase (below); `{}` where none |

`integrate` enters, in order and each at most once: `input` (the card or
diagram artifact read, the model loaded), `enumerate` (from a proc card;
`subprocesses`, `diagrams`), `amplitude_probe` (each diagram set compiled
and evaluated at the probe points the artifact banks; `diagram_sets`), `pdf`
(proton beams), `compile` (flavour groups and one evaluator per subprocess
or group, with the cuts; `subprocesses`, `compiled_diagrams`, `helicities`,
`colour_flows`, and on proton beams `parts` and `flavour_groups`),
`channels` (the maps and the integrand over its channels; `channels`),
`alpha_survey` (the channel-weight survey; `points_per_iteration`,
`iterations`; on fixed-energy beams and decays it also builds the
per-diagram channel maps), `vegas` (every VEGAS iteration, the warm-up
included; `iterations`, `points`), `configurations` (the per-configuration
shares and channel records) and `bank` (the artifact written). The VEGAS
iterations inside `vegas` are the `progress` objects of the `vegas` stage.
`--check` ends after `channels`. A `[QCD]` card has no `amplitude_probe`,
`alpha_survey` or `configurations`, and its `compile` comes before `pdf`
(`subprocesses`, `real_subprocesses`); a `[noborn=QCD]` card has no `enumerate`
either. `generate` enters `input`, `pdf` and
`generate` (`channels`, `events_written`), the last resolved further by its
`compile`, `weight_scan` and `unweight` progress stages.

Without `--output-ldjson` the same records are log events: the start at
`debug`, the end at `info` as `phase vegas: 12.345 s (iterations 3, points
30000)`. `--log-file` records both.

### Where a run is

Two sets of extra fields in a `progress` object's `fields` say where in the run
the record is. They are new fields under `schema_version` 1: no existing field
changes meaning, and the order of the records is unchanged.

**The phase.** Every `progress` object carries `phase`, the 1-based count of
phases the run has entered so far, in the order of the `phase` records above
(so the `phase` of a `progress` object is a number, where a `phase` object's
`phase` is a name). It never decreases. From the moment the run knows which
phases it executes, each object also carries `phases`, that count:

| run | `phases` |
|---|---|
| `integrate`, proton beams, from a proc card | 10: `input`, `enumerate`, `amplitude_probe`, `pdf`, `compile`, `channels`, `alpha_survey`, `vegas`, `configurations`, `bank` |
| `integrate`, fixed-energy beams or a decay | 9: the same without `pdf` |
| `integrate` of a `[QCD]` card, proton beams, from a proc card | 7: `input`, `enumerate`, `compile`, `pdf`, `channels`, `vegas`, `bank`; 6 without `pdf` at fixed-energy beams |
| `integrate` of a `[noborn=QCD]` card | 6: `input`, `compile`, `pdf`, `channels`, `vegas`, `bank` |
| `integrate` from a diagram artifact | one fewer: no `enumerate` |
| `integrate --check` | the phases up to and including `channels` |
| `generate` | 3: `input`, `pdf`, `generate` |

`generate` knows its count before it starts. `integrate` knows whether it
reads the density set only once its run card is resolved, and a default run
card is read off the card's own enumeration, so objects written before that
(the `ufo_load` and `enumerate` stages) carry `phase` and no `phases`. Every
object after the first that carries `phases` carries the same `phases`. A run that is refused, or stopped by a
signal, ends at a phase no later than `phases`.

**The group.** A card whose lines differ in final-state multiplicity or in
outgoing masses is integrated as several groups, each over channels of its own
(the `multiplicities` of the `result`). A stage that runs once per group
carries, in each of its objects:

| field | meaning |
|---|---|
| `group` | the group's position, from 1 |
| `groups` | the number of groups |
| `label` | the group's process tag, `@1` (several, as `@1 @2`, when lines share its final state); its leg count, `3 legs`, when another group carries the same tags |
| `channels` | the group's channel count, once its channels are built |

The stages that carry them are `alpha_survey`, whose `channels` is the group's
and which restarts its `done` for each group, and `compile`, which compiles
each group's subprocesses in turn: its `channels` is absent, since the channels
are built later, and `groups` counts the card's groups before any is dropped
for being a single particle its cuts reject, which `alpha_survey` does not
count. A card of one group, and a fixed-energy run or a decay, reports
`group` 1 of `groups` 1. The `vegas`, `weight_scan` and `unweight` stages
run over the channels of all groups at once and carry no group.

**A monotone position.** `phase` alone never goes backwards. Within a phase, a
stage that runs per group is read by the pair (`group`, `done`): `group`
never decreases, and `done` rises within a group and restarts at the next, so
"survey iteration 3 of 6, group 2 of 4" is
(`phase`, `group`, `done`) = (7, 2, 3), and the triple is non-decreasing in
lexicographic order across the stream's `compile` and `alpha_survey` records.
No overall fraction is written. `phase / phases` is a progress bar that stays
put while a phase runs; a reader that wants one inside `alpha_survey` can use
`(group - 1 + done / total) / groups`, which is monotone there. The `done` of
other stages is not comparable across stages, and the `enumerate` count
restarts for each process line.

## Parallelism

`-j` sets the thread count for the integration. Thread count moves no bit:
the sampling is chunked deterministically over counter-based random
substreams, so `-j 16` writes the same artifact as `-j 1`. Job-level
parallelism comes from the artifact split described above.
