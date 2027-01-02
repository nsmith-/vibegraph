"""`QED` for the real couplings and one order per complex coefficient, all with
hierarchy 1.

MadGraph creates one interaction per distinct coupling-order tuple, so each term of a
charged vertex reaches the generated matrix element as a diagram with an `AMP()` of its
own rather than summed with the others.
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

NPD = CouplingOrder(name='NPD',
                    expansion_order=99,
                    hierarchy=1)

NPT = CouplingOrder(name='NPT',
                    expansion_order=99,
                    hierarchy=1)

NPV = CouplingOrder(name='NPV',
                    expansion_order=99,
                    hierarchy=1)
