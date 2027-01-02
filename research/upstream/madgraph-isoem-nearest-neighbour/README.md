# MadEvent: `isoEM` rejects every lepton or photon inside the isolation cone

A MadGraph-only reproducer. It needs a stock MadGraph5_aMC@NLO with a Fortran
compiler, and nothing from vibegraph.

## What it shows

With `ptgmin > 0` the run card isolates photons by Frixione's rule: inside
`R0gamma`, the transverse momenta out to a distance `ΔR` may add up to
`epsgamma·pT_γ·((1 − cos ΔR)/(1 − cos R0gamma))^xn`. `isoEM = T` applies the rule
to the charged leptons and the other photons too. There `cuts.f` reads the limit
at the wrong distance: that of the entry before, in a list whose first entry is
the photon itself. The nearest lepton or photon inside the cone is compared with
the limit at `ΔR = 0`, which is zero, and always rejects the event.

So with `isoEM = T` any charged lepton or second photon within `R0gamma` of a
photon removes the event, however soft, where the card describes a limit that lets
a soft one in. The isolation from partons, a few lines above, is right. A process
with one photon and no charged lepton is not affected, nor is any card with
`xn = 0`, where the limit does not depend on the distance.

`u u~ > a e+ e-` at `lpp = 0` shows it. The isolation is recomputed on the written
events: as generated, none has a lepton inside the cone; with the index corrected
about 1 % do, all inside the card's formula, and σ rises by about 1 %.

## Status

**Not filed.** The draft is [`report-draft.md`](report-draft.md).

**Present** in 3.7.1, in the latest release (3.8.2) and in the latest LTS
(3.5.18): all ran, and the isolation block of `cuts.f` is the same text in all three.

## Where

`Template/LO/SubProcesses/cuts.f:1184-1207` at `b7687064` (3.7.1), `:1271` in
3.8.2 for the last comparison:

```fortran
c First of list must be the photon: check this, and drop it
            ...
            do i=2,nem
              if(dble(drlist(isorted(i))).le.R0gamma)then
                nin=nin+1
                Etsum(nin)=Etsum(nin-1)+pt(pem(0,isorted(i)))
              endif
            enddo
            do i=1,nin
              alliso=alliso .and.
     #          Etsum(i).le.chi_gamma_iso(dble(drlist(isorted(i))),
     #                                    R0gamma,xn,epsgamma,ptg)
            enddo
```

## Root cause

- *From source:* `Etsum(i)` is the sum out to partner `i`, which is entry `i+1` of
  the sorted list because entry 1 is the photon. The limit is read at entry `i`.
- *Verified* (the run below): reading it at `isorted(i+1)` gives events with a lepton
  inside the cone, every one within the formula, and a larger σ.

## Versions tested

| version | commit |
|---|---|
| 3.7.1 | `b7687064` |
| 3.8.2, the latest release | `69317a4c` |
| 3.5.18, the latest LTS | `a85fa779` |

2027-01-02, Linux x86-64, Python 3.11 and gfortran from vibegraph's `madgraph`
pixi environment (conda-forge):

```
MG5=/path/to/MG5_aMC/bin/mg5_aMC ./repro.sh /tmp/isoem
```

It takes a few minutes.

## Expected against actual

**Expected:** the same σ and the same number of events from both.

**Actual**, seed 21, 20000 events:

| version | | σ (pb) | events with a lepton inside the cone | of them outside the formula |
|---|---|---|---|---|
| 3.7.1 | stock | 0.01642(3) | 0 | 0 |
| | fixed | 0.01660(3) | 208 | 0 |
| 3.8.2 | stock | 0.01649(3) | 0 | 0 |
| | fixed | 0.01665(3) | 200 | 0 |
| 3.5.18 | stock | 0.01647(3) | 0 | 0 |
| | fixed | 0.01663(3) | 199 | 0 |
