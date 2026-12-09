"""Measure get_betaz's error, and its response to a one-ulp change in its input.

Each input line is x1 x2 ebi(0) ebi(3) ebo(0) ebo(3) beta beta1 fix fix1,
printed to 17 significant digits, which round-trips every double exactly:
beta is get_betaz on (ebi, ebo), beta1 the same with ebi(0) one ulp higher, and
fix, fix1 the same two for proposed_betaz. The boost's rapidity is
atanh(beta)."""
import sys
from decimal import Decimal, getcontext

getcontext().prec = 60


# The beam mass write_leshouche gives both beams: the double nearest 0.938.
M = Decimal(0.938)


def exact(e0, e3, o0, o3):
    """The boost get_betaz is asked for, to 60 digits: the beam's energy in
    either frame as the driver computed it (ebi(0), ebo(0)), and the momentum
    each energy implies at mass M, not the rounded ebi(3) and ebo(3)."""
    e0, o0 = Decimal(float(e0)), Decimal(float(o0))
    p, q = (e0 * e0 - M * M).sqrt(), (o0 * o0 - M * M).sqrt()
    return (p * o0 - q * e0) / (e0 * o0 - p * q)


def atanh(b):
    return (((1 + b) / (1 - b)).ln()) / 2


def quantiles(v):
    v = sorted(v)
    q = lambda p: v[min(len(v) - 1, int(p * (len(v) - 1)))]
    return "50% {:.1e}  90% {:.1e}  99% {:.1e}  max {:.1e}".format(q(.5), q(.9), q(.99), v[-1])


error, response, fix_error, fix_response = [], [], [], []
worst = (0.0, None)
for line in open(sys.argv[1]):
    f = line.split()
    x1, x2 = float(f[0]), float(f[1])
    y_exact = atanh(exact(*f[2:6]))
    y = atanh(Decimal(float(f[6])))
    y1 = atanh(Decimal(float(f[7])))
    d = abs(float(y - y_exact))
    error.append(d)
    response.append(abs(float(y1 - y)))
    yf = atanh(Decimal(float(f[8])))
    fix_error.append(abs(float(yf - y_exact)))
    fix_response.append(abs(float(atanh(Decimal(float(f[9]))) - yf)))
    if d > worst[0]:
        worst = (d, (x1, x2, float(y_exact)))

print(f"points: {len(error)} (x1, x2 on a log grid in [1e-3, 0.9]; proton beams of 6500 GeV)")
print(f"get_betaz's own error, in the boost's rapidity:      {quantiles(error)}")
x1, x2, y = worst[1]
print(f"  largest at x1 = {x1:.4g}, x2 = {x2:.4g} (boost rapidity {y:+.3f})")
print(f"its response to ebi(0) one ulp higher, in rapidity:  {quantiles(response)}")
print(f"proposed_betaz's error, in the boost's rapidity:    {quantiles(fix_error)}")
print(f"its response to ebi(0) one ulp higher, in rapidity:  {quantiles(fix_response)}")
print("expected for a well-conditioned boost: both about 1e-16 (one ulp of the rapidity)")
