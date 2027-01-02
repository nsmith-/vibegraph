"""One coupling per structure: `GC_a` on the structure as written, which the neutral and
the `ut~ dt` vertices carry, and `GC_ac` on its Hermitian image in the `dt~ ut` one.

For a vertex `G L` of a Hermitian Lagrangian the partner's is `-G*` times the image of
`L`, the image taken with every momentum reversed; `GC_ac` holds that coefficient with
the sign of the image as `lorentz.py` writes it. The neutral vertices are not
Hermitian: each carries its structure alone, with the phase of its coefficient.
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

GC_XU = Coupling(name='GC_XU',
                value='complex(0,1)*gxu',
                order={'QED': 1})

GC_XD = Coupling(name='GC_XD',
                value='complex(0,1)*gxd',
                order={'QED': 1})

GC_HU = Coupling(name='GC_HU',
                value='complex(0,1)*ghu',
                order={'QED': 1})

GC_HD = Coupling(name='GC_HD',
                value='complex(0,1)*ghd',
                order={'QED': 1})

GC_HP = Coupling(name='GC_HP',
                value='complex(0,1)*ghp',
                order={'QED': 1})

GC_A = Coupling(name='GC_A',
               value='cAR + complex(0,1)*cAI',
               order={'NPA': 1})

GC_Ac = Coupling(name='GC_Ac',
                value='cAR - complex(0,1)*cAI',
                order={'NPA': 1})

GC_B = Coupling(name='GC_B',
               value='cBR + complex(0,1)*cBI',
               order={'NPB': 1})

GC_Bc = Coupling(name='GC_Bc',
                value='cBR - complex(0,1)*cBI',
                order={'NPB': 1})

GC_C = Coupling(name='GC_C',
               value='cCR + complex(0,1)*cCI',
               order={'NPC': 1})

GC_Cc = Coupling(name='GC_Cc',
                value='cCR - complex(0,1)*cCI',
                order={'NPC': 1})

GC_D = Coupling(name='GC_D',
               value='cDR + complex(0,1)*cDI',
               order={'NPD': 1})

GC_Dc = Coupling(name='GC_Dc',
                value='cDR - complex(0,1)*cDI',
                order={'NPD': 1})

GC_E = Coupling(name='GC_E',
               value='cER + complex(0,1)*cEI',
               order={'NPE': 1})

GC_Ec = Coupling(name='GC_Ec',
                value='-cER + complex(0,1)*cEI',
                order={'NPE': 1})

GC_F = Coupling(name='GC_F',
               value='cFR + complex(0,1)*cFI',
               order={'NPF': 1})

GC_Fc = Coupling(name='GC_Fc',
                value='-cFR + complex(0,1)*cFI',
                order={'NPF': 1})

GC_G = Coupling(name='GC_G',
               value='cGR + complex(0,1)*cGI',
               order={'NPG': 1})

GC_Gc = Coupling(name='GC_Gc',
                value='-cGR + complex(0,1)*cGI',
                order={'NPG': 1})

GC_M = Coupling(name='GC_M',
               value='cMR + complex(0,1)*cMI',
               order={'NPM': 1})

GC_Mc = Coupling(name='GC_Mc',
                value='cMR - complex(0,1)*cMI',
                order={'NPM': 1})

GC_N = Coupling(name='GC_N',
               value='cNR + complex(0,1)*cNI',
               order={'NPN': 1})

GC_Nc = Coupling(name='GC_Nc',
                value='-cNR + complex(0,1)*cNI',
                order={'NPN': 1})

GC_O = Coupling(name='GC_O',
               value='cOR + complex(0,1)*cOI',
               order={'NPO': 1})

GC_Oc = Coupling(name='GC_Oc',
                value='-cOR + complex(0,1)*cOI',
                order={'NPO': 1})

GC_Q = Coupling(name='GC_Q',
               value='cQR + complex(0,1)*cQI',
               order={'NPQ': 1})

GC_Qc = Coupling(name='GC_Qc',
                value='-cQR + complex(0,1)*cQI',
                order={'NPQ': 1})

GC_H = Coupling(name='GC_H',
               value='cHR + complex(0,1)*cHI',
               order={'NPH': 1})

GC_Hc = Coupling(name='GC_Hc',
                value='cHR - complex(0,1)*cHI',
                order={'NPH': 1})

GC_J = Coupling(name='GC_J',
               value='cJR + complex(0,1)*cJI',
               order={'NPJ': 1})

GC_Jc = Coupling(name='GC_Jc',
                value='cJR - complex(0,1)*cJI',
                order={'NPJ': 1})

GC_K = Coupling(name='GC_K',
               value='cKR + complex(0,1)*cKI',
               order={'NPK': 1})

GC_Kc = Coupling(name='GC_Kc',
                value='-cKR + complex(0,1)*cKI',
                order={'NPK': 1})

GC_L = Coupling(name='GC_L',
               value='cLR + complex(0,1)*cLI',
               order={'NPL': 1})

GC_Lc = Coupling(name='GC_Lc',
                value='-cLR + complex(0,1)*cLI',
                order={'NPL': 1})
