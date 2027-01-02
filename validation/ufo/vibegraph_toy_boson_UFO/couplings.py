"""The couplings of the charged boson vertices are independent complex numbers in the two
charge states (`GC_A` and `GC_AC`), so that none can stand in for another: the model is not
Hermitian.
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

GC_H = Coupling(name='GC_H',
                value='complex(0,1)*yh',
                order={'QED': 1})

GC_SU = Coupling(name='GC_SU',
                 value='complex(0,1)*ysu',
                 order={'QED': 1})

GC_SD = Coupling(name='GC_SD',
                 value='complex(0,1)*ysd',
                 order={'QED': 1})

GC_A = Coupling(name='GC_A',
                value='gaR + complex(0,1)*gaI',
                order={'NPA': 1})

GC_B = Coupling(name='GC_B',
                value='gbR + complex(0,1)*gbI',
                order={'NPB': 1})

GC_C = Coupling(name='GC_C',
                value='gcR + complex(0,1)*gcI',
                order={'NPC': 1})

GC_D = Coupling(name='GC_D',
                value='gdR + complex(0,1)*gdI',
                order={'NPD': 1})

GC_E = Coupling(name='GC_E',
                value='geR + complex(0,1)*geI',
                order={'NPE': 1})

GC_F = Coupling(name='GC_F',
                value='gfR + complex(0,1)*gfI',
                order={'NPF': 1})

GC_AC = Coupling(name='GC_AC',
                 value='gacR + complex(0,1)*gacI',
                 order={'NPA': 1})

GC_BC = Coupling(name='GC_BC',
                 value='gbcR + complex(0,1)*gbcI',
                 order={'NPB': 1})

GC_CC = Coupling(name='GC_CC',
                 value='gccR + complex(0,1)*gccI',
                 order={'NPC': 1})

GC_DC = Coupling(name='GC_DC',
                 value='gdcR + complex(0,1)*gdcI',
                 order={'NPD': 1})

GC_EC = Coupling(name='GC_EC',
                 value='gecR + complex(0,1)*gecI',
                 order={'NPE': 1})

GC_FC = Coupling(name='GC_FC',
                 value='gfcR + complex(0,1)*gfcI',
                 order={'NPF': 1})
