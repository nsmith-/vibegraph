"""Two particles, or two antiparticles, on one fermion line of a scalar vertex: two
different fermions (`V_atbtdq` and its conjugate) and two alike (`V_atatdq` and its
conjugate), each as its two chiralities with a coupling each.
"""

from object_library import all_vertices, Vertex
import particles as P
import couplings as C
import lorentz as L

V_atatvt = Vertex(name='V_atatvt',
                  particles=[P.at__tilde__, P.at, P.vt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_AV})

V_btbtvt = Vertex(name='V_btbtvt',
                  particles=[P.bt__tilde__, P.bt, P.vt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_BV})

V_atbtdq = Vertex(name='V_atbtdq',
                  particles=[P.at, P.bt, P.dq__tilde__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2],
                  couplings={(0, 0): C.GC_L, (0, 1): C.GC_R})

V_atbtdqc = Vertex(name='V_atbtdqc',
                   particles=[P.at__tilde__, P.bt__tilde__, P.dq],
                   color=['1'],
                   lorentz=[L.FFS1, L.FFS2],
                   couplings={(0, 0): C.GC_CR, (0, 1): C.GC_CL})

V_atatdq = Vertex(name='V_atatdq',
                  particles=[P.at, P.at, P.dq__tilde__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2],
                  couplings={(0, 0): C.GC_L, (0, 1): C.GC_R})

V_atatdqc = Vertex(name='V_atatdqc',
                   particles=[P.at__tilde__, P.at__tilde__, P.dq],
                   color=['1'],
                   lorentz=[L.FFS1, L.FFS2],
                   couplings={(0, 0): C.GC_CR, (0, 1): C.GC_CL})
