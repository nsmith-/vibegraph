"""`zt` has a vector current of each fermion and `wt` a left-handed one of each pair.
`V_quln` is a contact of four fermions that carries charge through each pair, one
structure per coupling order, and `V_qulnc` its conjugate. `V_uuee` has the structures and
couplings of `V_quln` on two neutral pairs; it is its own conjugate vertex, and as written
not a Hermitian interaction.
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

V_ntntzt = Vertex(name='V_ntntzt',
                  particles=[P.nt__tilde__, P.nt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_ZN})

V_etetzt = Vertex(name='V_etetzt',
                  particles=[P.et__tilde__, P.et, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_ZE})

V_utdtwp = Vertex(name='V_utdtwp',
                  particles=[P.ut__tilde__, P.dt, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_W})

V_dtutwm = Vertex(name='V_dtutwm',
                  particles=[P.dt__tilde__, P.ut, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_W})

V_ntetwp = Vertex(name='V_ntetwp',
                  particles=[P.nt__tilde__, P.et, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_V})

V_etntwm = Vertex(name='V_etntwm',
                  particles=[P.et__tilde__, P.nt, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_V})

V_quln = Vertex(name='V_quln',
                  particles=[P.ut__tilde__, P.dt, P.et__tilde__, P.nt],
                  color=['1'],
                  lorentz=[L.FFFFA, L.FFFFB, L.FFFFC, L.FFFFD, L.FFFFE,
                           L.FFFFF, L.FFFFG, L.FFFFH, L.FFFFJ, L.FFFFK],
                  couplings={(0, 0): C.GC_A, (0, 1): C.GC_B, (0, 2): C.GC_C,
                             (0, 3): C.GC_D, (0, 4): C.GC_E, (0, 5): C.GC_F,
                             (0, 6): C.GC_G, (0, 7): C.GC_H, (0, 8): C.GC_J,
                             (0, 9): C.GC_K})

V_qulnc = Vertex(name='V_qulnc',
                  particles=[P.dt__tilde__, P.ut, P.nt__tilde__, P.et],
                  color=['1'],
                  lorentz=[L.FFFFA, L.FFFFB, L.FFFFCc, L.FFFFDc, L.FFFFEc,
                           L.FFFFFc, L.FFFFGc, L.FFFFHc, L.FFFFJ, L.FFFFKc],
                  couplings={(0, 0): C.GC_Ac, (0, 1): C.GC_Bc, (0, 2): C.GC_Cc,
                             (0, 3): C.GC_Dc, (0, 4): C.GC_Ec, (0, 5): C.GC_Fc,
                             (0, 6): C.GC_Gc, (0, 7): C.GC_Hc, (0, 8): C.GC_Jc,
                             (0, 9): C.GC_Kc})

V_uuee = Vertex(name='V_uuee',
                  particles=[P.ut__tilde__, P.ut, P.et__tilde__, P.et],
                  color=['1'],
                  lorentz=[L.FFFFA, L.FFFFB, L.FFFFC, L.FFFFD, L.FFFFE,
                           L.FFFFF, L.FFFFG, L.FFFFH, L.FFFFJ, L.FFFFK],
                  couplings={(0, 0): C.GC_A, (0, 1): C.GC_B, (0, 2): C.GC_C,
                             (0, 3): C.GC_D, (0, 4): C.GC_E, (0, 5): C.GC_F,
                             (0, 6): C.GC_G, (0, 7): C.GC_H, (0, 8): C.GC_J,
                             (0, 9): C.GC_K})
