"""Tests for gen_kt_cluster_dumps.py's replay precondition (`reproduce`).

Run: python3 -m unittest discover -s validation/madgraph -p test_gen_kt_cluster_dumps.py
"""

import gzip
import io
import math
import os
import tempfile
import unittest
from argparse import Namespace
from contextlib import redirect_stderr, redirect_stdout
from decimal import Decimal

import gen_kt_cluster_dumps as kt

# One ee_to_ttx event as the bank prints it. The top's px is the value I-Z2's
# Linux replay printed one unit lower in its last digit.
EVENT = """<event>
4 1 +5.4866200e-01 0.5000000E+03 0.7546771E-02 0.9399810E-01
-11   -1    0    0    0    0  0.00000000000E+00  0.00000000000E+00  0.25000000000E+03  0.25000000000E+03  0.00000000000E+00 0.  1.
11   -1    0    0    0    0 -0.00000000000E+00 -0.00000000000E+00 -0.25000000000E+03  0.25000000000E+03  0.00000000000E+00 0. -1.
6    1    1    2  501    0 -0.72372879882E+02  0.54853907364E+02 -0.14818383006E+03  0.25000000000E+03  0.17300000000E+03 0. -1.
-6    1    1    2    0  501  0.72372879882E+02 -0.54853907364E+02  0.14818383006E+03  0.25000000000E+03  0.17300000000E+03 0.  1.
</event>
"""
TOP = 4  # the line of EVENT holding the top


def replace_line(text: str, index: int, old: str, new: str) -> str:
    lines = text.splitlines(keepends=True)
    assert old in lines[index], (old, lines[index])
    lines[index] = lines[index].replace(old, new, 1)
    return "".join(lines)


class CompareLine(unittest.TestCase):
    def test_identical_lines_are_zero_units_apart(self):
        line = EVENT.splitlines()[TOP]
        self.assertEqual(kt.compare_line(line, line), 0)

    def test_the_linux_replays_last_digit_is_one_unit(self):
        line = EVENT.splitlines()[TOP]
        moved = line.replace("-0.72372879882E+02", "-0.72372879881E+02")
        self.assertEqual(kt.compare_line(line, moved), 1)

    def test_the_unit_is_each_numbers_own_last_digit(self):
        # The header's weight is printed to 8 digits, the momenta to 11.
        line = EVENT.splitlines()[1]
        moved = line.replace("+5.4866200e-01", "+5.4866203e-01")
        self.assertEqual(kt.compare_line(line, moved), 3)

    def test_a_carry_into_the_exponent_counts_in_the_coarser_unit(self):
        # 99.999999995 printed one digit coarser is 100.00000000: half a unit of
        # the coarse print, five units of the fine one.
        d = kt.compare_line("x 0.99999999995E+02 y", "x 0.10000000000E+03 y")
        self.assertEqual(d, Decimal("0.5"))

    def test_fortran_d_exponents_compare_as_e(self):
        self.assertEqual(kt.compare_line("0.12345678D+01", "0.12345679D+01"), 1)

    def test_a_signed_zero_is_zero_whatever_its_padding(self):
        self.assertEqual(kt.compare_line("6 -0.00000000000E+00 1.", "6  0.00000000000E+00 1."), 0)
        self.assertEqual(kt.compare_line("6 -0.0000000000e+00 1.", "6 +0.0000000000e+00 1."), 0)

    def test_padding_cannot_merge_or_split_words(self):
        self.assertIsNone(kt.compare_line("<wgt id='1'> 0.1E+01", "<wgt id= '1'> 0.1E+01"))

    def test_an_integer_field_must_match(self):
        line = EVENT.splitlines()[TOP]
        self.assertIsNone(kt.compare_line(line, line.replace("501", "502", 1)))

    def test_a_plain_decimal_must_match(self):
        # The helicity column is printed without an exponent.
        line = EVENT.splitlines()[TOP]
        self.assertIsNone(kt.compare_line(line, line[:-3] + " 1."))

    def test_a_number_printed_to_other_precision_differs(self):
        self.assertIsNone(kt.compare_line("0.1234E+01", "0.12340E+01"))

    def test_a_number_missing_or_added_differs(self):
        self.assertIsNone(kt.compare_line("a 0.1E+01 b", "a 0.1E+01 0.1E+01 b"))

    def test_text_around_the_numbers_must_match(self):
        self.assertIsNone(kt.compare_line("<rscale>  1 0.95053448E+02</rscale>",
                                          "<rscale>  2 0.95053448E+02</rscale>"))


