"""Masses and coupling strengths, every value distinct.

Every particle is stable, so the model has no widths. The masses keep every banked
2 -> 2 process at sqrt(s) = 600 GeV above threshold, and every s-channel line off its
pole.

Each complex coefficient `c = cR + i cI` of a charged operator is two parameters, the
imaginary one the CP-odd part: `yl` and `yr` the two chiralities of the charged
scalar's Yukawa, `yd` its derivative current, `ct` the tensor dipole and `cv` the
derivative coupling of the charged vector. Setting every imaginary part to zero
leaves the same diagrams with no CP violation.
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

MHP = Parameter(name='MHP',
                nature='external',
                type='real',
                value=140.0,
                texname='M_{H}',
                lhablock='MASS',
                lhacode=[9000037])

gzu = Parameter(name='gzu',
                nature='external',
                type='real',
                value=0.31,
                texname='g_{u}',
                lhablock='TOYCOUP',
                lhacode=[1])

gzd = Parameter(name='gzd',
                nature='external',
                type='real',
                value=0.17,
                texname='g_{d}',
                lhablock='TOYCOUP',
                lhacode=[2])

gw = Parameter(name='gw',
               nature='external',
               type='real',
               value=0.43,
               texname='g_{W}',
               lhablock='TOYCOUP',
               lhacode=[3])

ghz = Parameter(name='ghz',
                nature='external',
                type='real',
                value=61.0,
                texname='g_{HZ}',
                lhablock='TOYCOUP',
                lhacode=[4])

ylR = Parameter(name='ylR',
                nature='external',
                type='real',
                value=0.47,
                texname='y_{L}',
                lhablock='TOYCOUP',
                lhacode=[5])

ylI = Parameter(name='ylI',
                nature='external',
                type='real',
                value=0.29,
                texname='y_{L}^{I}',
                lhablock='TOYCOUP',
                lhacode=[6])

yrR = Parameter(name='yrR',
                nature='external',
                type='real',
                value=0.23,
                texname='y_{R}',
                lhablock='TOYCOUP',
                lhacode=[7])

yrI = Parameter(name='yrI',
                nature='external',
                type='real',
                value=0.37,
                texname='y_{R}^{I}',
                lhablock='TOYCOUP',
                lhacode=[8])

ydR = Parameter(name='ydR',
                nature='external',
                type='real',
                value=0.0021,
                texname='y_{D}',
                lhablock='TOYCOUP',
                lhacode=[9])

ydI = Parameter(name='ydI',
                nature='external',
                type='real',
                value=0.0014,
                texname='y_{D}^{I}',
                lhablock='TOYCOUP',
                lhacode=[10])

ctR = Parameter(name='ctR',
                nature='external',
                type='real',
                value=0.0011,
                texname='c_{T}',
                lhablock='TOYCOUP',
                lhacode=[11])

ctI = Parameter(name='ctI',
                nature='external',
                type='real',
                value=0.0017,
                texname='c_{T}^{I}',
                lhablock='TOYCOUP',
                lhacode=[12])

cvR = Parameter(name='cvR',
                nature='external',
                type='real',
                value=0.0013,
                texname='c_{V}',
                lhablock='TOYCOUP',
                lhacode=[13])

cvI = Parameter(name='cvI',
                nature='external',
                type='real',
                value=0.0019,
                texname='c_{V}^{I}',
                lhablock='TOYCOUP',
                lhacode=[14])
