"""Eight vertices, the anti-fermion first.

`V_utdthp` and `V_dtuthm` are a charged scalar's vertex and its Hermitian partner, each
with both chiral Yukawas and the derivative current; `V_utdtwp` and `V_dtutwm` a charged
vector's, each with the left-handed current, the tensor dipole and the
momentum-difference coupling. Every term but the left-handed current has a complex
coefficient and a coupling order of its own.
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

V_utdtwp = Vertex(name='V_utdtwp',
                  particles=[P.ut__tilde__, P.dt, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2, L.FFV3, L.FFV5],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_T, (0, 2): C.GC_V})

V_dtutwm = Vertex(name='V_dtutwm',
                  particles=[P.dt__tilde__, P.ut, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2, L.FFV4, L.FFV6],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_TC, (0, 2): C.GC_VC})

V_utdthp = Vertex(name='V_utdthp',
                  particles=[P.ut__tilde__, P.dt, P.hp__plus__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2, L.FFS3],
                  couplings={(0, 0): C.GC_YL, (0, 1): C.GC_YR, (0, 2): C.GC_YD})

V_dtuthm = Vertex(name='V_dtuthm',
                  particles=[P.dt__tilde__, P.ut, P.hp__minus__],
                  color=['1'],
                  lorentz=[L.FFS2, L.FFS1, L.FFS3],
                  couplings={(0, 0): C.GC_YLC, (0, 1): C.GC_YRC, (0, 2): C.GC_YDC})

V_wtzthp = Vertex(name='V_wtzthp',
                  particles=[P.wt__minus__, P.zt, P.hp__plus__],
                  color=['1'],
                  lorentz=[L.VVS1],
                  couplings={(0, 0): C.GC_HWZ})

V_wtzthm = Vertex(name='V_wtzthm',
                  particles=[P.wt__plus__, P.zt, P.hp__minus__],
                  color=['1'],
                  lorentz=[L.VVS1],
                  couplings={(0, 0): C.GC_HWZ})