def fortran(v: float) -> str:
    """v as MadEvent prints a momentum: 0.ddddddddddd E+xx, eleven digits."""
    if v == 0:
        return "0.00000000000E+00"
    e = math.floor(math.log10(abs(v))) + 1
    m = round(abs(v) / 10.0 ** e * 1e11)
    if m >= 10 ** 11:
        e, m = e + 1, round(abs(v) / 10.0 ** (e + 1) * 1e11)
    return f"{'-' if v < 0 else ''}0.{m:011d}E{e:+03d}"


def boosted(text: str, y: float) -> str:
    """text with every particle of its events boosted along z by rapidity y,
    reprinted at the bank's precision."""
    out = []
    for line in text.splitlines(keepends=True):
        f = line.split()
        if len(f) == 13:
            pz, e = float(f[8]), float(f[9])
            f[8] = fortran(pz * math.cosh(y) + e * math.sinh(y))
            f[9] = fortran(e * math.cosh(y) + pz * math.sinh(y))
            line = " ".join(f) + "\n"
        out.append(line)
    return "".join(out)


class CompareEvents(unittest.TestCase):
    def test_the_same_text_is_the_same_run(self):
        ok, report = kt.compare_events(EVENT * 3, EVENT * 3)
        self.assertTrue(ok)
        self.assertIn("21 lines: 0 lines move", report[0])
        self.assertIn("none of 3 events boosted", "\n".join(report))

    def test_a_last_digit_move_passes_and_is_reported(self):
        moved = replace_line(EVENT, TOP, "-0.72372879882E+02", "-0.72372879881E+02")
        ok, report = kt.compare_events(EVENT * 2, EVENT + moved)
        self.assertTrue(ok)
        self.assertIn("14 lines: 1 lines move a printed digit, 0 differ in more than their "
                      "numbers; 0 lines fail", report[0])
        self.assertIn("line 11 (event 1, momentum): 1 units", "\n".join(report))

    # The event's largest energy, 0.25000000000E+03, is printed to 1e-8 GeV: a
    # transverse component, which no z-boost moves, may differ by 4e-8.
    def test_the_limit_is_four_units_of_the_events_largest_energy(self):
        at = replace_line(EVENT, TOP, "0.54853907364E+02", "0.54853907404E+02")
        ok, report = kt.compare_events(EVENT, at)
        self.assertTrue(ok, report)
        self.assertIn("4 units in that energy's last printed digit (limit 4)", "\n".join(report))

    def test_past_the_limit_fails(self):
        past = replace_line(EVENT, TOP, "0.54853907364E+02", "0.54853907405E+02")
        ok, report = kt.compare_events(EVENT, past)
        self.assertFalse(ok)
        self.assertIn("event line 4 differs by 4.1 units in the last printed digit of its "
                      "event's largest energy", report[0])

    def test_a_pure_z_boost_passes_and_its_rapidity_is_reported(self):
        ok, report = kt.compare_events(EVENT, boosted(EVENT, 3e-6))
        self.assertTrue(ok, report)
        text = "\n".join(report)
        self.assertIn("1 of 1 events boosted", text)
        self.assertIn("max 3.00e-06 (event 0; limit 1e-04)", text)

    def test_a_boost_past_the_limit_fails(self):
        ok, report = kt.compare_events(EVENT, boosted(EVENT, 2e-4))
        self.assertFalse(ok)
        self.assertIn("boosted by rapidity +2.00e-04 (limit 1e-04)", report[0])

    def test_a_transverse_change_of_1e_9_of_the_event_fails(self):
        # 2.5e-7 GeV is 1e-9 of the event's 250 GeV.
        moved = replace_line(EVENT, TOP, "0.54853907364E+02", "0.54853907614E+02")
        ok, report = kt.compare_events(EVENT, moved)
        self.assertFalse(ok)
        self.assertIn("1.00e-09 of that energy", report[0])

    def test_a_longitudinal_change_of_1e_9_that_is_not_a_boost_fails(self):
        # One particle's pz and E moved together, the rest not: no boost of the
        # whole event takes the bank there.
        moved = replace_line(EVENT, TOP, "-0.14818383006E+03  0.25000000000E+03",
                             "-0.14818382981E+03  0.25000000000E+03")
        ok, report = kt.compare_events(boosted(EVENT, 1e-6), boosted(moved, 1e-6))
        self.assertFalse(ok)
        self.assertIn("event line 4 differs by", report[0])

    def test_a_different_run_fails(self):
        other = replace_line(EVENT, TOP, "-0.72372879882E+02", "-0.81244210473E+02")
        self.assertFalse(kt.compare_events(EVENT, other)[0])

    def test_every_line_is_compared_past_the_first_failure(self):
        past = replace_line(EVENT, TOP, "0.54853907364E+02", "0.54853907369E+02")
        past = replace_line(past, TOP, "0.54853907369E+02", "0.54853907464E+02")
        later = replace_line(EVENT, TOP, "0.54853907364E+02", "0.54853908364E+02")
        other = replace_line(EVENT, TOP, "501", "502")
        ok, report = kt.compare_events(EVENT * 3, past + later + other)
        self.assertFalse(ok)
        text = "\n".join(report)
        self.assertIn("event line 4 differs by 10 units", report[0])
        self.assertIn("1 differ in more than their numbers; 3 lines fail", text)
        self.assertIn("line 11 (event 1, momentum): 1000 units", text)
        self.assertIn("line 18 differs in more than its numbers", text)

    def test_a_momentum_is_measured_against_its_events_largest_energy(self):
        # A near-zero px: its last-digit move is one unit of its own, and 1e-23
        # GeV is 4e-26 of the event's 250 GeV, not 1e-11 of the number itself.
        old = " 0.00000000000E+00  0.00000000000E+00  0.25"
        banked = replace_line(EVENT, 2, old, " 0.10000000000E-12  0.00000000000E+00  0.25")
        moved = replace_line(EVENT, 2, old, " 0.10000000001E-12  0.00000000000E+00  0.25")
        out = io.StringIO()
        ok, _ = kt.compare_events(banked, moved, out)
        self.assertTrue(ok)
        row = out.getvalue().splitlines()[1].split("\t")
        self.assertEqual(row[:4], ["2", "0", "momentum", "0"])
        self.assertEqual(row[6], "1")
        self.assertAlmostEqual(float(row[7]), 1e-23 / 250, delta=1e-28)

    def test_a_weight_is_measured_against_itself(self):
        moved = replace_line(EVENT, 1, "0.5000000E+03", "0.5000001E+03")
        out = io.StringIO()
        ok, _ = kt.compare_events(EVENT, moved, out)
        self.assertTrue(ok)
        row = out.getvalue().splitlines()[1].split("\t")
        self.assertEqual(row[2], "header")
        self.assertAlmostEqual(float(row[7]), 1e-4 / 500.0001, delta=1e-12)

    def test_a_weight_past_four_units_and_1e_10_fails(self):
        moved = replace_line(EVENT, 1, "0.5000000E+03", "0.5000005E+03")
        ok, report = kt.compare_events(EVENT, moved)
        self.assertFalse(ok)
        self.assertIn("event line 1 differs by 5 units in a last printed digit", report[0])

    def test_a_missing_event_fails(self):
        ok, report = kt.compare_events(EVENT * 3, EVENT * 2)
        self.assertFalse(ok)
        self.assertIn("3 banked events", report[0])


