"""The Lorentz structures. Spinor index 1 is the anti-fermion listed first, whose field
is unbarred, and index 2 the barred one's partner, as in `vibegraph_toy_cpodd_UFO`.

`FFS1` and `FFS2` are the two chiral Yukawas, `FFS3` the derivative current
`pslash P_L`, `FFV3` and `FFV4` the tensor dipoles `sigma^{mu nu} p_mu` times `P_R` and
`P_L` written with a literal `Sigma`, and `FFV5` and `FFV6` the difference of the
fermion momenta times `P_R` and `P_L`, a charged vertex with no gamma matrix.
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
               structure='Sigma(-1,3,2,-2)*P(-1,3)*ProjP(-2,1)')

FFV4 = Lorentz(name='FFV4',
               spins=[2, 2, 3],
               structure='Sigma(-1,3,2,-2)*P(-1,3)*ProjM(-2,1)')

FFV5 = Lorentz(name='FFV5',
               spins=[2, 2, 3],
               structure='P(3,1)*ProjP(2,1) - P(3,2)*ProjP(2,1)')

FFV6 = Lorentz(name='FFV6',
               spins=[2, 2, 3],
               structure='P(3,1)*ProjM(2,1) - P(3,2)*ProjM(2,1)')

FFS1 = Lorentz(name='FFS1',
               spins=[2, 2, 1],
               structure='ProjM(2,1)')

FFS2 = Lorentz(name='FFS2',
               spins=[2, 2, 1],
               structure='ProjP(2,1)')

FFS3 = Lorentz(name='FFS3',
               spins=[2, 2, 1],
               structure='P(-1,3)*Gamma(-1,2,-2)*ProjM(-2,1)')

VVS1 = Lorentz(name='VVS1',
               spins=[3, 3, 1],
               structure='Metric(1,2)')
