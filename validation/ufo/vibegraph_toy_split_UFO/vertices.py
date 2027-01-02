"""Charged interactions whose two charge states are written with different numbers of
terms, as FeynRules writes some of SMEFTsim's and of other models' contacts.

`V_utdtwp` carries its dipole as one commutator with one coupling, and `V_dtutwm` as the
commutator's two orders with a coupling each. `V_utdtspa` and `V_utdtspb` are two
vertices on the same particles, structure and coupling order, with a coupling each, and
`V_dtutsm` is the one vertex that is the Hermitian conjugate of both. `V_utdtspg` and
`V_dtutsmg` are a pair written alike, for the others to interfere with.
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
                  lorentz=[L.FFV2, L.FFV5],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_DR})

V_dtutwm = Vertex(name='V_dtutwm',
                  particles=[P.dt__tilde__, P.ut, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2, L.FFV6, L.FFV7],
                  couplings={(0, 0): C.GC_W, (0, 1): C.GC_DLM, (0, 2): C.GC_DL})

V_utdtspg = Vertex(name='V_utdtspg',
                   particles=[P.ut__tilde__, P.dt, P.st__plus__],
                   color=['1'],
                   lorentz=[L.FFS4],
                   couplings={(0, 0): C.GC_S})

V_dtutsmg = Vertex(name='V_dtutsmg',
                   particles=[P.dt__tilde__, P.ut, P.st__minus__],
                   color=['1'],
                   lorentz=[L.FFS3],
                   couplings={(0, 0): C.GC_S})

V_utdtspa = Vertex(name='V_utdtspa',
                   particles=[P.ut__tilde__, P.dt, P.st__plus__],
                   color=['1'],
                   lorentz=[L.FFS3],
                   couplings={(0, 0): C.GC_SA})

V_utdtspb = Vertex(name='V_utdtspb',
                   particles=[P.ut__tilde__, P.dt, P.st__plus__],
                   color=['1'],
                   lorentz=[L.FFS3],
                   couplings={(0, 0): C.GC_SB})

V_dtutsm = Vertex(name='V_dtutsm',
                  particles=[P.dt__tilde__, P.ut, P.st__minus__],
                  color=['1'],
                  lorentz=[L.FFS4],
                  couplings={(0, 0): C.GC_SC})
