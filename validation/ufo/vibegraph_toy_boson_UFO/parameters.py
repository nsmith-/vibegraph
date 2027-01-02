"""Masses and coupling strengths, every value distinct and every width zero; `xR` and
`xI` are the real and imaginary part of one coupling.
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

MST = Parameter(name='MST',
                nature='external',
                type='real',
                value=110.0,
                texname='MST',
                lhablock='MASS',
                lhacode=[9000025])

yh = Parameter(name='yh',
               nature='external',
               type='real',
               value=0.29,
               texname='yh',
               lhablock='TOYCOUP',
               lhacode=[4])

ysu = Parameter(name='ysu',
                nature='external',
                type='real',
                value=0.37,
                texname='ysu',
                lhablock='TOYCOUP',
                lhacode=[5])

ysd = Parameter(name='ysd',
                nature='external',
                type='real',
                value=0.19,
                texname='ysd',
                lhablock='TOYCOUP',
                lhacode=[6])

gaR = Parameter(name='gaR',
                nature='external',
                type='real',
                value=0.31,
                texname='gaR',
                lhablock='TOYCOUP',
                lhacode=[7])

gaI = Parameter(name='gaI',
                nature='external',
                type='real',
                value=0.23,
                texname='gaI',
                lhablock='TOYCOUP',
                lhacode=[8])

gbR = Parameter(name='gbR',
                nature='external',
                type='real',
                value=0.17,
                texname='gbR',
                lhablock='TOYCOUP',
                lhacode=[9])

gbI = Parameter(name='gbI',
                nature='external',
                type='real',
                value=-0.41,
                texname='gbI',
                lhablock='TOYCOUP',
                lhacode=[10])

gcR = Parameter(name='gcR',
                nature='external',
                type='real',
                value=53.0,
                texname='gcR',
                lhablock='TOYCOUP',
                lhacode=[11])

gcI = Parameter(name='gcI',
                nature='external',
                type='real',
                value=37.0,
                texname='gcI',
                lhablock='TOYCOUP',
                lhacode=[12])

gdR = Parameter(name='gdR',
                nature='external',
                type='real',
                value=0.0031,
                texname='gdR',
                lhablock='TOYCOUP',
                lhacode=[13])

gdI = Parameter(name='gdI',
                nature='external',
                type='real',
                value=-0.0019,
                texname='gdI',
                lhablock='TOYCOUP',
                lhacode=[14])

geR = Parameter(name='geR',
                nature='external',
                type='real',
                value=0.0023,
                texname='geR',
                lhablock='TOYCOUP',
                lhacode=[15])

geI = Parameter(name='geI',
                nature='external',
                type='real',
                value=0.0041,
                texname='geI',
                lhablock='TOYCOUP',
                lhacode=[16])

gfR = Parameter(name='gfR',
                nature='external',
                type='real',
                value=0.27,
                texname='gfR',
                lhablock='TOYCOUP',
                lhacode=[17])

gfI = Parameter(name='gfI',
                nature='external',
                type='real',
                value=0.33,
                texname='gfI',
                lhablock='TOYCOUP',
                lhacode=[18])

gacR = Parameter(name='gacR',
                 nature='external',
                 type='real',
                 value=-0.21,
                 texname='gacR',
                 lhablock='TOYCOUP',
                 lhacode=[19])

gacI = Parameter(name='gacI',
                 nature='external',
                 type='real',
                 value=0.43,
                 texname='gacI',
                 lhablock='TOYCOUP',
                 lhacode=[20])

gbcR = Parameter(name='gbcR',
                 nature='external',
                 type='real',
                 value=0.37,
                 texname='gbcR',
                 lhablock='TOYCOUP',
                 lhacode=[21])

gbcI = Parameter(name='gbcI',
                 nature='external',
                 type='real',
                 value=0.13,
                 texname='gbcI',
                 lhablock='TOYCOUP',
                 lhacode=[22])

gccR = Parameter(name='gccR',
                 nature='external',
                 type='real',
                 value=-29.0,
                 texname='gccR',
                 lhablock='TOYCOUP',
                 lhacode=[23])

gccI = Parameter(name='gccI',
                 nature='external',
                 type='real',
                 value=61.0,
                 texname='gccI',
                 lhablock='TOYCOUP',
                 lhacode=[24])

gdcR = Parameter(name='gdcR',
                 nature='external',
                 type='real',
                 value=0.0027,
                 texname='gdcR',
                 lhablock='TOYCOUP',
                 lhacode=[25])

gdcI = Parameter(name='gdcI',
                 nature='external',
                 type='real',
                 value=0.0047,
                 texname='gdcI',
                 lhablock='TOYCOUP',
                 lhacode=[26])

gecR = Parameter(name='gecR',
                 nature='external',
                 type='real',
                 value=-0.0037,
                 texname='gecR',
                 lhablock='TOYCOUP',
                 lhacode=[27])

gecI = Parameter(name='gecI',
                 nature='external',
                 type='real',
                 value=0.0016,
                 texname='gecI',
                 lhablock='TOYCOUP',
                 lhacode=[28])

gfcR = Parameter(name='gfcR',
                 nature='external',
                 type='real',
                 value=0.45,
                 texname='gfcR',
                 lhablock='TOYCOUP',
                 lhacode=[29])

gfcI = Parameter(name='gfcI',
                 nature='external',
                 type='real',
                 value=-0.14,
                 texname='gfcI',
                 lhablock='TOYCOUP',
                 lhacode=[30])
