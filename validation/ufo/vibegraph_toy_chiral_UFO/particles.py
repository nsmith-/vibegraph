"""Four fields: Dirac fermions `ft` (neutral) and `bt` of different masses, a charged
scalar `hc` and a neutral vector `vt`.

`ft`, `bt` and `hc` stand for the top, the bottom and the charged Higgs of a
two-Higgs-doublet model.
"""

from __future__ import division
from object_library import all_particles, Particle
import parameters as Param

ft = Particle(pdg_code=9000031,
              name='ft',
              antiname='ft~',
              spin=2,
              color=1,
              mass=Param.MFT,
              width=Param.ZERO,
              texname='f_t',
              antitexname='\\bar f_t',
              charge=0,
              GhostNumber=0,
              LeptonNumber=1)

ft__tilde__ = ft.anti()

bt = Particle(pdg_code=9000032,
              name='bt',
              antiname='bt~',
              spin=2,
              color=1,
              mass=Param.MBT,
              width=Param.ZERO,
              texname='b_t',
              antitexname='\\bar b_t',
              charge=-1,
              GhostNumber=0,
              LeptonNumber=1)

bt__tilde__ = bt.anti()

vt = Particle(pdg_code=9000033,
              name='vt',
              antiname='vt',
              spin=3,
              color=1,
              mass=Param.MVT,
              width=Param.WVT,
              texname='V',
              antitexname='V',
              charge=0,
              GhostNumber=0,
              LeptonNumber=0)

hc = Particle(pdg_code=9000037,
              name='hc+',
              antiname='hc-',
              spin=1,
              color=1,
              mass=Param.MHC,
              width=Param.WHC,
              texname='H^+',
              antitexname='H^-',
              charge=1,
              GhostNumber=0,
              LeptonNumber=0)

hc__tilde__ = hc.anti()
