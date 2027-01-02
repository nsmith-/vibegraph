"""Couplings tied by the Lagrangian's hermiticity: what one charge state carries on a
structure, the other carries as minus the conjugate on that structure's image. The
dipole's `GC_DR` on the commutator answers `GC_DL` on one of its orders and `GC_DLM`,
the opposite, on the other; the Yukawas `GC_SA` and `GC_SB` of two vertices answer the
one `GC_SC` of the conjugate vertex, which carries the sum.
"""

from object_library import all_couplings, Coupling

GC_ZU = Coupling(name='GC_ZU',
                 value='complex(0,1)*gzu',
                 order={'QED': 1})

GC_ZD = Coupling(name='GC_ZD',
                 value='complex(0,1)*gzd',
                 order={'QED': 1})

GC_W = Coupling(name='GC_W',
                value='complex(0,1)*gw',
                order={'QED': 1})

GC_S = Coupling(name='GC_S',
                value='complex(0,1)*gs',
                order={'QED': 1})

GC_DR = Coupling(name='GC_DR',
                 value='-cdI + complex(0,1)*cd',
                 order={'NPD': 1})

GC_DL = Coupling(name='GC_DL',
                 value='cdI + complex(0,1)*cd',
                 order={'NPD': 1})

GC_DLM = Coupling(name='GC_DLM',
                  value='-cdI - complex(0,1)*cd',
                  order={'NPD': 1})

GC_SA = Coupling(name='GC_SA',
                 value='yaI + complex(0,1)*ya',
                 order={'NPS': 1})

GC_SB = Coupling(name='GC_SB',
                 value='ybI + complex(0,1)*yb',
                 order={'NPS': 1})

GC_SC = Coupling(name='GC_SC',
                 value='-yaI - ybI + complex(0,1)*ya + complex(0,1)*yb',
                 order={'NPS': 1})
