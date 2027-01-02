"""Masses and coupling strengths, every value distinct.

Every particle is stable, so the model has no widths. Each structure `a` has a complex
coefficient `caR + i caI` on the `ut~ dt et~ nt` vertex and another, `cacR + i cacI`, on its
conjugate, sized so that its graphs are of the order of the plain ones at sqrt(s) = 600 GeV.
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
                texname='MUT',
                lhablock='MASS',
                lhacode=[9000002])

MDT = Parameter(name='MDT',
                nature='external',
                type='real',
                value=20.0,
                texname='MDT',
                lhablock='MASS',
                lhacode=[9000001])

MNT = Parameter(name='MNT',
                nature='external',
                type='real',
                value=60.0,
                texname='MNT',
                lhablock='MASS',
                lhacode=[9000012])

MET = Parameter(name='MET',
                nature='external',
                type='real',
                value=35.0,
                texname='MET',
                lhablock='MASS',
                lhacode=[9000011])

MWT = Parameter(name='MWT',
                nature='external',
                type='real',
                value=80.0,
                texname='MWT',
                lhablock='MASS',
                lhacode=[9000024])

MZT = Parameter(name='MZT',
                nature='external',
                type='real',
                value=90.0,
                texname='MZT',
                lhablock='MASS',
                lhacode=[9000023])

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
                value=0.17,
                texname='gzd',
                lhablock='TOYCOUP',
                lhacode=[2])

gzn = Parameter(name='gzn',
                nature='external',
                type='real',
                value=0.23,
                texname='gzn',
                lhablock='TOYCOUP',
                lhacode=[3])

gze = Parameter(name='gze',
                nature='external',
                type='real',
                value=0.37,
                texname='gze',
                lhablock='TOYCOUP',
                lhacode=[4])

gwq = Parameter(name='gwq',
                nature='external',
                type='real',
                value=0.43,
                texname='gwq',
                lhablock='TOYCOUP',
                lhacode=[5])

gwl = Parameter(name='gwl',
                nature='external',
                type='real',
                value=0.29,
                texname='gwl',
                lhablock='TOYCOUP',
                lhacode=[6])

cAR = Parameter(name='cAR',
                nature='external',
                type='real',
                value=3.1e-06,
                texname='cAR',
                lhablock='TOYCOUP',
                lhacode=[7])

cAI = Parameter(name='cAI',
                nature='external',
                type='real',
                value=4.3e-06,
                texname='cAI',
                lhablock='TOYCOUP',
                lhacode=[8])

cAcR = Parameter(name='cAcR',
                nature='external',
                type='real',
                value=3.7e-06,
                texname='cAcR',
                lhablock='TOYCOUP',
                lhacode=[9])

cAcI = Parameter(name='cAcI',
                nature='external',
                type='real',
                value=2.9e-06,
                texname='cAcI',
                lhablock='TOYCOUP',
                lhacode=[10])

cBR = Parameter(name='cBR',
                nature='external',
                type='real',
                value=4.7e-06,
                texname='cBR',
                lhablock='TOYCOUP',
                lhacode=[11])

cBI = Parameter(name='cBI',
                nature='external',
                type='real',
                value=2.3e-06,
                texname='cBI',
                lhablock='TOYCOUP',
                lhacode=[12])

cBcR = Parameter(name='cBcR',
                nature='external',
                type='real',
                value=3.3e-06,
                texname='cBcR',
                lhablock='TOYCOUP',
                lhacode=[13])

cBcI = Parameter(name='cBcI',
                nature='external',
                type='real',
                value=4.1e-06,
                texname='cBcI',
                lhablock='TOYCOUP',
                lhacode=[14])

cCR = Parameter(name='cCR',
                nature='external',
                type='real',
                value=5.4e-06,
                texname='cCR',
                lhablock='TOYCOUP',
                lhacode=[15])

cCI = Parameter(name='cCI',
                nature='external',
                type='real',
                value=7.8e-06,
                texname='cCI',
                lhablock='TOYCOUP',
                lhacode=[16])

cCcR = Parameter(name='cCcR',
                nature='external',
                type='real',
                value=9.8e-06,
                texname='cCcR',
                lhablock='TOYCOUP',
                lhacode=[17])

cCcI = Parameter(name='cCcI',
                nature='external',
                type='real',
                value=4.2e-06,
                texname='cCcI',
                lhablock='TOYCOUP',
                lhacode=[18])

cDR = Parameter(name='cDR',
                nature='external',
                type='real',
                value=9e-06,
                texname='cDR',
                lhablock='TOYCOUP',
                lhacode=[19])

cDI = Parameter(name='cDI',
                nature='external',
                type='real',
                value=7e-06,
                texname='cDI',
                lhablock='TOYCOUP',
                lhacode=[20])

cDcR = Parameter(name='cDcR',
                nature='external',
                type='real',
                value=5e-06,
                texname='cDcR',
                lhablock='TOYCOUP',
                lhacode=[21])

cDcI = Parameter(name='cDcI',
                nature='external',
                type='real',
                value=3.8e-06,
                texname='cDcI',
                lhablock='TOYCOUP',
                lhacode=[22])

cER = Parameter(name='cER',
                nature='external',
                type='real',
                value=2.55e-06,
                texname='cER',
                lhablock='TOYCOUP',
                lhacode=[23])

cEI = Parameter(name='cEI',
                nature='external',
                type='real',
                value=8.5e-07,
                texname='cEI',
                lhablock='TOYCOUP',
                lhacode=[24])

cEcR = Parameter(name='cEcR',
                nature='external',
                type='real',
                value=2.65e-06,
                texname='cEcR',
                lhablock='TOYCOUP',
                lhacode=[25])

cEcI = Parameter(name='cEcI',
                nature='external',
                type='real',
                value=1.1e-06,
                texname='cEcI',
                lhablock='TOYCOUP',
                lhacode=[26])

cFR = Parameter(name='cFR',
                nature='external',
                type='real',
                value=2.2e-06,
                texname='cFR',
                lhablock='TOYCOUP',
                lhacode=[27])

cFI = Parameter(name='cFI',
                nature='external',
                type='real',
                value=1.6e-06,
                texname='cFI',
                lhablock='TOYCOUP',
                lhacode=[28])

cFcR = Parameter(name='cFcR',
                nature='external',
                type='real',
                value=9e-07,
                texname='cFcR',
                lhablock='TOYCOUP',
                lhacode=[29])

cFcI = Parameter(name='cFcI',
                nature='external',
                type='real',
                value=2.6e-06,
                texname='cFcI',
                lhablock='TOYCOUP',
                lhacode=[30])

cGR = Parameter(name='cGR',
                nature='external',
                type='real',
                value=5.2e-06,
                texname='cGR',
                lhablock='TOYCOUP',
                lhacode=[31])

cGI = Parameter(name='cGI',
                nature='external',
                type='real',
                value=7.2e-06,
                texname='cGI',
                lhablock='TOYCOUP',
                lhacode=[32])

cGcR = Parameter(name='cGcR',
                nature='external',
                type='real',
                value=8.4e-06,
                texname='cGcR',
                lhablock='TOYCOUP',
                lhacode=[33])

cGcI = Parameter(name='cGcI',
                nature='external',
                type='real',
                value=3.2e-06,
                texname='cGcI',
                lhablock='TOYCOUP',
                lhacode=[34])

cHR = Parameter(name='cHR',
                nature='external',
                type='real',
                value=8.1e-06,
                texname='cHR',
                lhablock='TOYCOUP',
                lhacode=[35])

cHI = Parameter(name='cHI',
                nature='external',
                type='real',
                value=3.6e-06,
                texname='cHI',
                lhablock='TOYCOUP',
                lhacode=[36])

cHcR = Parameter(name='cHcR',
                nature='external',
                type='real',
                value=5.1e-06,
                texname='cHcR',
                lhablock='TOYCOUP',
                lhacode=[37])

cHcI = Parameter(name='cHcI',
                nature='external',
                type='real',
                value=6.9e-06,
                texname='cHcI',
                lhablock='TOYCOUP',
                lhacode=[38])

cJR = Parameter(name='cJR',
                nature='external',
                type='real',
                value=3e-06,
                texname='cJR',
                lhablock='TOYCOUP',
                lhacode=[39])

cJI = Parameter(name='cJI',
                nature='external',
                type='real',
                value=1.1e-05,
                texname='cJI',
                lhablock='TOYCOUP',
                lhacode=[40])

cJcR = Parameter(name='cJcR',
                nature='external',
                type='real',
                value=5.6e-06,
                texname='cJcR',
                lhablock='TOYCOUP',
                lhacode=[41])

cJcI = Parameter(name='cJcI',
                nature='external',
                type='real',
                value=7.6e-06,
                texname='cJcI',
                lhablock='TOYCOUP',
                lhacode=[42])

cKR = Parameter(name='cKR',
                nature='external',
                type='real',
                value=4.8e-06,
                texname='cKR',
                lhablock='TOYCOUP',
                lhacode=[43])

cKI = Parameter(name='cKI',
                nature='external',
                type='real',
                value=2e-06,
                texname='cKI',
                lhablock='TOYCOUP',
                lhacode=[44])

cKcR = Parameter(name='cKcR',
                nature='external',
                type='real',
                value=5e-06,
                texname='cKcR',
                lhablock='TOYCOUP',
                lhacode=[45])

cKcI = Parameter(name='cKcI',
                nature='external',
                type='real',
                value=3e-06,
                texname='cKcI',
                lhablock='TOYCOUP',
                lhacode=[46])
