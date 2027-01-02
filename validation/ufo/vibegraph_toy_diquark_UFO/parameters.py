"""Masses, widths and coupling strengths, every value distinct."""

from object_library import all_parameters, Parameter

ZERO = Parameter(name='ZERO',
                 nature='internal',
                 type='real',
                 value='0.0',
                 texname='0')

MUT = Parameter(name='MUT',
                nature='external',
                type='real',
                value=5.0,
                texname='MUT',
                lhablock='MASS',
                lhacode=[9000002])

MDT = Parameter(name='MDT',
                nature='external',
                type='real',
                value=15.0,
                texname='MDT',
                lhablock='MASS',
                lhacode=[9000001])

MXT = Parameter(name='MXT',
                nature='external',
                type='real',
                value=350.0,
                texname='MXT',
                lhablock='MASS',
                lhacode=[9000008])

MBT = Parameter(name='MBT',
                nature='external',
                type='real',
                value=300.0,
                texname='MBT',
                lhablock='MASS',
                lhacode=[9000005])

MZT = Parameter(name='MZT',
                nature='external',
                type='real',
                value=90.0,
                texname='MZT',
                lhablock='MASS',
                lhacode=[9000023])

MD3 = Parameter(name='MD3',
                nature='external',
                type='real',
                value=600.0,
                texname='MD3',
                lhablock='MASS',
                lhacode=[9000061])

MD6 = Parameter(name='MD6',
                nature='external',
                type='real',
                value=650.0,
                texname='MD6',
                lhablock='MASS',
                lhacode=[9000062])

MS6 = Parameter(name='MS6',
                nature='external',
                type='real',
                value=900.0,
                texname='MS6',
                lhablock='MASS',
                lhacode=[9000063])

MLT = Parameter(name='MLT',
                nature='external',
                type='real',
                value=10.0,
                texname='MLT',
                lhablock='MASS',
                lhacode=[9000011])

MQ4 = Parameter(name='MQ4',
                nature='external',
                type='real',
                value=400.0,
                texname='MQ4',
                lhablock='MASS',
                lhacode=[9000064])

WXT = Parameter(name='WXT',
                nature='external',
                type='real',
                value=3.0,
                texname='WXT',
                lhablock='DECAY',
                lhacode=[9000008])

WBT = Parameter(name='WBT',
                nature='external',
                type='real',
                value=4.0,
                texname='WBT',
                lhablock='DECAY',
                lhacode=[9000005])

WD3 = Parameter(name='WD3',
                nature='external',
                type='real',
                value=8.0,
                texname='WD3',
                lhablock='DECAY',
                lhacode=[9000061])

WD6 = Parameter(name='WD6',
                nature='external',
                type='real',
                value=9.0,
                texname='WD6',
                lhablock='DECAY',
                lhacode=[9000062])

WS6 = Parameter(name='WS6',
                nature='external',
                type='real',
                value=12.0,
                texname='WS6',
                lhablock='DECAY',
                lhacode=[9000063])

WQ4 = Parameter(name='WQ4',
                nature='external',
                type='real',
                value=6.0,
                texname='WQ4',
                lhablock='DECAY',
                lhacode=[9000064])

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

gzx = Parameter(name='gzx',
                nature='external',
                type='real',
                value=0.23,
                texname='gzx',
                lhablock='TOYCOUP',
                lhacode=[3])

gzb = Parameter(name='gzb',
                nature='external',
                type='real',
                value=0.29,
                texname='gzb',
                lhablock='TOYCOUP',
                lhacode=[4])

gzxu = Parameter(name='gzxu',
                 nature='external',
                 type='real',
                 value=0.19,
                 texname='gzxu',
                 lhablock='TOYCOUP',
                 lhacode=[5])

gzbd = Parameter(name='gzbd',
                 nature='external',
                 type='real',
                 value=0.13,
                 texname='gzbd',
                 lhablock='TOYCOUP',
                 lhacode=[6])

y3d = Parameter(name='y3d',
                nature='external',
                type='real',
                value=0.47,
                texname='y3d',
                lhablock='TOYCOUP',
                lhacode=[7])

y3b = Parameter(name='y3b',
                nature='external',
                type='real',
                value=0.33,
                texname='y3b',
                lhablock='TOYCOUP',
                lhacode=[8])

y6d = Parameter(name='y6d',
                nature='external',
                type='real',
                value=0.43,
                texname='y6d',
                lhablock='TOYCOUP',
                lhacode=[9])

y6b = Parameter(name='y6b',
                nature='external',
                type='real',
                value=0.37,
                texname='y6b',
                lhablock='TOYCOUP',
                lhacode=[10])

ysu = Parameter(name='ysu',
                nature='external',
                type='real',
                value=0.41,
                texname='ysu',
                lhablock='TOYCOUP',
                lhacode=[11])

ysx = Parameter(name='ysx',
                nature='external',
                type='real',
                value=0.35,
                texname='ysx',
                lhablock='TOYCOUP',
                lhacode=[12])

yqd = Parameter(name='yqd',
                nature='external',
                type='real',
                value=0.39,
                texname='yqd',
                lhablock='TOYCOUP',
                lhacode=[13])

yqb = Parameter(name='yqb',
                nature='external',
                type='real',
                value=0.27,
                texname='yqb',
                lhablock='TOYCOUP',
                lhacode=[14])
