# Drell-Yan plus jets at NLO in four flavours, from aMC@NLO

Cards for `validation/madgraph/gen_fxfx_samples.sh`, which the header of that
script documents.

| File | What it is |
|---|---|
| `dy4f_0j.mg5`, `dy4f_1j.mg5`, `dy4f_2j.mg5` | `p p > e+ e-` plus 0, 1, 2 jets at NLO QCD, `/ b t` |
| `dy4f_fxfx01.mg5`, `dy4f_fxfx012.mg5` | the same with 0 + 1 and 0 + 1 + 2 jets, for FxFx |
| `dy4f_0j_run_card.dat` | events for Pythia 8, scales fixed at the Z mass |
| `dy4f_1j_run_card.dat` (also for two jets) | fixed order, anti-kT jets of R = 0.4, pT > 30 GeV, abs(eta) < 4.5 |
| `dy4f_fxfx_run_card.dat` | FxFx (`ickkw = 3`), generation cut 10 GeV |
| `m60_120_cuts.f` | the upper edge of the lepton-pair mass window, 120 GeV |
| `summarise_events.py` | S and H events, signs, cross section per multiplicity |
| `bank/<process>/s<seed>.json` | one independent run, reduced to a summary (below) |
| `bank/<process>/combined.<shower>.json` | the runs against each other: means, errors, scatter, what a comparison can resolve |

The parameter card is `../amcatnlo/param_card.dat`, the PDF set
NNPDF30_nlo_as_0118_nf_4 (lhaid 260400). `/ b t` removes the heavy quarks from
the loops and the counterterms, not from the gluon Sudakov exponent of the FxFx
weights: `SubProcesses/cluster.f` adds `g > Q Q~` for every flavour above
`maxjetflavor` with the mass of the parameter card.

The events are showered by `validation/pythia/nlo_shower.py`, which holds the
settings aMC@NLO's own script writes, each with its source line, and drives
`nlo_shower.cc`.

## The banked samples

`validation/madgraph/bank_fxfx_samples.sh` makes them: each run integrates from
scratch with its own seed, writes 100 000 events, and is showered at four Pythia
seeds. The event files are not kept. `validation/pythia/nlo_bank.py` describes
the format, prints a bank against itself (`null`) and compares new event files
with it (`compare`), for instance

    pixi run -e pythia python validation/pythia/nlo_bank.py compare \
        --bank validation/nlo/fxfx/bank/dy4f_fxfx01 --shower qcut20 \
        --b run1.lhe.gz run2.lhe.gz run3.lhe.gz run4.lhe.gz run5.lhe.gz \
        --pdf validation/pdf/NNPDF30_nlo_as_0118_nf_4

| Process | Shower | What it is |
|---|---|---|
| `dy4f_0j` | `qed_off` | matched, no merging; the comparison |
| | `qed_on` | one run with aMC@NLO's default QED shower; not for comparison |
| `dy4f_0j_fold221`, `dy4f_0j_fold441` | `qed_off` | the same with the S events folded (`folding = 2, 2, 1` and `4, 4, 1`) |
| `dy4f_fxfx01` | `qcut20`, `qcut30` | FxFx at `qCut` 20 and 30 GeV, `nJetMax = 1`, QED shower off |
| `dy4f_fxfx01_fold221` | the same | with the S events folded `2, 2, 1` |
| `dy4f_fxfx01_fold441` | the same | folded `4, 4, 1`, one run: for its negative fractions, too small to compare with |
| `dy4f_fxfx012` | `qcut20`, `qcut30` | the same as `dy4f_fxfx01` with up to two jets, `nJetMax = 2` |
| | `qcut20_restored`, `qcut30_restored` | the same events with the weight put back that the unweighting loses (below) |

aMC@NLO accepts an integrand value above its unweighting bound as one event of
the usual weight, so its files miss the excess. In `dy4f_0j` that is 0.1 % of
`Σ|w|`; in the one-jet multiplicity of `dy4f_fxfx01` it is 2.4 %, more than
half of it negative, and those events add up to 1.9 ± 0.7 % more than the integrated
cross section (`events_over_integrated_1`). The bank therefore normalises each
multiplicity to its line of the `<init>` block. What is left was measured by
giving 100 000 events their lost weight back and comparing the same events with
and without it: the merged cross section moves by +0.24 % at `qCut = 20`
(+0.12 % at 30), the rates of one and more jets by +0.5 to +0.9 %, and the bins
of the shapes by at most about 1.2 % where they are measured to better than
0.5 %.

