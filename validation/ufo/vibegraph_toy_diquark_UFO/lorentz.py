"""The vector and chiral currents, and the chiral scalar vertices."""

from object_library import all_lorentz, Lorentz

FFV1 = Lorentz(name='FFV1',
               spins=[2, 2, 3],
               structure='Gamma(3,2,1)')

FFV2 = Lorentz(name='FFV2',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*ProjM(-1,1)')

FFV3 = Lorentz(name='FFV3',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*ProjP(-1,1)')

FFS1 = Lorentz(name='FFS1',
               spins=[2, 2, 1],
               structure='ProjM(2,1)')

FFS2 = Lorentz(name='FFS2',
               spins=[2, 2, 1],
               structure='ProjP(2,1)')
