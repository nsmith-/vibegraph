"""Twenty-four vertices, all-incoming, the barred spinor first, each beside its Hermitian
conjugate where it is not its own.

The sixteen scalar vertices pair two particles, or two antiparticles, on one fermion
line. Those of `d3` contract three triplets with an epsilon tensor, those of `d6` and
`s6` two triplets with a sextet, the sextet index first. Those of `q4` pair a lepton with a
quark, their colour a delta. The colour deltas are written
`T(2,1)` for the reason `vibegraph_toy_color_UFO/vertices.py` gives.
"""

from object_library import all_vertices, Vertex
import particles as P
import couplings as C
import lorentz as L

V_ututzt = Vertex(name='V_ututzt',
                  particles=[P.ut__tilde__, P.ut, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZU})

V_dtdtzt = Vertex(name='V_dtdtzt',
                  particles=[P.dt__tilde__, P.dt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZD})

V_xtxtzt = Vertex(name='V_xtxtzt',
                  particles=[P.xt__tilde__, P.xt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZX})

V_btbtzt = Vertex(name='V_btbtzt',
                  particles=[P.bt__tilde__, P.bt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZB})

V_xtutzt = Vertex(name='V_xtutzt',
                  particles=[P.xt__tilde__, P.ut, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GZXU})

V_utxtzt = Vertex(name='V_utxtzt',
                  particles=[P.ut__tilde__, P.xt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GZXU})

V_btdtzt = Vertex(name='V_btdtzt',
                  particles=[P.bt__tilde__, P.dt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GZBD})

V_dtbtzt = Vertex(name='V_dtbtzt',
                  particles=[P.dt__tilde__, P.bt, P.zt],
                  color=['T(2,1)'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GZBD})

V_utdtd3 = Vertex(name='V_utdtd3',
                  particles=[P.ut, P.dt, P.d3],
                  color=['Epsilon(1,2,3)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_Y3D})

V_utdtd3c = Vertex(name='V_utdtd3c',
                   particles=[P.ut__tilde__, P.dt__tilde__, P.d3__tilde__],
                   color=['EpsilonBar(1,2,3)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_Y3D})

V_utbtd3 = Vertex(name='V_utbtd3',
                  particles=[P.ut, P.bt, P.d3],
                  color=['Epsilon(1,2,3)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_Y3B})

V_utbtd3c = Vertex(name='V_utbtd3c',
                   particles=[P.ut__tilde__, P.bt__tilde__, P.d3__tilde__],
                   color=['EpsilonBar(1,2,3)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_Y3B})

V_utdtd6 = Vertex(name='V_utdtd6',
                  particles=[P.ut, P.dt, P.d6__tilde__],
                  color=['K6Bar(3,1,2)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_Y6D})

V_utdtd6c = Vertex(name='V_utdtd6c',
                   particles=[P.ut__tilde__, P.dt__tilde__, P.d6],
                   color=['K6(3,1,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_Y6D})

V_utbtd6 = Vertex(name='V_utbtd6',
                  particles=[P.ut, P.bt, P.d6__tilde__],
                  color=['K6Bar(3,1,2)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_Y6B})

V_utbtd6c = Vertex(name='V_utbtd6c',
                   particles=[P.ut__tilde__, P.bt__tilde__, P.d6],
                   color=['K6(3,1,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_Y6B})

V_ututs6 = Vertex(name='V_ututs6',
                  particles=[P.ut, P.ut, P.s6__tilde__],
                  color=['K6Bar(3,1,2)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YSU})

V_ututs6c = Vertex(name='V_ututs6c',
                   particles=[P.ut__tilde__, P.ut__tilde__, P.s6],
                   color=['K6(3,1,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YSU})

V_xtxts6 = Vertex(name='V_xtxts6',
                  particles=[P.xt, P.xt, P.s6__tilde__],
                  color=['K6Bar(3,1,2)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YSX})

V_xtxts6c = Vertex(name='V_xtxts6c',
                   particles=[P.xt__tilde__, P.xt__tilde__, P.s6],
                   color=['K6(3,1,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YSX})

V_ltdtq4 = Vertex(name='V_ltdtq4',
                  particles=[P.lt__minus__, P.dt, P.q4__tilde__],
                  color=['T(2,3)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YQD})

V_ltdtq4c = Vertex(name='V_ltdtq4c',
                   particles=[P.lt__plus__, P.dt__tilde__, P.q4],
                   color=['T(3,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YQD})

V_ltbtq4 = Vertex(name='V_ltbtq4',
                  particles=[P.lt__minus__, P.bt, P.q4__tilde__],
                  color=['T(2,3)'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YQB})

V_ltbtq4c = Vertex(name='V_ltbtq4c',
                   particles=[P.lt__plus__, P.bt__tilde__, P.q4],
                   color=['T(3,2)'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YQB})