The same loss moves 12 pb of the one-jet multiplicity from H to S, which no
normalisation by multiplicity repairs: the H cross section of `dy4f_fxfx01` is
low by about 2.5 %, more than its quoted error. For FxFx, `compare` therefore
prints S and H as not gated and leaves them out of the verdict; matched samples
are still judged by them.

## Folded samples

A generator may instead write an event above its bound as several records of the
usual weight; vibegraph does. Those records are one draw: where the event lands
they all land, so counting them as independent understates the error of that bin.
Records whose legs all have the same momenta as written are therefore added up,
after the average over the Pythia seeds, before any error is taken, wherever in
the file they are. The means do not change. A summary's
`draws` holds the records, the draws and the largest draw, and `compare` prints
them. One without it is from aMC@NLO, which writes no event twice.

Folding removes negative S events but is not neutral for the shower: aMC@NLO
writes the starting scale of one fold, picked by the modulus of its weight, where
unfolded negative events subtract at theirs. The mean `SCALUP` of S events falls
from 30.37 GeV to 29.96 (`2, 2, 1`) and 29.77 (`4, 4, 1`), and the leading-jet
`pT` and `pT(ee)` shapes at low `pT` move by one to two percent. Compare a folded sample with the bank
of the same folding. A summary without a `folding` entry is unfolded.

## The sample with up to two jets

It holds two integrations (`generator.grids`), each with its own grids and seed and
ten event runs on it: `s501` with seeds 601 to 610, `s502` with 611 to 620. An
integration costs 21 CPU-hours and 100 000 events 0.6. The scatter of runs on one
integration shows the events' fluctuation only; the integration's error, the larger
part of most rates, is in each summary, and `nlo_bank.py` counts it once per
integration. `compare --integration s502` reads one integration against the other.

It was made with three patches of `validation/madgraph/patches/`, which
`gen_fxfx_samples.sh patch` applies to the process directory: a looser request for
the small channels in the grid step, a faster Sudakov exponent, and a record of
each event's excess over the unweighting bound. The first served `s501` only and is not worth using again: it made the grids of 66
channels poor, which were then trained without it, and saved no time. `s502` and the
commands below leave it out (it does nothing unless `VG_GRID_FLOOR` is set).

**Compare with the `_restored` choices.** aMC@NLO's unweighting loses 2.6 % of the
absolute weight of the one-jet events and 8.5 % of the two-jet ones, so that their
signed sums are 2.6 ± 0.6 % and 5.4 ± 1.6 % above the integrals; with the weight put
back they agree. After the merging that is +0.4 % on the cross section and +1.2 % on the
rate of one jet (`qCut` 20), and up to 2 % in a bin of a shape.

    G=validation/madgraph/gen_fxfx_samples.sh
    bash $G generate dy4f_fxfx012 && bash $G patch dy4f_fxfx012
    bash $G run dy4f_fxfx012 MC dy4f_fxfx grids iseed=501 nevents=0 req_acc=0.005
    python3 validation/madgraph/fxfx_grid_check.py DIR --out grids.json
    bash validation/madgraph/fxfx_grids.sh save DIR grids012.tar.xz
    GRIDS=s501 bash validation/madgraph/bank_fxfx_samples.sh dy4f_fxfx012 601
    python3 validation/madgraph/fxfx_overflow.py collect DIR s601    # before the next seed

MadGraph's absolute cross section, which weights its events, is 4 % low for two jets,
because MINT averages iterations with weights of 1/error. The signed integrals that
normalise this bank are right within their errors. `fxfx_readings.py DIR s601 ...`
prints both beside two readings without that average.

`validation/madgraph/fxfx_born.py DIR OUT --seed N` computes the Born entry of the S-events
alone on the finished grids, by class of Born process: 1588.6 ± 0.6, 691.4 ± 1.1 and
421.5 ± 1.0 pb with 0, 1 and 2 jets, the mean over both integrations' grids.

The `_restored_channels` choices are the same events with each channel at its integral
from the event step. They are informational: do not gate on them. They move no bin by
more than 0.27 of the bank's error, as `validation/pythia/fxfx_channel_shift.py` shows.
