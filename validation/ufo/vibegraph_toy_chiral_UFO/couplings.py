from object_library import all_couplings, Coupling

GC_FV = Coupling(name='GC_FV',
                 value='complex(0,1)*gf',
                 order={'QED': 1})

GC_BV = Coupling(name='GC_BV',
                 value='complex(0,1)*gb',
                 order={'QED': 1})

GC_HV = Coupling(name='GC_HV',
                 value='complex(0,1)*gh',
                 order={'QED': 1})

GC_YL = Coupling(name='GC_YL',
                 value='complex(0,1)*yl',
                 order={'QED': 1})

GC_YR = Coupling(name='GC_YR',
                 value='complex(0,1)*yr',
                 order={'QED': 1})
