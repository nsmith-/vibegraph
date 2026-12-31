# Drell-Yan plus jets at NLO in four flavours, from aMC@NLO

Cards for `validation/madgraph/gen_fxfx_samples.sh`, which the header of that
script documents. No cross section is banked here.

| File | What it is |
|---|---|
| `dy4f_0j.mg5`, `dy4f_1j.mg5`, `dy4f_2j.mg5` | `p p > e+ e-` plus 0, 1, 2 jets at NLO QCD, `/ b t` |
| `dy4f_fxfx01.mg5`, `dy4f_fxfx012.mg5` | the same with 0 + 1 and 0 + 1 + 2 jets, for FxFx |
| `dy4f_0j_run_card.dat` | events for Pythia 8, scales fixed at the Z mass |
| `dy4f_1j_run_card.dat` (also for two jets) | fixed order, anti-kT jets of R = 0.4, pT > 30 GeV, abs(eta) < 4.5 |
| `dy4f_fxfx_run_card.dat` | FxFx (`ickkw = 3`), generation cut 10 GeV |
| `m60_120_cuts.f` | the upper edge of the lepton-pair mass window, 120 GeV |
| `summarise_events.py` | S and H events, signs, cross section per multiplicity |

The parameter card is `../amcatnlo/param_card.dat`, the PDF set
NNPDF30_nlo_as_0118_nf_4 (lhaid 260400). `/ b t` removes the heavy quarks from
the loops and the counterterms, not from the gluon Sudakov exponent of the FxFx
weights: `SubProcesses/cluster.f` adds `g > Q Q~` for every flavour above
`maxjetflavor` with the mass of the parameter card.

The events are showered by `validation/pythia/nlo_shower.cc` with
`validation/pythia/amcatnlo_shower.cmnd`, and `amcatnlo_fxfx.cmnd` appended for
the merged ones. The driver has to be built and run against the Pythia of the
`madgraph` environment: the `pythia` environment has no LHAPDF.
