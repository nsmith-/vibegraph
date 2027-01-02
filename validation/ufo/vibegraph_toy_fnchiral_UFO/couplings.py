"""The couplings of the charged scalar are four independent complex numbers, one per
chirality and charge state, so that none can stand in for another.
"""

from object_library import all_couplings, Coupling

GC_AV = Coupling(name='GC_AV',
                 value='complex(0,1)*ga',
                 order={'QED': 1})

GC_BV = Coupling(name='GC_BV',
                 value='complex(0,1)*gb',
                 order={'QED': 1})

GC_L = Coupling(name='GC_L',
                value='ylI + complex(0,1)*yl',
                order={'NPL': 1})

GC_R = Coupling(name='GC_R',
                value='yrI + complex(0,1)*yr',
                order={'NPR': 1})

GC_CL = Coupling(name='GC_CL',
                 value='ycI + complex(0,1)*yc',
                 order={'NPL': 1})

GC_CR = Coupling(name='GC_CR',
                 value='yxI + complex(0,1)*yx',
                 order={'NPR': 1})
