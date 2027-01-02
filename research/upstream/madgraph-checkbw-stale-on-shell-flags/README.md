# MadEvent: `checkbw` leaves on-shell flags set for later events

A MadGraph-only reproducer. It needs a stock MadGraph5_aMC@NLO with a Fortran
compiler, and nothing from vibegraph.

## What it shows

The default dynamical scale clusters a pair that sits on a resonance of the
event's own configuration by its invariant mass. `checkbw` marks such pairs in
`isbw`, but clears only the marks of the current configuration's propagators. A
pair marked while another configuration was integrated stays marked, so a later
event can be clustered with a resonance its configuration does not have. Its
scale then depends on the events generated before it.

`u u~ > c c~ e+ e- mu+ mu-` at `QCD=0` and `lpp = 0` isolates this: no cross
section reads the scale, so clearing the flags can change only `SCALUP` and
`AQCDUP`. On 3.7.1, `SCALUP` changes on 27 of the 4563 events that the two runs
share, and σ is identical.

## Status

**Not filed.** The draft is [`report-draft.md`](report-draft.md).

**Present in 3.7.1** (ran). **3.5.17, 3.8.1 and the development branches are not
checked**, and upstream asks for the latest LTS or the latest release, so one of
them has to be run before filing.

## Where

`Template/LO/SubProcesses/cluster.f:414-431` at `b7687064` (3.7.1), in `checkbw`:

```fortran
      do i=-1,-(nexternal-3),-1
        icl(i)=icl(iforest(1,i,this_config))+
     $     icl(iforest(2,i,this_config))
        isbw(icl(i))=.false.
        call cut_bw(p)
        if(OnBW(i))then
          nbw=nbw+1
          ibwlist(1,nbw)=icl(i)
          ibwlist(2,nbw)=i
          isbw(icl(i))=.true.
        endif
      enddo
```

## Root cause

- *Verified* (the run below): clearing all of `isbw` at the top of `checkbw`
  changes the printed scale of events whose momenta are the same.
- *Verified* (an instrumented run of the same process): on 142 of 10 000 written
  events a pair was clustered as a resonance that is not in the event's own
  `ibwlist`. On 86 of them the scale differs from the one without the extra flags.
- *From source:* `isbw` is indexed by leg set and shared by every configuration a
  job integrates, and nothing else resets it.
- *Not measured:* any cross section whose weight reads the scale.

## Versions tested

| version | commit |
|---|---|
| 3.7.1 | `b7687064` |

2027-01-02, Linux x86-64, Python 3.11 and gfortran from vibegraph's `madgraph`
pixi environment (conda-forge):

```
MG5=/path/to/MG5_aMC/bin/mg5_aMC ./repro.sh /tmp/isbw
```

It takes about 25 minutes on four cores. MadGraph's `LDFLAGS` needed `-lstdc++`
in that environment.

## Expected against actual

**Expected:** `SCALUP` differs on 0 shared events.

**Actual**, 3.7.1, seed 21:

```
stock    sigma 7.142753931855355e-07 pb, 10000 events
cleared  sigma 7.142753931855355e-07 pb, 10000 events
events in both files: 4563; SCALUP differs on 27
  SCALUP stock   187.2995  cleared   500.0000
  SCALUP stock   500.0000  cleared   377.7555
  SCALUP stock   204.5482  cleared   500.0000
  SCALUP stock   207.0265  cleared   500.0000
  SCALUP stock   213.0413  cleared   500.0000
expected: 0. The scale is a function of the event and its configuration
```

**Control:** two runs at one seed keep only about half of their events in common,
stock or not. Three stock runs at seed 21 were compared pairwise (4481, 4597 and
4432 shared events), and `SCALUP` differs on none.
