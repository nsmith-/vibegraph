"""Masses, widths and coupling strengths, every value distinct.

The heavy Dirac and Majorana fermions are above the thresholds of their banked
decays and the vectors above theirs, so each stitched line can sit on its pole.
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

MBT = Parameter(name='MBT',
                nature='external',
                type='real',
                value=300.0,
                texname='MBT',
                lhablock='MASS',
                lhacode=[9000005])

MLT = Parameter(name='MLT',
                nature='external',
                type='real',
                value=10.0,
                texname='MLT',
                lhablock='MASS',
                lhacode=[9000011])

MKT = Parameter(name='MKT',
                nature='external',
                type='real',
                value=400.0,
                texname='MKT',
                lhablock='MASS',
                lhacode=[9000013])

MNT = Parameter(name='MNT',
                nature='external',
                type='real',
                value=60.0,
                texname='MNT',
                lhablock='MASS',
                lhacode=[9000012])

MMT = Parameter(name='MMT',
                nature='external',
                type='real',
                value=350.0,
                texname='MMT',
                lhablock='MASS',
                lhacode=[9000014])

MWT = Parameter(name='MWT',
                nature='external',
                type='real',
                value=200.0,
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

MSQ = Parameter(name='MSQ',
                nature='external',
                type='real',
                value=500.0,
                texname='MSQ',
                lhablock='MASS',
                lhacode=[9000034])

MDQ = Parameter(name='MDQ',
                nature='external',
                type='real',
                value=600.0,
                texname='MDQ',
                lhablock='MASS',
                lhacode=[9000006])

WBT = Parameter(name='WBT',
                nature='external',
                type='real',
                value=4.0,
                texname='WBT',
                lhablock='DECAY',
                lhacode=[9000005])

WKT = Parameter(name='WKT',
                nature='external',
                type='real',
                value=5.0,
                texname='WKT',
                lhablock='DECAY',
                lhacode=[9000013])

WMT = Parameter(name='WMT',
                nature='external',
                type='real',
                value=3.0,
                texname='WMT',
                lhablock='DECAY',
                lhacode=[9000014])

WWT = Parameter(name='WWT',
                nature='external',
                type='real',
                value=6.0,
                texname='WWT',
                lhablock='DECAY',
                lhacode=[9000024])

WZT = Parameter(name='WZT',
                nature='external',
                type='real',
                value=2.5,
                texname='WZT',
                lhablock='DECAY',
                lhacode=[9000023])

WDQ = Parameter(name='WDQ',
                nature='external',
                type='real',
                value=8.0,
                texname='WDQ',
                lhablock='DECAY',
                lhacode=[9000006])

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

gzl = Parameter(name='gzl',
                nature='external',
                type='real',
                value=0.23,
                texname='gzl',
                lhablock='TOYCOUP',
                lhacode=[3])

gzn = Parameter(name='gzn',
                nature='external',
                type='real',
                value=0.29,
                texname='gzn',
                lhablock='TOYCOUP',
                lhacode=[4])

gzkl = Parameter(name='gzkl',
                 nature='external',
                 type='real',
                 value=0.13,
                 texname='gzkl',
                 lhablock='TOYCOUP',
                 lhacode=[5])

gzbd = Parameter(name='gzbd',
                 nature='external',
                 type='real',
                 value=0.19,
                 texname='gzbd',
                 lhablock='TOYCOUP',
                 lhacode=[6])

gzw = Parameter(name='gzw',
                nature='external',
                type='real',
                value=0.27,
                texname='gzw',
                lhablock='TOYCOUP',
                lhacode=[7])

gwq = Parameter(name='gwq',
                nature='external',
                type='real',
                value=0.41,
                texname='gwq',
                lhablock='TOYCOUP',
                lhacode=[8])

gwn = Parameter(name='gwn',
                nature='external',
                type='real',
                value=0.37,
                texname='gwn',
                lhablock='TOYCOUP',
                lhacode=[9])

gwk = Parameter(name='gwk',
                nature='external',
                type='real',
                value=0.11,
                texname='gwk',
                lhablock='TOYCOUP',
                lhacode=[10])

gwm = Parameter(name='gwm',
                nature='external',
                type='real',
                value=0.43,
                texname='gwm',
                lhablock='TOYCOUP',
                lhacode=[11])

ysL = Parameter(name='ysL',
                nature='external',
                type='real',
                value=0.35,
                texname='ysL',
                lhablock='TOYCOUP',
                lhacode=[12])

ysR = Parameter(name='ysR',
                nature='external',
                type='real',
                value=0.21,
                texname='ysR',
                lhablock='TOYCOUP',
                lhacode=[13])

ydq = Parameter(name='ydq',
                nature='external',
                type='real',
                value=0.47,
                texname='ydq',
                lhablock='TOYCOUP',
                lhacode=[14])

ydb = Parameter(name='ydb',
                nature='external',
                type='real',
                value=0.33,
                texname='ydb',
                lhablock='TOYCOUP',
                lhacode=[15])

gzv = Parameter(name='gzv',
                nature='external',
                type='real',
                value=0.15,
                texname='gzv',
                lhablock='TOYCOUP',
                lhacode=[16])
