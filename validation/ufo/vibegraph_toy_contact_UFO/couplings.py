"""One complex coupling per structure and charge state, every one independent, so that the
two charge states' values cannot stand in for one another.
"""

from object_library import all_couplings, Coupling

GC_ZU = Coupling(name='GC_ZU',
                value='complex(0,1)*gzu',
                order={'QED': 1})

GC_ZD = Coupling(name='GC_ZD',
                value='complex(0,1)*gzd',
                order={'QED': 1})

GC_ZN = Coupling(name='GC_ZN',
                value='complex(0,1)*gzn',
                order={'QED': 1})

GC_ZE = Coupling(name='GC_ZE',
                value='complex(0,1)*gze',
                order={'QED': 1})

GC_W = Coupling(name='GC_W',
                value='complex(0,1)*gwq',
                order={'QED': 1})

GC_V = Coupling(name='GC_V',
                value='complex(0,1)*gwl',
                order={'QED': 1})

GC_A = Coupling(name='GC_A',
                value='cAR + complex(0,1)*cAI',
                order={'NPA': 1})

GC_Ac = Coupling(name='GC_Ac',
                value='cAcR + complex(0,1)*cAcI',
                order={'NPA': 1})

GC_B = Coupling(name='GC_B',
                value='cBR + complex(0,1)*cBI',
                order={'NPB': 1})

GC_Bc = Coupling(name='GC_Bc',
                value='cBcR + complex(0,1)*cBcI',
                order={'NPB': 1})

GC_C = Coupling(name='GC_C',
                value='cCR + complex(0,1)*cCI',
                order={'NPC': 1})

GC_Cc = Coupling(name='GC_Cc',
                value='cCcR + complex(0,1)*cCcI',
                order={'NPC': 1})

GC_D = Coupling(name='GC_D',
                value='cDR + complex(0,1)*cDI',
                order={'NPD': 1})

GC_Dc = Coupling(name='GC_Dc',
                value='cDcR + complex(0,1)*cDcI',
                order={'NPD': 1})

GC_E = Coupling(name='GC_E',
                value='cER + complex(0,1)*cEI',
                order={'NPE': 1})

GC_Ec = Coupling(name='GC_Ec',
                value='cEcR + complex(0,1)*cEcI',
                order={'NPE': 1})

GC_F = Coupling(name='GC_F',
                value='cFR + complex(0,1)*cFI',
                order={'NPF': 1})

GC_Fc = Coupling(name='GC_Fc',
                value='cFcR + complex(0,1)*cFcI',
                order={'NPF': 1})

GC_G = Coupling(name='GC_G',
                value='cGR + complex(0,1)*cGI',
                order={'NPG': 1})

GC_Gc = Coupling(name='GC_Gc',
                value='cGcR + complex(0,1)*cGcI',
                order={'NPG': 1})

GC_H = Coupling(name='GC_H',
                value='cHR + complex(0,1)*cHI',
                order={'NPH': 1})

GC_Hc = Coupling(name='GC_Hc',
                value='cHcR + complex(0,1)*cHcI',
                order={'NPH': 1})

GC_J = Coupling(name='GC_J',
                value='cJR + complex(0,1)*cJI',
                order={'NPJ': 1})

GC_Jc = Coupling(name='GC_Jc',
                value='cJcR + complex(0,1)*cJcI',
                order={'NPJ': 1})

GC_K = Coupling(name='GC_K',
                value='cKR + complex(0,1)*cKI',
                order={'NPK': 1})

GC_Kc = Coupling(name='GC_Kc',
                value='cKcR + complex(0,1)*cKcI',
                order={'NPK': 1})
