"""The neutral vector's order and one for the charged scalar's couplings of each
chirality, so MadGraph banks an `AMP()` for each.
"""

from object_library import all_orders, CouplingOrder

QED = CouplingOrder(name='QED',
                    expansion_order=99,
                    hierarchy=1)

NPL = CouplingOrder(name='NPL',
                    expansion_order=99,
                    hierarchy=1)

NPR = CouplingOrder(name='NPR',
                    expansion_order=99,
                    hierarchy=1)
