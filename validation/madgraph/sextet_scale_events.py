#!/usr/bin/env python3
"""Pair the clustering dumps of one MadEvent run made twice, as MadGraph writes
it and with its first `setclscales` call handed the matrix element's momenta
(patches/first-call-unpermuted-momenta.patch), into a per-event scale reference.

Usage: sextet_scale_events.py STOCK.jsonl.gz CORRECTED.jsonl.gz OUT

Neither beam has a density and alpha_s has no part in the process, so the scale
does not reach the weight: both runs hold the same events in the same order. An
event of OUT is

  channel     the propagators of its integration channel, each [legs, |pdg|] with
              the legs a bit mask, beams first, of the side with the lower mask
  momenta     the legs [E, px, py, pz] the matrix element reads, beams first
  first_call  the leg of `momenta` MadGraph's first call clustered in each place
  stock       [mu_R, mu_F1, mu_F2] of the run as MadGraph writes it
  corrected   the same of the corrected run

  stale       whether the stock run's first call measured a pair as a resonance that
              the on-shell list of the same call does not hold: a flag an earlier
              point left set

PER_CLASS events (PER_STALE_CLASS with stale flags) are kept of each channel, permutation, staleness and whether the
two scales differ; `counts` holds how the whole sample divides.
"""

import gzip
import json
import math
import sys
from collections import Counter

PER_CLASS = 15
# The flags move the scale of one event in seventeen that has them.
PER_STALE_CLASS = 60


def dump(path):
    """The dump's header and its events' records."""
    with gzip.open(path, "rt") as handle:
        rows = [json.loads(line) for line in handle if line.strip()]
    return rows[0], [row["records"] for row in rows[1:]]


def channels(header, n_external):
    """Each channel's propagators, from the forests of its `configs.inc`."""
    lines = {(r[1], r[2]): r for r in header["directory"]["IFOR"]}

    def mask(config, leg):
        if leg > 0:
            return 1 << (leg - 1)
        _, _, _, a, b, *_ = lines[config, leg]
        return mask(config, a) | mask(config, b)

    out = {}
    for (config, index), row in lines.items():
        legs = mask(config, index)
        legs = min(legs, (1 << n_external) - 1 - legs)
        if legs.bit_count() > 1:
            out.setdefault(config, []).append([legs, abs(row[5]) or abs(row[8])])
    return {config: sorted(rows) for config, rows in out.items()}


def stale_flags(records):
    """Whether a pair was measured as a resonance the event's own list lacks."""
    own = set(next(r for r in records if r[0] == "BW")[3::2])
    return any(r[0] == "CAND" and r[11] == "FS_SUMDOT_BW" and r[9] not in own for r in records)


def read(records):
    """The channel, clustered legs and scales of an event's first call."""
    config = next(r[1] for r in records if r[0] == "SCL")
    legs = [r[3:7] for r in records if r[0] == "MOM" and r[1] == 1]
    mu_r, q2_1, q2_2 = next(r[1:4] for r in records if r[0] == "SCLOUT")
    return config, legs, [mu_r, math.sqrt(q2_1), math.sqrt(q2_2)]


def main(stock, corrected, out):
    kept, classes, counts = [], Counter(), Counter()
    header, first_run = dump(stock)
    _, second_run = dump(corrected)
    channel = channels(header, len(read(first_run[0])[1]))
    for first, second in zip(first_run, second_run, strict=True):
        config, clustered, stock_mu = read(first)
        own, legs, corrected_mu = read(second)
        if config != own:
            sys.exit("the two runs do not hold the same events")
        first_call = [legs.index(leg) for leg in clustered]
        moved = any(abs(a / b - 1) > 1e-9 for a, b in zip(stock_mu, corrected_mu))
        permuted = first_call != list(range(len(legs)))
        stale = stale_flags(first)
        counts["stale"] += stale
        counts["events"] += 1
        counts["permuted"] += permuted
        counts["moved"] += moved
        key = (config, tuple(first_call), moved, stale)
        classes[key] += 1
        if classes[key] <= (PER_STALE_CLASS if stale else PER_CLASS):
            kept.append(
                {
                    "channel": channel[config],
                    "momenta": legs,
                    "first_call": first_call,
                    "stock": stock_mu,
                    "corrected": corrected_mu,
                    "stale": stale,
                }
            )
    lines = ",\n".join(json.dumps(event) for event in kept)
    with open(out, "w") as handle:
        handle.write(f'{{"counts": {json.dumps(counts)},\n"events": [\n{lines}\n]}}\n')
    print(f"{dict(counts)}; kept {len(kept)} of {len(classes)} classes")


if __name__ == "__main__":
    main(*sys.argv[1:])
