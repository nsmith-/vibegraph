"""The error of the shift between two normalisations of the same channels."""
import unittest

import numpy as np

import fxfx_channel_shift as shift
import fxfx_born  # noqa: E402  (fxfx_channel_shift adds its directory to the path)

INTEGRAL = np.array([5.0, 20.0, 40.0, 8.0])
NEGATIVE = (0.1, 0.25, 0.3, 0.4)
#: Accepted over tried. The error on the number tried carries 1 - EFFICIENCY.
EFFICIENCY = 0.01


def toy(rng, accept, quoted_error):
    """One sample: what `shift_influences` reads, with a tail of overflow factors."""
    pieces, quoted, event = {}, {}, {}
    for c, integral in enumerate(INTEGRAL):
        n = int(300 * integral)
        tried = n + rng.negative_binomial(n, EFFICIENCY)
        f = np.where(rng.random(n) < 0.05, 2 + rng.exponential(1.0, n), 1.0)
        sign = np.where(rng.random(n) < NEGATIVE[c], -1.0, 1.0)
        h = np.zeros((n, accept.shape[1] + 1))
        h[np.arange(n), (rng.random(n)[:, None] > np.cumsum(accept[c])).sum(1)] = sign
        pieces[c] = (f, sign, h[:, :-1])
        error = quoted_error * integral
        quoted[c] = (integral + (rng.normal(0, error) if error else 0.0), error)
        event[c] = (integral / (EFFICIENCY * 1.1) * f.sum() / tried, 0.0)
    return pieces, quoted, event


class ShiftError(unittest.TestCase):
    def spread_over_error(self, kind, quoted_error, samples=600, sigma=40.0):
        """Mean over the directions of a shape of the samples' variance over the quoted one."""
        rng = np.random.default_rng(3)
        accept = rng.dirichlet(np.ones(4) * 3, len(INTEGRAL)) * 0.7
        shifts, cov = [], 0.0
        for _ in range(samples):
            pieces, quoted, event = toy(rng, accept, quoted_error)
            y = []
            for integral in (quoted, event):
                scale = {c: integral[c][0] / p[0].sum() for c, p in pieces.items()}
                y.append(sigma * sum(scale[c] * (f @ h) for c, (f, _, h) in pieces.items())
                         / sum(scale[c] * (f @ s) for c, (f, s, _) in pieces.items()))
            s = [v / v.sum() for v in y]
            j = [(np.eye(4) - a[:, None]) / v.sum() for a, v in zip(s, y)]
            x = shift.shift_influences(pieces, quoted, event, sigma)[kind]
            z = x[:, 1] @ j[1].T - x[:, 0] @ j[0].T
            cov = cov + z.T @ z / samples
            shifts.append(s[1] - s[0])
        v = np.cov(np.array(shifts)[:, :-1].T)
        return np.trace(np.linalg.solve(cov[:-1, :-1], v)) / 3

    def test_events_and_points_tried(self):
        # About 0.9 to 1: a channel's own noise enters the square of its total.
        self.assertAlmostEqual(self.spread_over_error("fixed", 0.0), 0.95, delta=0.15)

    def test_quoted_integrals(self):
        self.assertAlmostEqual(self.spread_over_error("full", 0.04), 0.95, delta=0.15)
        self.assertGreater(self.spread_over_error("fixed", 0.04), 1.5)


class BornClass(unittest.TestCase):
    """The class of a Born process is read off MadGraph's directory name."""

    def test_directory_names(self):
        for name, want in {
            "P0_uux_emep_no_bt": ("0", ""),
            "P1_gux_emepux_no_bt": ("1", "qg"),
            "P1_dxd_emepg_no_bt": ("1", "qqbar"),
            "P2_dxg_dxemepg_no_bt": ("2", "qg"),
            "P2_gg_emddxep_no_bt": ("2", "gg"),
            "P2_uxu_emepgg_no_bt": ("2", "qqbar > gg"),
            "P2_ddx_ddxemep_no_bt": ("2", "4 quarks, same"),
            "P2_ddx_emssxep_no_bt": ("2", "4 quarks, different"),
            "P2_uxdx_uxdxemep_no_bt": ("2", "4 quarks, different"),
        }.items():
            self.assertEqual(fxfx_born.born_class(name), want, name)


if __name__ == "__main__":
    unittest.main()
