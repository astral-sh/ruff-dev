set -eu
sha256sum /tmp/vg.deb
dpkg-deb -x /tmp/vg.deb /tmp/vg
gcc -nostdlib -static probe.s -o probe
export VALGRIND_LIB=/tmp/vg/usr/libexec/valgrind
vg=/tmp/vg/usr/bin/valgrind
"$vg" --version
cg () {
 "$vg" --tool=cachegrind --cache-sim=no --branch-sim=no --log-file=/tmp/cg.log --cachegrind-out-file=/tmp/cg "$@"
}
cg ./probe
grep '^summary: 2000004$' /tmp/cg
cd proj/fastapi
for t in 4 1; do
 export TY_MAX_PARALLELISM=$t RAYON_NUM_THREADS=$t
 for n in base cand cand base; do
  status=0
  cg ../../$n check --python .venv fastapi >/tmp/cgo 2>/tmp/cge || status=$?
  test $status = 1
  cmp /tmp/cgo ../../diagnostics
  test ! -s /tmp/cge
  echo $t $n $(grep '^summary:' /tmp/cg)
 done
done
