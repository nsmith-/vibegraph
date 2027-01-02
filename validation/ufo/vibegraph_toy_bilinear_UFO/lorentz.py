"""One fermion bilinear per Lorentz structure. Spinor index 1 is the anti-fermion listed
first, whose field is unbarred, and index 2 the barred one's partner.

`FFVa` and `FFSa`, for a letter `a`, are the structures a neutral vertex and the `ut~ dt`
vertex carry. `FFVac` and `FFSac` are their Hermitian images, which the `dt~ ut` vertex
carries: the chain reversed, `P_L` and `P_R` exchanged, and the fermion slots of the
momenta exchanged, up to a sign the coupling holds. `FFSH`, `FFVM` and `FFVN` are their own images.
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

FFVA = Lorentz(name='FFVA',
               spins=[2, 2, 3],
               structure='P(3,1)*ProjP(2,1)')

FFVAc = Lorentz(name='FFVAc',
                spins=[2, 2, 3],
                structure='P(3,2)*ProjM(2,1)')

FFVB = Lorentz(name='FFVB',
               spins=[2, 2, 3],
               structure='Sigma(-1,3,2,-2)*P(-1,3)*ProjP(-2,1)')

FFVBc = Lorentz(name='FFVBc',
                spins=[2, 2, 3],
                structure='Sigma(-1,3,2,-2)*P(-1,3)*ProjM(-2,1)')

FFVC = Lorentz(name='FFVC',
               spins=[2, 2, 3],
               structure='Sigma(-1,3,2,-2)*P(-1,1)*ProjM(-2,1)')

FFVCc = Lorentz(name='FFVCc',
                spins=[2, 2, 3],
                structure='Sigma(-1,3,2,-2)*P(-1,2)*ProjP(-2,1)')

FFVD = Lorentz(name='FFVD',
               spins=[2, 2, 3],
               structure='P(-1,3)*Gamma(-1,2,-2)*Gamma(3,-2,-3)*ProjP(-3,1)')

FFVDc = Lorentz(name='FFVDc',
                spins=[2, 2, 3],
                structure='P(-1,3)*Gamma(3,2,-2)*Gamma(-1,-2,-3)*ProjM(-3,1)')

FFVE = Lorentz(name='FFVE',
               spins=[2, 2, 3],
               structure='P(-1,1)*Gamma(3,2,-2)*Gamma(-1,-2,-3)*ProjP(-3,1) '
                         '- P(-1,1)*Gamma(-1,2,-2)*Gamma(3,-2,-3)*ProjP(-3,1)')

FFVEc = Lorentz(name='FFVEc',
                spins=[2, 2, 3],
                structure='P(-1,2)*Gamma(3,2,-2)*Gamma(-1,-2,-3)*ProjM(-3,1) '
                          '- P(-1,2)*Gamma(-1,2,-2)*Gamma(3,-2,-3)*ProjM(-3,1)')

FFVF = Lorentz(name='FFVF',
               spins=[2, 2, 3],
               structure='P(3,1)*P(-1,3)*Gamma(-1,2,-2)*ProjM(-2,1)')

FFVFc = Lorentz(name='FFVFc',
                spins=[2, 2, 3],
                structure='P(3,2)*P(-1,3)*Gamma(-1,2,-2)*ProjM(-2,1)')

FFVG = Lorentz(name='FFVG',
               spins=[2, 2, 3],
               structure='Epsilon(3,-1,-2,-3)*P(-1,1)*P(-2,3)*Gamma(-3,2,-4)*ProjP(-4,1)')

FFVGc = Lorentz(name='FFVGc',
                spins=[2, 2, 3],
                structure='Epsilon(3,-1,-2,-3)*P(-1,2)*P(-2,3)*Gamma(-3,2,-4)*ProjP(-4,1)')

FFVM = Lorentz(name='FFVM',
               spins=[2, 2, 3],
               structure='P(-1,3)*Gamma(3,2,-2)*Gamma(-1,-2,-3)*Gamma5(-3,1) '
                         '- P(-1,3)*Gamma(-1,2,-2)*Gamma(3,-2,-3)*Gamma5(-3,1)')

FFVN = Lorentz(name='FFVN',
               spins=[2, 2, 3],
               structure='Sigma(-1,3,2,-2)*P(-1,3)*Gamma5(-2,1)')

FFVO = Lorentz(name='FFVO',
               spins=[2, 2, 3],
               structure='ProjP(2,-1)*Gamma(3,-1,1)')

FFVOc = Lorentz(name='FFVOc',
                spins=[2, 2, 3],
                structure='Gamma(3,2,-1)*ProjM(-1,1)')

FFVQ = Lorentz(name='FFVQ',
               spins=[2, 2, 3],
               structure='P(-1,1)*P(-2,3)*Gamma(-1,2,-3)*Gamma(3,-3,-4)*Gamma(-2,-4,-5)*ProjM(-5,1)')

FFVQc = Lorentz(name='FFVQc',
                spins=[2, 2, 3],
                structure='P(-1,2)*P(-2,3)*Gamma(-2,2,-3)*Gamma(3,-3,-4)*Gamma(-1,-4,-5)*ProjM(-5,1)')

FFSH = Lorentz(name='FFSH',
               spins=[2, 2, 1],
               structure='P(-1,3)*Gamma(-1,2,-2)*Gamma5(-2,1)')

FFSJ = Lorentz(name='FFSJ',
               spins=[2, 2, 1],
               structure='P(-1,1)*Gamma(-1,2,-2)*ProjM(-2,1)')

FFSJc = Lorentz(name='FFSJc',
                spins=[2, 2, 1],
                structure='P(-1,2)*Gamma(-1,2,-2)*ProjM(-2,1)')

FFSK = Lorentz(name='FFSK',
               spins=[2, 2, 1],
               structure='P(-1,1)*P(-1,3)*ProjP(2,1)')

FFSKc = Lorentz(name='FFSKc',
                spins=[2, 2, 1],
                structure='P(-1,2)*P(-1,3)*ProjM(2,1)')

FFSL = Lorentz(name='FFSL',
               spins=[2, 2, 1],
               structure='Sigma(-1,-2,2,-3)*P(-1,1)*P(-2,3)*ProjP(-3,1)')

FFSLc = Lorentz(name='FFSLc',
                spins=[2, 2, 1],
                structure='Sigma(-1,-2,2,-3)*P(-1,2)*P(-2,3)*ProjM(-3,1)')