class Banner(unittest.TestCase):
    GIT = ["#*         VERSION 3.7.1                 2026-04-29         *",
           "#*         GIT v3.7.1                          HEAD         *",
           "#*                                                          *"]
    # What madgraph_interface.py writes for a checkout without git metadata.
    DEVELOPMENT = ["#*         VERSION 3.7.1                 2026-04-29         *",
                   "\033[1;31m#*%s*\033[1;0m" % (" " * 58),
                   "\033[1;31m#*          WARNING: UNKNOWN DEVELOPMENT VERSION.           *\033[1;0m",
                   "\033[1;31m#*            WARNING: DO NOT USE FOR PRODUCTION            *\033[1;0m",
                   "\033[1;31m#*%s*\033[1;0m" % (" " * 58),
                   "#*                                                          *"]
    # The same, for a checkout where git itself is missing.
    NO_GIT = ["#*         VERSION 3.7.1                 2026-04-29         *",
              "#*     UNKNOWN DEVELOPMENT VERSION. NOT FOR PRODUCTION      *",
              "#*                                                          *"]

    def test_the_checkout_line_is_normalised_away(self):
        want = kt.normalise_banner(self.GIT)
        self.assertEqual(kt.normalise_banner(self.DEVELOPMENT), want)
        self.assertEqual(kt.normalise_banner(self.NO_GIT), want)

    def test_the_version_line_is_kept(self):
        other = [self.GIT[0].replace("3.7.1", "3.7.2"), *self.GIT[1:]]
        self.assertNotEqual(kt.normalise_banner(other), kt.normalise_banner(self.GIT))


