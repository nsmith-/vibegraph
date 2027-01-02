"""Masses and coupling strengths, every value distinct.

Every particle is stable, so the model has no widths. Each structure `a` has a complex
coefficient `caR + i caI`, sized so that its graphs are of the order of the plain ones
at sqrt(s) = 600 GeV.
"""

from object_library import all_parameters, Parameter

ZERO = Parameter(name='ZERO',
                 nature='internal',
                 type='real',
                 value='0.0',
                 texname='0')

MUT = Parameter(name='MUT',
                nature='external',
                type='real',
                value=170.0,
                texname='M_{u}',
                lhablock='MASS',
                lhacode=[9000002])

MDT = Parameter(name='MDT',
                nature='external',
                type='real',
                value=20.0,
                texname='M_{d}',
                lhablock='MASS',
                lhacode=[9000001])

MWT = Parameter(name='MWT',
                nature='external',
                type='real',
                value=80.0,
                texname='M_{W}',
                lhablock='MASS',
                lhacode=[9000024])

MZT = Parameter(name='MZT',
                nature='external',
                type='real',
                value=90.0,
                texname='M_{Z}',
                lhablock='MASS',
                lhacode=[9000023])

MXT = Parameter(name='MXT',
                nature='external',
                type='real',
                value=140.0,
                texname='M_{X}',
                lhablock='MASS',
                lhacode=[9000022])

MHT = Parameter(name='MHT',
                nature='external',
                type='real',
                value=125.0,
                texname='M_{H}',
                lhablock='MASS',
                lhacode=[9000025])

MHP = Parameter(name='MHP',
                nature='external',
                type='real',
                value=110.0,
                texname='M_{H^+}',
                lhablock='MASS',
                lhacode=[9000037])

gzu = Parameter(name='gzu',
                nature='external',
                type='real',
                value=0.31,
                texname='gzu',
                lhablock='TOYCOUP',
                lhacode=[1])

gzd = Parameter(name='gzd',
                nature='external',
                type='real',
                value=0.43,
                texname='gzd',
                lhablock='TOYCOUP',
                lhacode=[2])

gw = Parameter(name='gw',
               nature='external',
               type='real',
               value=0.57,
               texname='gw',
               lhablock='TOYCOUP',
               lhacode=[3])

gxu = Parameter(name='gxu',
                nature='external',
                type='real',
                value=0.37,
                texname='gxu',
                lhablock='TOYCOUP',
                lhacode=[4])

gxd = Parameter(name='gxd',
                nature='external',
                type='real',
                value=0.53,
                texname='gxd',
                lhablock='TOYCOUP',
                lhacode=[5])

ghu = Parameter(name='ghu',
                nature='external',
                type='real',
                value=0.41,
                texname='ghu',
                lhablock='TOYCOUP',
                lhacode=[6])

ghd = Parameter(name='ghd',
                nature='external',
                type='real',
                value=0.29,
                texname='ghd',
                lhablock='TOYCOUP',
                lhacode=[7])

ghp = Parameter(name='ghp',
                nature='external',
                type='real',
                value=0.47,
                texname='ghp',
                lhablock='TOYCOUP',
                lhacode=[8])

cAR = Parameter(name='cAR',
                nature='external',
                type='real',
                value=0.0023,
                texname='c_{A}',
                lhablock='TOYCOUP',
                lhacode=[9])

cAI = Parameter(name='cAI',
                nature='external',
                type='real',
                value=0.0031,
                texname='c_{A}^{I}',
                lhablock='TOYCOUP',
                lhacode=[10])

cBR = Parameter(name='cBR',
                nature='external',
                type='real',
                value=0.0011,
                texname='c_{B}',
                lhablock='TOYCOUP',
                lhacode=[11])

cBI = Parameter(name='cBI',
                nature='external',
                type='real',
                value=0.0017,
                texname='c_{B}^{I}',
                lhablock='TOYCOUP',
                lhacode=[12])

cCR = Parameter(name='cCR',
                nature='external',
                type='real',
                value=0.0019,
                texname='c_{C}',
                lhablock='TOYCOUP',
                lhacode=[13])

cCI = Parameter(name='cCI',
                nature='external',
                type='real',
                value=0.0013,
                texname='c_{C}^{I}',
                lhablock='TOYCOUP',
                lhacode=[14])

cDR = Parameter(name='cDR',
                nature='external',
                type='real',
                value=0.0007,
                texname='c_{D}',
                lhablock='TOYCOUP',
                lhacode=[15])

