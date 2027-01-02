"""Ten vertices, the anti-fermion first.

`zt` has a vector current only. `xt` and `ht` are neutral and carry every structure of
their spin beside a plain coupling on `ut`; on `dt` they have the plain coupling alone.
`wt` and `hp` are charged and carry the same structures on `ut~ dt`, and their
Hermitian images on `dt~ ut`.
"""

from object_library import all_vertices, Vertex
import particles as P
import couplings as C
import lorentz as L

V_ututzt = Vertex(name='V_ututzt',
                  particles=[P.ut__tilde__, P.ut, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_ZU})

V_dtdtzt = Vertex(name='V_dtdtzt',
                  particles=[P.dt__tilde__, P.dt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_ZD})

V_ututxt = Vertex(name='V_ututxt',
                  particles=[P.ut__tilde__, P.ut, P.xt],
                  color=['1'],
                  lorentz=[L.FFV1, L.FFVA, L.FFVB, L.FFVC, L.FFVD, L.FFVE, L.FFVF,
                           L.FFVG, L.FFVM, L.FFVN, L.FFVO, L.FFVQ],
                  couplings={(0, 0): C.GC_XU, (0, 1): C.GC_A, (0, 2): C.GC_B,
                             (0, 3): C.GC_C, (0, 4): C.GC_D, (0, 5): C.GC_E,
                             (0, 6): C.GC_F, (0, 7): C.GC_G, (0, 8): C.GC_M,
                             (0, 9): C.GC_N, (0, 10): C.GC_O, (0, 11): C.GC_Q})

V_dtdtxt = Vertex(name='V_dtdtxt',
                  particles=[P.dt__tilde__, P.dt, P.xt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_XD})

V_ututht = Vertex(name='V_ututht',
                  particles=[P.ut__tilde__, P.ut, P.ht],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFSH, L.FFSJ, L.FFSK, L.FFSL],
                  couplings={(0, 0): C.GC_HU, (0, 1): C.GC_H, (0, 2): C.GC_J,
                             (0, 3): C.GC_K, (0, 4): C.GC_L})

V_dtdtht = Vertex(name='V_dtdtht',
                  particles=[P.dt__tilde__, P.dt, P.ht],
                  color=['1'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_HD})

V_utdtwp = Vertex(name='V_utdtwp',
                  particles=[P.ut__tilde__, P.dt, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2, L.FFVA, L.FFVB, L.FFVC, L.FFVD, L.FFVE, L.FFVF,
                           L.FFVG, L.FFVM, L.FFVN, L.FFVO, L.FFVQ],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_A, (0, 2): C.GC_B,
                             (0, 3): C.GC_C, (0, 4): C.GC_D, (0, 5): C.GC_E,
                             (0, 6): C.GC_F, (0, 7): C.GC_G, (0, 8): C.GC_M,
                             (0, 9): C.GC_N, (0, 10): C.GC_O, (0, 11): C.GC_Q})

V_dtutwm = Vertex(name='V_dtutwm',
                  particles=[P.dt__tilde__, P.ut, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2, L.FFVAc, L.FFVBc, L.FFVCc, L.FFVDc, L.FFVEc, L.FFVFc,
                           L.FFVGc, L.FFVM, L.FFVN, L.FFVOc, L.FFVQc],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_Ac, (0, 2): C.GC_Bc,
                             (0, 3): C.GC_Cc, (0, 4): C.GC_Dc, (0, 5): C.GC_Ec,
                             (0, 6): C.GC_Fc, (0, 7): C.GC_Gc, (0, 8): C.GC_Mc,
                             (0, 9): C.GC_Nc, (0, 10): C.GC_Oc, (0, 11): C.GC_Qc})

V_utdthp = Vertex(name='V_utdthp',
                  particles=[P.ut__tilde__, P.dt, P.hp__plus__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFSH, L.FFSJ, L.FFSK, L.FFSL],
                  couplings={(0, 0): C.GC_HP, (0, 1): C.GC_H, (0, 2): C.GC_J,
                             (0, 3): C.GC_K, (0, 4): C.GC_L})

V_dtuthm = Vertex(name='V_dtuthm',
                  particles=[P.dt__tilde__, P.ut, P.hp__minus__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFSH, L.FFSJc, L.FFSKc, L.FFSLc],
                  couplings={(0, 0): C.GC_HP, (0, 1): C.GC_Hc, (0, 2): C.GC_Jc,
                             (0, 3): C.GC_Kc, (0, 4): C.GC_Lc})