class Reproduce(unittest.TestCase):
    def run_reproduce(self, banked: str, replay: str, name: str = "",
                      host: str = "auto") -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for file_name, text in (("banked.lhe.gz", banked), ("replay.lhe.gz", replay)):
                path = os.path.join(d, file_name)
                with gzip.open(path, "wt") as f:
                    f.write(text)
                paths.append(path)
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), redirect_stderr(err):
                rc = kt.cmd_reproduce(Namespace(banked=paths[0], replay=paths[1],
                                                name=name, host=host))
        return rc, out.getvalue(), err.getvalue()

    def banner(self, lines: list[str]) -> str:
        return "<LesHouchesEvents>\n<header>\n" + "\n".join(lines) + "\n</header>\n"

    def test_a_linux_style_replay_is_accepted(self):
        moved = replace_line(EVENT, TOP, "-0.72372879882E+02", "-0.72372879881E+02")
        rc, out, err = self.run_reproduce(self.banner(Banner.GIT) + EVENT * 2,
                                          self.banner(Banner.DEVELOPMENT) + EVENT + moved)
        self.assertEqual(rc, 0, err)
        self.assertIn("line 11 (event 1, momentum): 1 units", out)
        self.assertIn("none of 2 events boosted", out)
        self.assertIn("0.1 units in that energy's last printed digit", out)
        self.assertIn("banner identical modulo run metadata", out)

    def test_a_different_run_is_refused(self):
        other = replace_line(EVENT, TOP, "501", "502")
        rc, _, err = self.run_reproduce(self.banner(Banner.GIT) + EVENT,
                                        self.banner(Banner.GIT) + other)
        self.assertEqual(rc, 1)
        self.assertIn("differs in more than its numbers", err)


class OffHostExclusion(Reproduce):
    def failing(self, name: str, host: str) -> tuple[int, str, str]:
        other = replace_line(EVENT, TOP, "501", "502")
        return self.run_reproduce(self.banner(Banner.GIT) + EVENT,
                                  self.banner(Banner.GIT) + other, name=name, host=host)

    def test_an_excluded_row_off_the_bank_host_is_reported_and_passes(self):
        rc, out, err = self.failing("pp_to_bb_qcd2", "off")
        self.assertEqual(rc, 0)
        self.assertIn("differs in more than its numbers", err)
        self.assertIn("excluded off the bank host: z-boosts up to 1.7e-3", out)

    def test_an_excluded_row_on_the_bank_host_is_gated(self):
        rc, out, _ = self.failing("pp_to_bb_qcd2", "bank")
        self.assertEqual(rc, 1)
        self.assertNotIn("excluded", out)

    def test_a_row_not_on_the_list_is_gated_off_the_bank_host(self):
        rc, _, _ = self.failing("pp_to_llj", "off")
        self.assertEqual(rc, 1)

    def test_the_list_is_the_three_rows_measured(self):
        self.assertEqual(set(kt.OFF_HOST_EXCLUDED),
                         {"bbx_to_ccx_emmm_qcd0", "uux_to_ccx_emmm_qcd0", "pp_to_bb_qcd2"})

    def test_the_bank_host_is_macos_arm64(self):
        self.assertEqual(kt.BANK_HOST, ("Darwin", "arm64"))


class Limit(unittest.TestCase):
    def test_the_limit_is_a_small_whole_number_of_units(self):
        self.assertIsInstance(kt.MAX_PRINT_ULPS, int)
        self.assertGreaterEqual(Decimal(kt.MAX_PRINT_ULPS), 1)

    def test_the_boost_limit_sits_above_the_worst_host_difference(self):
        # pp_to_llj, x86-64 Linux against the macOS arm64 bank: 5.73e-6.
        self.assertGreater(kt.MAX_BOOST_RAPIDITY, 10 * 5.73e-6)
        self.assertLess(kt.MAX_BOOST_RAPIDITY, 1e-2)


class FitRapidity(unittest.TestCase):
    def test_an_exact_boost_is_recovered(self):
        parts = [(30.0, 50.0), (-120.0, 130.0), (0.0, 91.2)]
        for y in (1e-9, 3e-6, 1e-3):
            cm1, sh = 2 * math.sinh(y / 2) ** 2, math.sinh(y)  # cosh(y) - 1, sinh(y)
            fit = [(pz, e, pz * cm1 + e * sh, e * cm1 + pz * sh) for pz, e in parts]
            self.assertAlmostEqual(kt.fit_rapidity(fit) / y, 1.0, places=9)

    def test_no_change_is_no_boost(self):
        self.assertEqual(kt.fit_rapidity([(30.0, 50.0, 0.0, 0.0)]), 0.0)


if __name__ == "__main__":
    unittest.main()
