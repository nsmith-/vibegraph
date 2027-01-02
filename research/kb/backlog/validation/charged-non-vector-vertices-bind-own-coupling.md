---
type: Backlog Item
title: "Charged scalar and tensor vertices still carry their own coupling"
description: "bound_coupling exchanges couplings only for charged vector currents; a charged Higgs/Goldstone Yukawa or a W–t–b dipole with a complex coefficient would evaluate the CP conjugate."
area: validation
state: open
priority: medium
closes_when: "Each Lorentz structure of a charged fermion–fermion–boson vertex maps to its Hermitian image and the vertex carries the conjugate interaction's coupling on that image, pinned by a MadGraph row at a complex coefficient."
blocked_by: []
opened: 2026-10-26
tags: [ckm, coupling, convention, smeft, crossing]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-26}
sources:
  - {id: v3, resource: "../../sprints/ckm-no-b-mass/sessions/V3-report.md", title: "ckm-no-b-mass V3 report, Found 2"}
---
Diagram enumeration binds a vertex by its particles read all-incoming, while the
UFO lists them all-outgoing. For a charged vector current
(`γ^μ` with `P_L`, `P_R`, `γ⁵` or the identity), `UFOModel::bound_coupling`
(`vibegraph-lib/src/ufo/mod.rs`) now takes the Hermitian-conjugate interaction's
coupling, which is what MadGraph evaluates.

Every other charged vertex keeps its own coupling: chiral scalars (`FFS`, a
charged Higgs or Goldstone) and tensor or derivative structures (SMEFTsim's
W–t–b dipoles). The same all-incoming reading conjugates their Lagrangian
coefficients, and a name-keyed exchange would be wrong because the conjugate's
same-name term is the opposite chirality (the SM `[c~, b, G+]` / `[b~, c, G-]`
pair lists `FFS1, FFS3` crosswise). With a complex coefficient (a CP-odd Wilson
coefficient, a complex charged-Higgs Yukawa) `|M|²` would be the CP conjugate.

The SM's charged scalars carry real couplings at every banked restriction, so
nothing banked moves today.

**Wider than the title (2027-01-02, sprint P's
[R1](../../sprints/v06-backlog-sweep/sessions/R1-report.md)).** Twelve MadGraph rows now hold these
vertices, as known-wrong comparisons. The chiral scalars are wrong at complex coefficients only. A
charged `Sigma` dipole with a projector, and a charged vertex that reads a fermion's momentum, are
wrong at **real** coefficients too, by 14% and 48% on their rows. Without a fix, such a vertex should be
refused.

**Wrong at default parameters in public models (A1's census, 2027-01-02).** It compares the bound values of 296
models. `2HDM_UFO` and `2HDM_NLO` have 108 such terms each, flavour-changing neutral Yukawas among them;
the 331 model has 108, `TopFCNC_model_ATLAS` 24, `ALP_chiral_UFO` 16, five NMSSM models 8 each, and the Zp2HDM,
SeesawTypeIII and RPVMSSM archives 3 to 6 each. `MSSM_SLHA2` of the MadGraph
checkout has 4, on `x2- x1+ A0` and its conjugate: the sign is wrong, 6.5093e-4 against -6.5093e-4.

**Size (A1, 2027-01-02, one seed).** `b b~ > x1+ x2-` at 1500 GeV on `MSSM_SLHA2`'s own default card: 9.365(6) fb,
where MadGraph 3.7.1 gives 6.816(5). That is 37% high. With A1's fix it is 6.818(4).
The orchestrator's own runs of that card, before the fix (72caaf3c) and 5 seeds a side: 9.3609(20) fb against
MadGraph's 6.8162(28), 37.3% high.

**Boson-only vertices have it too (A1, 2027-01-02).** At the default card of `MSSM_SLHA2` the A0 graph of `b b~ > w+ h-`, and of its conjugate,
has the wrong sign against the h, H and top graphs. `A0 W H` has a real coupling beside an imaginary `h W H`, so the error does not
cancel. By A1's census every model of 2HDM, MSSM, NMSSM or Zp2HDM type has it. Fixed on its branch; the size in σ is
below.

**Sizes and releases (A1, 2027-01-02; `MSSM_SLHA2` default card, 1500 GeV, 5 seeds a side).**

| process | before | after | MadGraph 3.7.1 | wrong in |
|---|---|---|---|---|
| `b b~ > w+ h-` | 713.64(10) fb | 17.422(5) | 17.434(5) | every release; 530 fb up to v0.2.2, 714 fb from v0.2.3 |
| `b b~ > x1+ x2-` | 9.363(3) fb | 6.817(2) | 6.814(2) | v0.2.3 to v0.5.1 |

The first is **41 times too high**: the graphs nearly cancel, and the wrong sign of `W H+ A` removes the cancellation. Toy models show the other
forms, up to a factor of 2.8, in v0.2.0 to v0.5.1.
