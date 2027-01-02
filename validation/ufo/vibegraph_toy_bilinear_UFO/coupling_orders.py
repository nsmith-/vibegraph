"""`QED` for the plain couplings and one order per structure, all with hierarchy 1.

MadGraph creates one interaction per distinct coupling-order tuple, so each structure
reaches the generated matrix element as a diagram with an `AMP()` of its own.
"""

from object_library import all_orders, CouplingOrder

QED = CouplingOrder(name='QED',
                    expansion_order=99,
                    hierarchy=1)

NPA = CouplingOrder(name='NPA',
                    expansion_order=99,
                    hierarchy=1)

NPB = CouplingOrder(name='NPB',
                    expansion_order=99,
                    hierarchy=1)

NPC = CouplingOrder(name='NPC',
                    expansion_order=99,
                    hierarchy=1)

NPD = CouplingOrder(name='NPD',
                    expansion_order=99,
                    hierarchy=1)

NPE = CouplingOrder(name='NPE',
                    expansion_order=99,
                    hierarchy=1)

NPF = CouplingOrder(name='NPF',
                    expansion_order=99,
                    hierarchy=1)

NPG = CouplingOrder(name='NPG',
                    expansion_order=99,
                    hierarchy=1)

NPM = CouplingOrder(name='NPM',
                    expansion_order=99,
                    hierarchy=1)

NPN = CouplingOrder(name='NPN',
                    expansion_order=99,
                    hierarchy=1)

NPO = CouplingOrder(name='NPO',
                    expansion_order=99,
                    hierarchy=1)

NPQ = CouplingOrder(name='NPQ',
                    expansion_order=99,
                    hierarchy=1)

NPH = CouplingOrder(name='NPH',
                    expansion_order=99,
                    hierarchy=1)

NPJ = CouplingOrder(name='NPJ',
                    expansion_order=99,
                    hierarchy=1)

NPK = CouplingOrder(name='NPK',
                    expansion_order=99,
                    hierarchy=1)

NPL = CouplingOrder(name='NPL',
                    expansion_order=99,
                    hierarchy=1)
