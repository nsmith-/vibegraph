"""One contact of four fermions per Lorentz structure. Slots 1 and 3 hold the anti-fermions,
whose spinor index is a chain's column, and slots 2 and 4 its row.

`FFFFa`, for a letter `a`, is the structure of the `ut~ dt et~ nt` vertex and `FFFFac` its
Hermitian image, which the `dt~ ut nt~ et` one carries: each chain reversed and `P_L` and
`P_R` exchanged, up to a sign. `FFFFG` and `FFFFK` join the first pair's fermions to the
second's. `FFFFB` and `FFFFJ` are their own images, `FFFFJ` with the opposite sign.
"""

from object_library import all_lorentz, Lorentz

FFV1 = Lorentz(name='FFV1',
               spins=[2, 2, 3],
               structure='Gamma(3,2,1)')

FFV2 = Lorentz(name='FFV2',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*ProjM(-1,1)')

FFFFA = Lorentz(name='FFFFA',
                spins=[2, 2, 2, 2],
                structure='Gamma(-1,2,-2)*Gamma(-1,4,-3)*ProjM(-2,1)*ProjM(-3,3)')

FFFFB = Lorentz(name='FFFFB',
                spins=[2, 2, 2, 2],
                structure='Gamma(-1,2,-2)*Gamma(-1,4,-3)*ProjP(-2,1)*ProjM(-3,3)')

FFFFC = Lorentz(name='FFFFC',
                spins=[2, 2, 2, 2],
                structure='ProjP(2,1)*ProjM(4,3)')

FFFFCc = Lorentz(name='FFFFCc',
                 spins=[2, 2, 2, 2],
                 structure='ProjM(2,1)*ProjP(4,3)')

FFFFD = Lorentz(name='FFFFD',
                spins=[2, 2, 2, 2],
                structure='ProjP(2,1)*ProjP(4,3)')

FFFFDc = Lorentz(name='FFFFDc',
                 spins=[2, 2, 2, 2],
                 structure='ProjM(2,1)*ProjM(4,3)')

FFFFE = Lorentz(name='FFFFE',
                spins=[2, 2, 2, 2],
                structure='Gamma(-2,2,-4)*Gamma(-1,-4,-3)*ProjP(-3,1)*Gamma(-1,4,-6)*Gamma(-2,-6,-5)*ProjP(-5,3)')

FFFFEc = Lorentz(name='FFFFEc',
                 spins=[2, 2, 2, 2],
                 structure='Gamma(-2,2,-4)*Gamma(-1,-4,-3)*ProjM(-3,1)*Gamma(-1,4,-6)*Gamma(-2,-6,-5)*ProjM(-5,3)')

FFFFF = Lorentz(name='FFFFF',
                spins=[2, 2, 2, 2],
                structure='Gamma(-2,2,-4)*Gamma(-1,-4,-3)*ProjP(-3,1)*Gamma(-2,4,-6)*Gamma(-1,-6,-5)*ProjP(-5,3)')

FFFFFc = Lorentz(name='FFFFFc',
                 spins=[2, 2, 2, 2],
                 structure='Gamma(-2,2,-4)*Gamma(-1,-4,-3)*ProjM(-3,1)*Gamma(-2,4,-6)*Gamma(-1,-6,-5)*ProjM(-5,3)')

FFFFG = Lorentz(name='FFFFG',
                spins=[2, 2, 2, 2],
                structure='ProjP(2,3)*ProjM(4,1)')

FFFFGc = Lorentz(name='FFFFGc',
                 spins=[2, 2, 2, 2],
                 structure='ProjM(4,1)*ProjP(2,3)')

FFFFH = Lorentz(name='FFFFH',
                spins=[2, 2, 2, 2],
                structure='Sigma(-1,-2,2,-3)*Sigma(-1,-2,4,-4)*ProjP(-3,1)*ProjP(-4,3)')

FFFFHc = Lorentz(name='FFFFHc',
                 spins=[2, 2, 2, 2],
                 structure='Sigma(-1,-2,2,-3)*Sigma(-1,-2,4,-4)*ProjM(-3,1)*ProjM(-4,3)')

FFFFJ = Lorentz(name='FFFFJ',
                spins=[2, 2, 2, 2],
                structure='Identity(2,1)*Gamma5(4,3)')

FFFFK = Lorentz(name='FFFFK',
                spins=[2, 2, 2, 2],
                structure='Gamma(-1,2,-2)*Gamma(-1,4,-3)*ProjM(-2,3)*ProjP(-3,1)')

FFFFKc = Lorentz(name='FFFFKc',
                 spins=[2, 2, 2, 2],
                 structure='Gamma(-1,2,-2)*Gamma(-1,4,-3)*ProjP(-2,3)*ProjM(-3,1)')
