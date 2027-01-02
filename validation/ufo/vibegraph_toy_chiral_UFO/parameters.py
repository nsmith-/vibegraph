"""Masses, widths and one coupling strength per vertex, `yl` and `yr` for the two
chiralities of the scalar vertex. Every value is distinct and neither 0 nor 1."""

from object_library import all_parameters, Parameter

ZERO = Parameter(name='ZERO',
                 nature='internal',
                 type='real',
                 value='0.0',
                 texname='0')

MFT = Parameter(name='MFT',
                nature='external',
                type='real',
                value=150.0,
                texname='M_{f_t}',
                lhablock='MASS',
                lhacode=[9000031])

MBT = Parameter(name='MBT',
                nature='external',
                type='real',
                value=20.0,
                texname='M_{b_t}',
                lhablock='MASS',
                lhacode=[9000032])

MVT = Parameter(name='MVT',
                nature='external',
                type='real',
                value=300.0,
                texname='M_{V}',
                lhablock='MASS',
                lhacode=[9000033])

MHC = Parameter(name='MHC',
                nature='external',
                type='real',
                value=180.0,
                texname='M_{H^+}',
                lhablock='MASS',
                lhacode=[9000037])

WVT = Parameter(name='WVT',
                nature='external',
                type='real',
                value=2.0,
                texname='\\Gamma_{V}',
                lhablock='DECAY',
                lhacode=[9000033])

WHC = Parameter(name='WHC',
                nature='external',
                type='real',
                value=1.5,
                texname='\\Gamma_{H^+}',
                lhablock='DECAY',
                lhacode=[9000037])

gf = Parameter(name='gf',
               nature='external',
               type='real',
               value=0.31,
               texname='g_f',
               lhablock='TOYCOUP',
               lhacode=[1])

gb = Parameter(name='gb',
               nature='external',
               type='real',
               value=0.23,
               texname='g_b',
               lhablock='TOYCOUP',
               lhacode=[2])

gh = Parameter(name='gh',
               nature='external',
               type='real',
               value=0.27,
               texname='g_h',
               lhablock='TOYCOUP',
               lhacode=[3])

yl = Parameter(name='yl',
               nature='external',
               type='real',
               value=0.53,
               texname='y_L',
               lhablock='TOYCOUP',
               lhacode=[4])

yr = Parameter(name='yr',
               nature='external',
               type='real',
               value=0.19,
               texname='y_R',
               lhablock='TOYCOUP',
               lhacode=[5])
