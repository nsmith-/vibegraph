#!/bin/bash
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
cd "${MG7_BENCH_ROOT:?set MG7_BENCH_ROOT to the work directory}"
source "${MG7_VENV:-../venv}/bin/activate"
mkdir -p gen
while IFS='|' read -r key proc; do
  for fmt in standalone standalone_fortran; do
    tag=$([ $fmt = standalone ] && echo cpp || echo f)
    d=gen/${key}_$tag
    [ -d $d ] && continue
    printf "import model sm\ngenerate %s\noutput %s %s\n" "$proc" $fmt $d > gen/${key}_$tag.mg
    s=$(date +%s)
    python "${MG7_DIR:-../madgraph7}/bin/madgraph" gen/${key}_$tag.mg > gen/${key}_$tag.log 2>&1
    echo "$key $tag rc=$? $(( $(date +%s)-s ))s $(ls -d $d/SubProcesses/P* 2>/dev/null | wc -l) subprocs"
  done
done < "$HERE/procs.txt"
echo DONE
