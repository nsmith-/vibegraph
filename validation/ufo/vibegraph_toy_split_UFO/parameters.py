"""Masses and coupling strengths, every value distinct. Every particle is stable, and
every propagator of a banked process a fermion in the t or u channel.

A pair `x`, `xI` is the real and imaginary part of one Wilson coefficient: `cd` the
dipole's, `ya` and `yb` those of the two Yukawa vertices on `ut~ dt st+`.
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

MST = Parameter(name='MST',
                nature='external',
                type='real',
                value=125.0,
                texname='M_{S}',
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
                value=0.17,
                texname='gzd',
                lhablock='TOYCOUP',
                lhacode=[2])

gw = Parameter(name='gw',
               nature='external',
               type='real',
               value=0.43,
               texname='gw',
               lhablock='TOYCOUP',
               lhacode=[3])

gs = Parameter(name='gs',
               nature='external',
               type='real',
               value=0.29,
               texname='gs',
               lhablock='TOYCOUP',
               lhacode=[4])

cd = Parameter(name='cd',
               nature='external',
               type='real',
               value=0.0011,
               texname='cd',
               lhablock='TOYCOUP',
               lhacode=[5])

cdI = Parameter(name='cdI',
                nature='external',
                type='real',
                value=0.0017,
                texname='cdI',
                lhablock='TOYCOUP',
                lhacode=[6])

ya = Parameter(name='ya',
               nature='external',
               type='real',
               value=0.23,
               texname='ya',
               lhablock='TOYCOUP',
               lhacode=[7])

yaI = Parameter(name='yaI',
                nature='external',
                type='real',
                value=0.41,
                texname='yaI',
                lhablock='TOYCOUP',
                lhacode=[8])

yb = Parameter(name='yb',
               nature='external',
               type='real',
               value=0.37,
               texname='yb',
               lhablock='TOYCOUP',
               lhacode=[9])

ybI = Parameter(name='ybI',
                nature='external',
                type='real',
                value=-0.19,
                texname='ybI',
                lhablock='TOYCOUP',
                lhacode=[10])
