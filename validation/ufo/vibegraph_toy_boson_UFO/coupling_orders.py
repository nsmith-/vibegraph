"""`QED` for the fermion couplings and one order per structure of the charged boson
vertices, so MadGraph banks an `AMP()` for each.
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
