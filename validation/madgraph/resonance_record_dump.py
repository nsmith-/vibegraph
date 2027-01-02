#!/usr/bin/env python3
"""Record what MadEvent's `addmothers` is given and what it writes, per event.

`instrument DIR` patches the `SubProcesses/addmothers.f` of one generated process
directory (never the pinned tree): each call appends the integration
configuration, its propagators with their `OnBW` flags and daughters, every
leg's momentum and colour lines, and the colour lines `addmothers` has settled
on for each propagator, to a file per process under `$VG_RECORD_DUMP`.

`extract OUT ROW...` reads those dumps, one `name|lines|param_card|dump dir` per
ROW, and keeps PER_PATTERN events of each distinct pattern of configuration,
flagged propagators and colour lines, counting how often each came up.
"""

import glob
import json
import sys

PER_PATTERN = 2

CALL = "        if (is_LC) call check_pure_internal_flow(icolalt,jpart, maxcolor)\n"
DUMP_CALL = """        call vg_record_dump(lconfig,numproc,is_LC,ns,icolalt,jpart,
     $       OnBW,iforest(1,-max_branch,lconfig),sprop,tprid,pb)
"""
DUMP = """
      subroutine vg_record_dump(lc,np,is_lc,ns,ic,jp,onbw,fo,sp,tp,pb)
      implicit none
      include 'genps.inc'
      include 'nexternal.inc'
      include 'maxamps.inc'
      include 'cluster.inc'
      integer lc,np,ns,i,j
      logical is_lc
      integer ic(2,-nexternal+2:2*nexternal-3)
      integer jp(7,-nexternal+3:2*nexternal-3)
      logical onbw(-nexternal:0)
      integer fo(2,-max_branch:-1)
      integer sp(maxsproc,-max_branch:-1,lmaxconfigs)
      integer tp(-max_branch:-1,lmaxconfigs)
      double precision pb(0:4,-nexternal+3:2*nexternal-3)
      character*200 d
      character*12 c
      logical first
      data first/.true./
      save first
      if(first)then
        call get_environment_variable('VG_RECORD_DUMP',d)
        write(c,'(i12)') getpid()
        open(unit=97,file=trim(d)//'/'//trim(adjustl(c)),
     $    position='append')
        first=.false.
      endif
      write(97,*) lc,np,is_lc,ns,nexternal
      do i=-nexternal+3,-1
        write(97,*) fo(1,i),fo(2,i),sp(np,i,lc),tp(i,lc),onbw(i),
     $    jp(6,i),ic(1,i),ic(2,i)
      enddo
      do i=1,nexternal
        write(97,*) jp(1,i),ic(1,i),ic(2,i),(pb(j,i),j=0,3)
      enddo
      flush(97)
      end
"""


def instrument(procdir):
    path = procdir + "/SubProcesses/addmothers.f"
    text = open(path).read()
    if "vg_record_dump" in text:
        return
    assert text.count(CALL) == 1, "addmothers.f is not the source this patch was written for"
    open(path, "w").write(text.replace(CALL, CALL + DUMP_CALL) + DUMP)


def read(dump_dir):
    """Every dumped event, its masks over external legs with leg 1 at bit 0."""
    for path in sorted(glob.glob(dump_dir + "/*")):
        tokens = iter(open(path).read().split())
        while True:
            try:
                config = int(next(tokens))
            except StopIteration:
                break
            next(tokens)
            leading = next(tokens) == "T"
            ns, n_ext = int(next(tokens)), int(next(tokens))
            props = {}
            for i in range(-n_ext + 3, 0):
                v = [next(tokens) for _ in range(8)]
                props[i] = v
            legs = []
            for _ in range(n_ext):
                v = [next(tokens) for _ in range(7)]
                legs.append((int(v[0]), [int(v[1]), int(v[2])], [float(x) for x in v[3:]]))
            mask = {i + 1: 1 << i for i in range(n_ext)}
            lines, exchanged = [], []
            for i in range(-1, -n_ext + 2, -1):
                d1, d2, sprop, tprid, on, status, c1, c2 = props[i]
                mask[i] = mask[int(d1)] | mask[int(d2)]
                if -i <= ns:
                    lines.append(
                        {
                            "legs": mask[i],
                            "pdg": int(sprop),
                            "written": status == "2",
                            "color": [int(c1), int(c2)],
                        }
                    )
                elif int(tprid) != 0:
                    # Named by the side of leg 1, whichever beam the chain starts at.
                    side = mask[i] if mask[i] & 1 else mask[i] ^ ((1 << n_ext) - 1)
                    exchanged.append({"legs": side, "pdg": int(tprid)})
            yield {
                "config": config,
                "leading": leading,
                "pdg": [leg[0] for leg in legs],
                "colors": [leg[1] for leg in legs],
                "momenta": [leg[2] for leg in legs],
                "lines": lines,
                "exchanged": exchanged,
            }


def extract(out, rows):
    result = {"rows": []}
    for row in rows:
        name, lines, param_card, dump_dir = row.split("|")
        patterns = {}
        for event in read(dump_dir):
            key = json.dumps([event[k] for k in ("config", "leading", "colors", "lines")])
            patterns.setdefault(key, [0, []])
            patterns[key][0] += 1
            if len(patterns[key][1]) < PER_PATTERN:
                patterns[key][1].append(event)
        kept = []
        for _, (count, events) in sorted(patterns.items()):
            shared = {k: v for k, v in events[0].items() if k != "momenta"}
            kept.append({**shared, "count": count, "momenta": [e["momenta"] for e in events]})
        total = sum(p["count"] for p in kept)
        print("%s: %d events, %d patterns" % (name, total, len(kept)))
        assert total > 0
        result["rows"].append(
            {"name": name, "lines": lines, "param_card": param_card, "events": total, "patterns": kept}
        )
    with open(out, "w") as f:
        json.dump(result, f, separators=(",", ":"))
        f.write("\n")


if __name__ == "__main__":
    if sys.argv[1] == "instrument":
        instrument(sys.argv[2])
    else:
        extract(sys.argv[2], sys.argv[3:])