cDI = Parameter(name='cDI',
                nature='external',
                type='real',
                value=0.0012,
                texname='c_{D}^{I}',
                lhablock='TOYCOUP',
                lhacode=[16])

cER = Parameter(name='cER',
                nature='external',
                type='real',
                value=0.0008,
                texname='c_{E}',
                lhablock='TOYCOUP',
                lhacode=[17])

cEI = Parameter(name='cEI',
                nature='external',
                type='real',
                value=0.0005,
                texname='c_{E}^{I}',
                lhablock='TOYCOUP',
                lhacode=[18])

cFR = Parameter(name='cFR',
                nature='external',
                type='real',
                value=1.1e-05,
                texname='c_{F}',
                lhablock='TOYCOUP',
                lhacode=[19])

cFI = Parameter(name='cFI',
                nature='external',
                type='real',
                value=1.7e-05,
                texname='c_{F}^{I}',
                lhablock='TOYCOUP',
                lhacode=[20])

cGR = Parameter(name='cGR',
                nature='external',
                type='real',
                value=9e-06,
                texname='c_{G}',
                lhablock='TOYCOUP',
                lhacode=[21])

cGI = Parameter(name='cGI',
                nature='external',
                type='real',
                value=1.4e-05,
                texname='c_{G}^{I}',
                lhablock='TOYCOUP',
                lhacode=[22])

cMR = Parameter(name='cMR',
                nature='external',
                type='real',
                value=0.0006,
                texname='c_{M}',
                lhablock='TOYCOUP',
                lhacode=[23])

cMI = Parameter(name='cMI',
                nature='external',
                type='real',
                value=0.0009,
                texname='c_{M}^{I}',
                lhablock='TOYCOUP',
                lhacode=[24])

cNR = Parameter(name='cNR',
                nature='external',
                type='real',
                value=0.0015,
                texname='c_{N}',
                lhablock='TOYCOUP',
                lhacode=[25])

cNI = Parameter(name='cNI',
                nature='external',
                type='real',
                value=0.001,
                texname='c_{N}^{I}',
                lhablock='TOYCOUP',
                lhacode=[26])

cOR = Parameter(name='cOR',
                nature='external',
                type='real',
                value=0.21,
                texname='c_{O}',
                lhablock='TOYCOUP',
                lhacode=[27])

cOI = Parameter(name='cOI',
                nature='external',
                type='real',
                value=0.34,
                texname='c_{O}^{I}',
                lhablock='TOYCOUP',
                lhacode=[28])

cQR = Parameter(name='cQR',
                nature='external',
                type='real',
                value=1.2e-05,
                texname='c_{Q}',
                lhablock='TOYCOUP',
                lhacode=[29])

cQI = Parameter(name='cQI',
                nature='external',
                type='real',
                value=6e-06,
                texname='c_{Q}^{I}',
                lhablock='TOYCOUP',
                lhacode=[30])

cHR = Parameter(name='cHR',
                nature='external',
                type='real',
                value=0.0021,
                texname='c_{H}',
                lhablock='TOYCOUP',
                lhacode=[31])

cHI = Parameter(name='cHI',
                nature='external',
                type='real',
                value=0.0014,
                texname='c_{H}^{I}',
                lhablock='TOYCOUP',
                lhacode=[32])

cJR = Parameter(name='cJR',
                nature='external',
                type='real',
                value=0.0016,
                texname='c_{J}',
                lhablock='TOYCOUP',
                lhacode=[33])

cJI = Parameter(name='cJI',
                nature='external',
                type='real',
                value=0.0027,
                texname='c_{J}^{I}',
                lhablock='TOYCOUP',
                lhacode=[34])

cKR = Parameter(name='cKR',
                nature='external',
                type='real',
                value=1.3e-05,
                texname='c_{K}',
                lhablock='TOYCOUP',
                lhacode=[35])

cKI = Parameter(name='cKI',
                nature='external',
                type='real',
                value=8e-06,
                texname='c_{K}^{I}',
                lhablock='TOYCOUP',
                lhacode=[36])

cLR = Parameter(name='cLR',
                nature='external',
                type='real',
                value=1.9e-05,
                texname='c_{L}',
                lhablock='TOYCOUP',
                lhacode=[37])

cLI = Parameter(name='cLI',
                nature='external',
                type='real',
                value=1.2e-05,
                texname='c_{L}^{I}',
                lhablock='TOYCOUP',
                lhacode=[38])
