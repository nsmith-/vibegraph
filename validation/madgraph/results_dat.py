#!/usr/bin/env python3
"""The cross section of a finished MadEvent run, off the first line of its results.dat.

That line starts with the integral of the weight's modulus and its error, and has the
cross section itself in its tenth column (sum_html.py's write_results_dat). A run in
which the two differ by more than a quarter of the error is refused: its process has
negative weights, and nothing here reads a signed cross section. A smaller difference is
MadGraph's rounding, or a parton density that dips below zero.

Usage: python3 results_dat.py RESULTS    prints `<value> <err>`
"""

import math
import sys


class NoResult(Exception):
    """The file is absent, or its first line holds no cross section."""


class Refused(Exception):
    """The line holds numbers that are not a positive cross section."""


def read_sigma(path):
    """The cross section and its error at the top of the results.dat at `path`, or of a
    seed record (madevent_seeds.sh), whose line starts the same way."""
    try:
        with open(path) as f:
            fields = f.readline().split()
        modulus, err = (float(f.replace("D", "E")) for f in fields[:2])
        value = float(fields[9].replace("D", "E")) if len(fields) >= 10 else modulus
    except (OSError, ValueError) as e:
        raise NoResult("no cross section on the first line of %s: %s" % (path, e))
    if abs(modulus - value) > max(0.25 * err, 2.5e-5 * modulus):
        raise Refused("not one cross section on the first line of %s: sigma = %r, the integral of "
                      "the modulus = %r, +- %r; the process has negative weights"
                      % (path, value, modulus, err))
    if not (math.isfinite(value) and value > 0 and math.isfinite(err)):
        raise Refused("%s reports %r +- %r, not a positive finite cross section"
                      % (path, value, err))
    return value, err


if __name__ == "__main__":
    try:
        print("%.10g %.10g" % read_sigma(sys.argv[1]))
    except (NoResult, Refused) as e:
        sys.exit("!!! %s" % e)
