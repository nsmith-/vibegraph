"""Eleven fields, every one colourless, for decay chains with Majorana fermions and
fermion-number-violating vertices.

`ut`, `dt`, `bt` are Dirac fermions of quark charge, `lt-` and `kt-` Dirac fermions
of charge -1, `nt` a light stable Majorana fermion and `mt` a heavy unstable one.
`wt+` and `zt` are the vectors a chain stitches, `sq` a scalar joining `ut` to
`nt`, and `dq` the scalar whose vertices pair two particles. The unstable fields
(`bt`, `kt-`, `mt`, `wt+`, `zt`, `dq`) have a width; no banked process exchanges one
of them in a t-channel, where MadGraph's standalone output keeps the width and
MadEvent drops it.
"""

from __future__ import division
from object_library import all_particles, Particle
import parameters as Param

ut = Particle(pdg_code=9000002,
              name='ut',
              antiname='ut~',
              spin=2,
              color=1,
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
              color=1,
              mass=Param.MDT,
              width=Param.ZERO,
              texname='dt',
              antitexname='dt~',
              charge=-1/3,
              GhostNumber=0,
              LeptonNumber=0)

dt__tilde__ = dt.anti()

bt = Particle(pdg_code=9000005,
              name='bt',
              antiname='bt~',
              spin=2,
              color=1,
              mass=Param.MBT,
              width=Param.WBT,
              texname='bt',
              antitexname='bt~',
              charge=-1/3,
              GhostNumber=0,
              LeptonNumber=0)

bt__tilde__ = bt.anti()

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

kt__minus__ = Particle(pdg_code=9000013,
                       name='kt-',
                       antiname='kt+',
                       spin=2,
                       color=1,
                       mass=Param.MKT,
                       width=Param.WKT,
                       texname='kt-',
                       antitexname='kt+',
                       charge=-1,
                       GhostNumber=0,
                       LeptonNumber=0)

kt__plus__ = kt__minus__.anti()

nt = Particle(pdg_code=9000012,
              name='nt',
              antiname='nt',
              spin=2,
              color=1,
              mass=Param.MNT,
              width=Param.ZERO,
              texname='nt',
              antitexname='nt',
              charge=0,
              GhostNumber=0,
              LeptonNumber=0)

mt = Particle(pdg_code=9000014,
              name='mt',
              antiname='mt',
              spin=2,
              color=1,
              mass=Param.MMT,
              width=Param.WMT,
              texname='mt',
              antitexname='mt',
              charge=0,
              GhostNumber=0,
              LeptonNumber=0)

wt__plus__ = Particle(pdg_code=9000024,
                      name='wt+',
                      antiname='wt-',
                      spin=3,
                      color=1,
                      mass=Param.MWT,
                      width=Param.WWT,
                      texname='wt+',
                      antitexname='wt-',
                      charge=1,
                      GhostNumber=0,
                      LeptonNumber=0)

wt__minus__ = wt__plus__.anti()

zt = Particle(pdg_code=9000023,
              name='zt',
              antiname='zt',
              spin=3,
              color=1,
              mass=Param.MZT,
              width=Param.WZT,
              texname='zt',
              antitexname='zt',
              charge=0,
              GhostNumber=0,
              LeptonNumber=0)

sq = Particle(pdg_code=9000034,
              name='sq',
              antiname='sq~',
              spin=1,
              color=1,
              mass=Param.MSQ,
              width=Param.ZERO,
              texname='sq',
              antitexname='sq~',
              charge=2/3,
              GhostNumber=0,
              LeptonNumber=0)

sq__tilde__ = sq.anti()

dq = Particle(pdg_code=9000006,
              name='dq',
              antiname='dq~',
              spin=1,
              color=1,
              mass=Param.MDQ,
              width=Param.WDQ,
              texname='dq',
              antitexname='dq~',
              charge=1/3,
              GhostNumber=0,
              LeptonNumber=0)

dq__tilde__ = dq.anti()
