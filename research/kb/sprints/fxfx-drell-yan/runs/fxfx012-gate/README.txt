The showered gate of the merged sample with up to two jets, as read on 2027-01-01.

../fxfx012/s001.json to s010.json are vibegraph's ten runs (seeds 1 to 10, build a6ef691,
4 000 000 points x 6 iterations each, 100 000 events for seed 1 and 50 000 for the
others), banked with nlo_bank.py add --grids runN at qcut20_restored and qcut30_restored.

Here: <runs>-qcut<Q>-<bank>.json and .txt, the output of

  nlo_bank.py compare --shower qcut<Q>_restored --bank <bank> --b-bank ../fxfx012 --out ...

for ten runs, and of the same with --b <the seven event files> for seven.  <bank> is

  both   validation/nlo/fxfx/bank/dy4f_fxfx012, aMC@NLO's twenty runs
  s501   the ten of them whose generator.grids is "s501" (files s601 to s610),
         copied into a directory of their own; the gate was sized on this integration
  s502   the other ten (generator.grids "s502")

The gate's reading is the one against s501; the others are further readings.
