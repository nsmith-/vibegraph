"""The Lorentz structures: a vector current and two Yukawas for the fermions, and for the
charged boson vertices two momentum structures of a vector and two scalars (`VSS*`, and
`SSV*` with the vector last), three of two vectors and a scalar, the CP-odd one among them,
and a contact.
"""

from object_library import all_lorentz, Lorentz

FFV1 = Lorentz(name='FFV1',
               spins=[2, 2, 3],
               structure='Gamma(3,2,1)')

FFV2 = Lorentz(name='FFV2',
               spins=[2, 2, 3],
               structure='Gamma(3,2,-1)*ProjM(-1,1)')

FFS1 = Lorentz(name='FFS1',
               spins=[2, 2, 1],
               structure='Identity(2,1)')

FFS2 = Lorentz(name='FFS2',
               spins=[2, 2, 1],
               structure='ProjM(2,1)')

FFS3 = Lorentz(name='FFS3',
               spins=[2, 2, 1],
               structure='ProjP(2,1)')

VSS1 = Lorentz(name='VSS1',
               spins=[3, 1, 1],
               structure='P(1,2) - P(1,3)')

VSS2 = Lorentz(name='VSS2',
               spins=[3, 1, 1],
               structure='P(1,3)')

SSV1 = Lorentz(name='SSV1',
               spins=[1, 1, 3],
               structure='P(3,2) - P(3,1)')

SSV2 = Lorentz(name='SSV2',
               spins=[1, 1, 3],
               structure='P(3,1)')

VVS1 = Lorentz(name='VVS1',
               spins=[3, 3, 1],
               structure='Metric(1,2)')

VVS2 = Lorentz(name='VVS2',
               spins=[3, 3, 1],
               structure='P(1,2)*P(2,1)')

VVS3 = Lorentz(name='VVS3',
               spins=[3, 3, 1],
               structure='Epsilon(1,2,-1,-2)*P(-1,1)*P(-2,2)')

VVSS1 = Lorentz(name='VVSS1',
                spins=[3, 3, 1, 1],
                structure='Metric(1,2)')
