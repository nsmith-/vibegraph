# FxFx Sudakov exponents from MadGraph's routine

`reference.csv` is the output of `QCDsudakov` in the pinned MadGraph5_aMC@NLO's
`Template/NLO/SubProcesses/cluster.f`, over lists of coloured lines and intervals
of the clustering scale. `madgraphs_own_routine_gives_the_same_exponents` in
`vibegraph-lib/tests/fxfx_sudakov.rs` reads it in the default test suite.

## Regenerating

```bash
bash validation/nlo/fxfx_sudakov/gen_reference.sh
```

needs `gfortran` and the `mg5amcnlo` submodule. The script cuts the Sudakov
section out of `cluster.f` by the file's own banner comments, because the rest of
the file includes headers that only a generated process has, and links it
unmodified with the template's `dgauss.f` and `alfas_functions.f`.

## Columns

`light` is `maxjetflavor`. `typeN,massN` are up to three lines in the routine's
numbering (1 quark, 2 massive quark, 3 gluon, 4 and 5 infinitely heavy triplet and
octet; 0 for none). `lowest, lower, upper` are its arguments `q0, q1, q2`.
`exponent` and `first_order` are its two results, before the caps their caller
applies.

The coupling is the LO template's `ALPHAS` at `alpha_s(M_Z) = 0.118` and two
loops, which `coupling::alphas` reproduces. The NLO template interpolates that
routine on a grid, and a run with an LHAPDF set uses neither; the table is a check
of the exponent, not of the coupling. The quark masses in the gluon's splitting are
`m_b = 4.7`, `m_t = 173`, the others zero.
