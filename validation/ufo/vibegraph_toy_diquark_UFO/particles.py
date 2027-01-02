"""Ten fields for decay chains whose coloured fermions meet in pairs: four Dirac
colour triplets, a Dirac lepton, a neutral vector, three scalar diquarks and a scalar
leptoquark `q4`.

`d3` is a colour triplet and couples through an epsilon tensor, `d6` and `s6` are
sextets and couple through a Clebsch-Gordan coefficient. `s6` pairs two equal
fermions. `xt` and `bt` are the heavy fermions a chain stitches. `zt` is stable, so it
can be a t-channel line; the diquarks and the heavy fermions have a width.
"""

from __future__ import division
from object_library import all_particles, Particle
import parameters as Param

ut = Particle(pdg_code=9000002,
              name='ut',
              antiname='ut~',
              spin=2,
              color=3,
              mass=Param.MUT,
              width=Param.ZERO,
              texname='ut',
              antitexname='ut~',
              charge=2/3,
              GhostNumber=0,
              LeptonNumber=0)

ut__tilde__ = ut.anti()

dt = Particle(pdg_code=9000001,
              name='dt',
              antiname='dt~',
              spin=2,
              color=3,
              mass=Param.MDT,
              width=Param.ZERO,
              texname='dt',
              antitexname='dt~',
              charge=-1/3,
              GhostNumber=0,
              LeptonNumber=0)

dt__tilde__ = dt.anti()

xt = Particle(pdg_code=9000008,
              name='xt',
              antiname='xt~',
              spin=2,
              color=3,
              mass=Param.MXT,
              width=Param.WXT,
              texname='xt',
              antitexname='xt~',
              charge=2/3,
              GhostNumber=0,
              LeptonNumber=0)

xt__tilde__ = xt.anti()

bt = Particle(pdg_code=9000005,
              name='bt',
              antiname='bt~',
              spin=2,
              color=3,
              mass=Param.MBT,
              width=Param.WBT,
              texname='bt',
              antitexname='bt~',
              charge=-1/3,
              GhostNumber=0,
              LeptonNumber=0)

bt__tilde__ = bt.anti()

zt = Particle(pdg_code=9000023,
              name='zt',
              antiname='zt',
              spin=3,
              color=1,
              mass=Param.MZT,
              width=Param.ZERO,
              texname='zt',
              antitexname='zt',
              charge=0,
              GhostNumber=0,
              LeptonNumber=0)

d3 = Particle(pdg_code=9000061,
              name='d3',
              antiname='d3~',
              spin=1,
              color=3,
              mass=Param.MD3,
              width=Param.WD3,
              texname='d3',
              antitexname='d3~',
              charge=-1/3,
              GhostNumber=0,
              LeptonNumber=0)

d3__tilde__ = d3.anti()

d6 = Particle(pdg_code=9000062,
              name='d6',
              antiname='d6~',
              spin=1,
              color=6,
              mass=Param.MD6,
              width=Param.WD6,
              texname='d6',
              antitexname='d6~',
              charge=1/3,
              GhostNumber=0,
              LeptonNumber=0)

d6__tilde__ = d6.anti()

s6 = Particle(pdg_code=9000063,
              name='s6',
              antiname='s6~',
              spin=1,
              color=6,
              mass=Param.MS6,
              width=Param.WS6,
              texname='s6',
              antitexname='s6~',
              charge=4/3,
              GhostNumber=0,
              LeptonNumber=0)

s6__tilde__ = s6.anti()

lt__minus__ = Particle(pdg_code=9000011,
                       name='lt-',
                       antiname='lt+',
                       spin=2,
                       color=1,
                       mass=Param.MLT,
                       width=Param.ZERO,
                       texname='lt-',
                       antitexname='lt+',
                       charge=-1,
                       GhostNumber=0,
                       LeptonNumber=0)

lt__plus__ = lt__minus__.anti()

q4 = Particle(pdg_code=9000064,
              name='q4',
              antiname='q4~',
              spin=1,
              color=3,
              mass=Param.MQ4,
              width=Param.WQ4,
              texname='q4',
              antitexname='q4~',
              charge=-4/3,
              GhostNumber=0,
              LeptonNumber=0)

q4__tilde__ = q4.anti()
