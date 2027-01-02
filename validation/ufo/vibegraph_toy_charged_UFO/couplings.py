"""One coupling per term, each charged vertex's tied to its Hermitian partner's by the
Lagrangian. With `psi -> psi` and every momentum `p` incoming (`d_mu -> -i p_mu`), a
term `c O + h.c.` gives

* `c ubar P d H+`: `i c` on one chirality, `i c*` on the other;
* `c ubar gamma^mu P_L d d_mu H+`: `c` and `c*` on `pslash P_L`;
* `c ubar sigma^{mu nu} P_R d d_mu W+_nu`: `c` on `sigma P_R`, `c*` on `sigma P_L`;
* `c W+^mu (ubar P_R d_mu d - d_mu ubar P_R d)`: `-c` on `(p1 - p2)^mu P_R` and `+c*`
  on `(p1 - p2)^mu P_L`, spinor 1 being the barred one in both vertices.

The couplings under `QED` are real coefficients, the reference the complex ones'
phases are seen against.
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

GC_HWZ = Coupling(name='GC_HWZ',
                  value='complex(0,1)*ghz',
                  order={'QED': 1})

GC_YL = Coupling(name='GC_YL',
                 value='complex(0,1)*ylR - ylI',
                 order={'NPL': 1})

GC_YLC = Coupling(name='GC_YLC',
                  value='complex(0,1)*ylR + ylI',
                  order={'NPL': 1})

GC_YR = Coupling(name='GC_YR',
                 value='complex(0,1)*yrR - yrI',
                 order={'NPR': 1})

GC_YRC = Coupling(name='GC_YRC',
                  value='complex(0,1)*yrR + yrI',
                  order={'NPR': 1})

GC_YD = Coupling(name='GC_YD',
                 value='ydR + complex(0,1)*ydI',
                 order={'NPD': 1})

GC_YDC = Coupling(name='GC_YDC',
                  value='ydR - complex(0,1)*ydI',
                  order={'NPD': 1})

GC_T = Coupling(name='GC_T',
                value='ctR + complex(0,1)*ctI',
                order={'NPT': 1})

GC_TC = Coupling(name='GC_TC',
                 value='ctR - complex(0,1)*ctI',
                 order={'NPT': 1})

GC_V = Coupling(name='GC_V',
                value='-cvR - complex(0,1)*cvI',
                order={'NPV': 1})

GC_VC = Coupling(name='GC_VC',
                 value='cvR - complex(0,1)*cvI',
                 order={'NPV': 1})
