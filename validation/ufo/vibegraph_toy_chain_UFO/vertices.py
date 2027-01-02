"""Twenty-three vertices, the barred spinor first, each beside its Hermitian conjugate
where it is not its own.

`V_ltntwm`, `V_ktntwm` and `V_ltmtwm` are the shape of a heavy neutral lepton's
charged current: one Dirac end, one Majorana end, one chirality. `V_ntntzt` is the
axial current of two Majorana ends. `V_utntsq` joins a Dirac to a Majorana end
through both chiral projectors with different strengths. `V_utdtdq` and `V_utbtdq`
pair two particles on one fermion line and their conjugates two antiparticles,
each changing fermion number by two, and neither writes the charge-conjugation
operator.
"""

from object_library import all_vertices, Vertex
import particles as P
import couplings as C
import lorentz as L

V_ututzt = Vertex(name='V_ututzt',
                  particles=[P.ut__tilde__, P.ut, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZU})

V_dtdtzt = Vertex(name='V_dtdtzt',
                  particles=[P.dt__tilde__, P.dt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1],
                  couplings={(0, 0): C.GC_GZD})

V_ltltzt = Vertex(name='V_ltltzt',
                  particles=[P.lt__plus__, P.lt__minus__, P.zt],
                  color=['1'],
                  lorentz=[L.FFV1, L.FFV2],
                  couplings={(0, 0): C.GC_GZL, (0, 1): C.GC_GZV})

V_ntntzt = Vertex(name='V_ntntzt',
                  particles=[P.nt, P.nt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV4],
                  couplings={(0, 0): C.GC_GZN})

V_ktltzt = Vertex(name='V_ktltzt',
                  particles=[P.kt__plus__, P.lt__minus__, P.zt],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GZKL})

V_ltktzt = Vertex(name='V_ltktzt',
                  particles=[P.lt__plus__, P.kt__minus__, P.zt],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GZKL})

V_btdtzt = Vertex(name='V_btdtzt',
                  particles=[P.bt__tilde__, P.dt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GZBD})

V_dtbtzt = Vertex(name='V_dtbtzt',
                  particles=[P.dt__tilde__, P.bt, P.zt],
                  color=['1'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GZBD})

V_wtwtzt = Vertex(name='V_wtwtzt',
                  particles=[P.wt__minus__, P.wt__plus__, P.zt],
                  color=['1'],
                  lorentz=[L.VVV1],
                  couplings={(0, 0): C.GC_GZW})

V_dtutwm = Vertex(name='V_dtutwm',
                  particles=[P.dt__tilde__, P.ut, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWQ})

V_utdtwp = Vertex(name='V_utdtwp',
                  particles=[P.ut__tilde__, P.dt, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWQ})

V_ltntwm = Vertex(name='V_ltntwm',
                  particles=[P.lt__plus__, P.nt, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWN})

V_ntltwp = Vertex(name='V_ntltwp',
                  particles=[P.nt, P.lt__minus__, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWN})

V_ktntwm = Vertex(name='V_ktntwm',
                  particles=[P.kt__plus__, P.nt, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GWK})

V_ntktwp = Vertex(name='V_ntktwp',
                  particles=[P.nt, P.kt__minus__, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV3],
                  couplings={(0, 0): C.GC_GWK})

V_ltmtwm = Vertex(name='V_ltmtwm',
                  particles=[P.lt__plus__, P.mt, P.wt__minus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWM})

V_mtltwp = Vertex(name='V_mtltwp',
                  particles=[P.mt, P.lt__minus__, P.wt__plus__],
                  color=['1'],
                  lorentz=[L.FFV2],
                  couplings={(0, 0): C.GC_GWM})

V_utntsq = Vertex(name='V_utntsq',
                  particles=[P.ut__tilde__, P.nt, P.sq],
                  color=['1'],
                  lorentz=[L.FFS1, L.FFS2],
                  couplings={(0, 0): C.GC_YSL, (0, 1): C.GC_YSR})

V_ntutsq = Vertex(name='V_ntutsq',
                  particles=[P.nt, P.ut, P.sq__tilde__],
                  color=['1'],
                  lorentz=[L.FFS2, L.FFS1],
                  couplings={(0, 0): C.GC_YSL, (0, 1): C.GC_YSR})

V_utdtdq = Vertex(name='V_utdtdq',
                  particles=[P.ut, P.dt, P.dq__tilde__],
                  color=['1'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YDQ})

V_utdtdqc = Vertex(name='V_utdtdqc',
                   particles=[P.ut__tilde__, P.dt__tilde__, P.dq],
                   color=['1'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YDQ})

V_utbtdq = Vertex(name='V_utbtdq',
                  particles=[P.ut, P.bt, P.dq__tilde__],
                  color=['1'],
                  lorentz=[L.FFS1],
                  couplings={(0, 0): C.GC_YDB})

V_utbtdqc = Vertex(name='V_utbtdqc',
                   particles=[P.ut__tilde__, P.bt__tilde__, P.dq],
                   color=['1'],
                   lorentz=[L.FFS2],
                   couplings={(0, 0): C.GC_YDB})
