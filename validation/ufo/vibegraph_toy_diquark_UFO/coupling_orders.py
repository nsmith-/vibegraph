"""One coupling order: every vertex of a chain's core and decays is at MadGraph's
lowest order, so no process line needs a bound.
"""

from object_library import all_orders, CouplingOrder

QED = CouplingOrder(name='QED',
                    expansion_order=99,
                    hierarchy=1)
