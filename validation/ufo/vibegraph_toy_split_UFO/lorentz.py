"""The commutator `[pslash, gamma^mu]`-type dipole as one structure (`FFV5`) and as its two
orders (`FFV6`, `FFV7`), each with one chirality, beside the vector currents and the
two chiral Yukawas. `FFV5` is the right-handed `-(FFV6) + FFV7`.
"""

from object_library import all_lorentz, Lorentz

FFV1 = Lorentz(name='FFV1',
               spins=[2, 2, 3],
               structure='Gamma(3,2,1)')

FFV2 = Lorentz(name='FFV2',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*ProjM(-1,1)')

FFV5 = Lorentz(name='FFV5',
               spins=[2, 2, 3],
               structure='-(P(-1,3)*Gamma(-1,2,-3)*Gamma(3,-3,-2)*ProjP(-2,1)) + P(-1,3)*Gamma(-1,-3,-2)*Gamma(3,2,-3)*ProjP(-2,1)')

FFV6 = Lorentz(name='FFV6',
               spins=[2, 2, 3],
               structure='P(-1,3)*Gamma(-1,2,-3)*Gamma(3,-3,-2)*ProjM(-2,1)')

FFV7 = Lorentz(name='FFV7',
               spins=[2, 2, 3],
               structure='P(-1,3)*Gamma(-1,-3,-2)*Gamma(3,2,-3)*ProjM(-2,1)')

FFS3 = Lorentz(name='FFS3',
               spins=[2, 2, 1],
               structure='ProjM(2,1)')

FFS4 = Lorentz(name='FFS4',
               spins=[2, 2, 1],
               structure='ProjP(2,1)')
