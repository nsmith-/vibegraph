"""The fermion vertices, and the charged boson ones in both charge states. `V_sthmwp` lists
its particles in another order than its partner `V_wmhpst`.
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

V_ututst = Vertex(name='V_ututst',
                  particles=[P.ut__tilde__, P.ut, P.st],
                  color=['1'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_SU})

V_dtdtst = Vertex(name='V_dtdtst',
                  particles=[P.dt__tilde__, P.dt, P.st],
                  color=['1'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_SD})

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

V_utdthp = Vertex(name='V_utdthp',
                  particles=[P.ut__tilde__, P.dt, P.hp__plus__],
                  color=['1'],
                  lorentz=[L.FFS2],
                  couplings={(0, 0): C.GC_H})

V_dtuthm = Vertex(name='V_dtuthm',
                  particles=[P.dt__tilde__, P.ut, P.hp__minus__],
                  color=['1'],
                  lorentz=[L.FFS3],
                  couplings={(0, 0): C.GC_H})

V_wmhpst = Vertex(name='V_wmhpst',
                  particles=[P.wt__minus__, P.hp__plus__, P.st],
                  color=['1'],
                  lorentz=[L.VSS1, L.VSS2],
                  couplings={(0, 0): C.GC_A, (0, 1): C.GC_B})

V_sthmwp = Vertex(name='V_sthmwp',
                  particles=[P.st, P.hp__minus__, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.SSV1, L.SSV2],
                  couplings={(0, 0): C.GC_AC, (0, 1): C.GC_BC})

V_wmzthp = Vertex(name='V_wmzthp',
                  particles=[P.wt__minus__, P.zt, P.hp__plus__],
                  color=['1'],
                  lorentz=[L.VVS1, L.VVS2, L.VVS3],
                  couplings={(0, 0): C.GC_C, (0, 1): C.GC_D, (0, 2): C.GC_E})

V_wpzthm = Vertex(name='V_wpzthm',
                  particles=[P.wt__plus__, P.zt, P.hp__minus__],
                  color=['1'],
                  lorentz=[L.VVS1, L.VVS2, L.VVS3],
                  couplings={(0, 0): C.GC_CC, (0, 1): C.GC_DC, (0, 2): C.GC_EC})

V_wmzthpst = Vertex(name='V_wmzthpst',
                    particles=[P.wt__minus__, P.zt, P.hp__plus__, P.st],
                    color=['1'],
                    lorentz=[L.VVSS1],
                    couplings={(0, 0): C.GC_F})

V_wpzthmst = Vertex(name='V_wpzthmst',
                    particles=[P.wt__plus__, P.zt, P.hp__minus__, P.st],
                    color=['1'],
                    lorentz=[L.VVSS1],
                    couplings={(0, 0): C.GC_FC})
