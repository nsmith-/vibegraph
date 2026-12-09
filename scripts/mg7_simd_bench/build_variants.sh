#!/bin/bash
# build_variants.sh <key> : builds every C++ and Fortran variant of gen/<key>_{cpp,f}
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=${MG7_BENCH_ROOT:?set MG7_BENCH_ROOT to the work directory}
key=$1
B=$ROOT/build/$key; mkdir -p $B
log=$B/build.log; : > $log
# C++ variants: name BACKEND FPTYPE EXTRA_OPTFLAGS
cpp_variants=(
  "scalar_d scalar d -"
  "simd128_d simd_128 d -"
  "simd256_d simd_256 d -"
  "avx512y_d avx512y d -"
  "simd512_d simd_512 d -"
  "scalar_m scalar m -"
  "simd256_m simd_256 m -"
  "simd512_m simd_512 m -"
  "scalarfma_d scalar d -O3 -mavx2 -mfma"
)
[ -d $B/cpp ] || cp -r $ROOT/gen/${key}_cpp $B/cpp; [ -d $B/cppfma ] || cp -r $ROOT/gen/${key}_cpp $B/cppfma
for v in "${cpp_variants[@]}"; do
  read -r name be fp extra <<< "$v"
  tree=$B/cpp; [ "$name" = scalarfma_d ] && tree=$B/cppfma
  P=$(ls -d $tree/SubProcesses/P*/ | head -1)
  s=$(date +%s)
  if [ "$extra" = "-" ]; then
    (cd $P && make -j4 BACKEND=$be FPTYPE=$fp) >> $log 2>&1
  else
    (cd $P && make -j4 BACKEND=$be FPTYPE=$fp OPTFLAGS="$extra") >> $log 2>&1
  fi
  rc=$?
  cp $P/check_sa.exe $P/check_sa.$name.exe && ln -sf $P/check_sa.$name.exe $B/cpp_$name.exe
  # the exe finds its libs through rpath into its own tree, so keep tree per lib name
  echo "cpp $name rc=$rc $(( $(date +%s)-s ))s" | tee -a $log
done
# Fortran variants
f_variants=(
  "fO0|"
  "fO1|-O"
  "fpaper|-O3 -ffast-math -fbounds-check"
  "fO3fm|-O3 -ffast-math"
  "fhsw|-O3 -ffast-math -march=haswell"
)
for v in "${f_variants[@]}"; do
  name=${v%%|*}; flags=${v#*|}
  T=$B/$name; rm -rf $T; cp -r $ROOT/gen/${key}_f $T
  find $T/Source -name '*.o' -delete; rm -f $T/lib/*.a $T/lib/*.so
  P=$(ls -d $T/SubProcesses/P*/ | head -1)
  python3 "$HERE/patch_check_sa.py" $P/check_sa.f >> $log 2>&1
  s=$(date +%s)
  (cd $P && make -j4 GLOBAL_FLAG="$flags" check) >> $log 2>&1
  rc=$?
  echo "f $name rc=$rc $(( $(date +%s)-s ))s" | tee -a $log
done
