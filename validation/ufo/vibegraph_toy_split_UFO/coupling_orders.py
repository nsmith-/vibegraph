"""The gauge couplings' order and one per interaction the two charge states write
differently, all with hierarchy 1.
"""

from object_library import all_orders, CouplingOrder

QED = CouplingOrder(name='QED',
                    expansion_order=99,
                    hierarchy=1)

NPD = CouplingOrder(name='NPD',
                    expansion_order=99,
                    hierarchy=1)

NPS = CouplingOrder(name='NPS',
                    expansion_order=99,
                    hierarchy=1)
