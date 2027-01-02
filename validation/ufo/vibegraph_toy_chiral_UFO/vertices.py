"""Five vertices, particles listed all-incoming with the barred spinor first.

`V_ftbthc` and `V_btfthc` are a Hermitian pair of chiral scalar vertices, each with
`P_L` and `P_R` at different couplings. Neither vertex is its own conjugate as a set
of particles, and the conjugate exchanges the two couplings:

    hc+ ft~ (yl P_L + yr P_R) bt  +  hc- bt~ (yl P_R + yr P_L) ft
"""

from object_library import all_vertices, Vertex
import particles as P
import couplings as C
import lorentz as L

V_ftftvt = Vertex(name='V_ftftvt',
                  particles=[P.ft__tilde__, P.ft, P.vt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_FV})

V_btbtvt = Vertex(name='V_btbtvt',
                  particles=[P.bt__tilde__, P.bt, P.vt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_BV})

V_hchcvt = Vertex(name='V_hchcvt',
                  particles=[P.vt, P.hc__tilde__, P.hc],
                  color=['1'],
                  lorentz=[L.VSS1],
                  couplings={(0, 0): C.GC_HV})

V_ftbthc = Vertex(name='V_ftbthc',
                  particles=[P.ft__tilde__, P.bt, P.hc],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2],
                  couplings={(0, 0): C.GC_YL, (0, 1): C.GC_YR})

V_btfthc = Vertex(name='V_btfthc',
                  particles=[P.bt__tilde__, P.ft, P.hc__tilde__],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2],
                  couplings={(0, 0): C.GC_YR, (0, 1): C.GC_YL})
