"""The structures the chains use: the chiral and vector currents, the axial current a
Majorana fermion has with a neutral vector, the chiral scalar vertices, and the
three-vector vertex as FeynRules writes the Standard Model's.
"""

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

FFV4 = Lorentz(name='FFV4',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*Gamma5(-1,1)')

FFS1 = Lorentz(name='FFS1',
               spins=[2, 2, 1],
               structure='ProjM(2,1)')

FFS2 = Lorentz(name='FFS2',
               spins=[2, 2, 1],
               structure='ProjP(2,1)')

VVV1 = Lorentz(name='VVV1',
               spins=[3, 3, 3],
               structure='P(3,1)*Metric(1,2) - P(3,2)*Metric(1,2) - P(2,1)*Metric(1,3) + P(2,3)*Metric(1,3) + P(1,2)*Metric(2,3) - P(1,3)*Metric(2,3)')
