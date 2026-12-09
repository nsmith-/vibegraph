#!/bin/bash
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
cd "${MG7_BENCH_ROOT:?set MG7_BENCH_ROOT to the work directory}"
source "${MG7_VENV:-../venv}/bin/activate"
while IFS='|' read -r key proc; do
  for spec in "standalone_fortran f_hr --hel_recycling=True" "standalone cpp_plain --hel_recycling=False"; do
    read -r fmt tag opt <<< "$spec"
    d=gen/${key}_$tag
    [ -d $d ] && continue
    printf "import model sm\ngenerate %s\noutput %s %s %s\n" "$proc" $fmt $d "$opt" > gen/${key}_$tag.mg
    s=$(date +%s)
    taskset -c 0 python "${MG7_DIR:-../madgraph7}/bin/madgraph" gen/${key}_$tag.mg > gen/${key}_$tag.log 2>&1
    echo "$key $tag rc=$? $(( $(date +%s)-s ))s $(ls $d/SubProcesses/P*/ 2>/dev/null | grep -c -i -E 'getamp|HelRecycling')"
  done
done < "$HERE/procs.txt"
echo DONE
