#!/bin/bash
# build_extra.sh <key>: recycled Fortran (fhr*) and plain (non-recycled) C++ (plain*) variants
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=${MG7_BENCH_ROOT:?set MG7_BENCH_ROOT to the work directory}
key=$1; B=$ROOT/build/$key; log=$B/build_extra.log; : > $log
[ -d $B/cppplain ] || cp -r $ROOT/gen/${key}_cpp_plain $B/cppplain
P=$(ls -d $B/cppplain/SubProcesses/P*/ | head -1)
for v in "plainscalar_d scalar" "plainsimd256_d simd_256" "plainsimd512_d simd_512"; do
  read -r name be <<< "$v"
  (cd $P && make -j4 BACKEND=$be FPTYPE=d) >> $log 2>&1; rc=$?
  cp $P/check_sa.exe $P/check_sa.$name.exe && ln -sf $P/check_sa.$name.exe $B/cpp_$name.exe
  echo "cpp $name rc=$rc" | tee -a $log
done
for v in "fhrpaper|-O3 -ffast-math -fbounds-check" "fhrhsw|-O3 -ffast-math -march=haswell"; do
  name=${v%%|*}; flags=${v#*|}
  T=$B/$name; rm -rf $T; cp -r $ROOT/gen/${key}_f_hr $T
  find $T/Source -name '*.o' -delete; rm -f $T/lib/*.a $T/lib/*.so
  P=$(ls -d $T/SubProcesses/P*/ | head -1)
  find $P -name '*.o' -delete; rm -f $P/check
  python3 "$HERE/patch_check_sa.py" $P/check_sa.f >> $log 2>&1
  (cd $P && make -j4 GLOBAL_FLAG="$flags" check) >> $log 2>&1; rc=$?
  echo "f $name rc=$rc" | tee -a $log
done
