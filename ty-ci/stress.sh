set -eu
cd /tmp
mkdir -p stress
python3 generate.py >stress/test.py
python3 dense.py >stress/alternatives.py
sha256sum base focus stress/*.py
cd stress
for t in 1 4;do
 for b in base focus;do
  export TY_MAX_PARALLELISM=$t RAYON_NUM_THREADS=$t
  (/tmp/$b check --python-version 3.13 -vv > /dev/null 2>$b$t.log || true)
  sed -n "s/^.*DEBUG Checking file '\(.*\)'$/\1/p" $b$t.log|sort >$b$t.paths
  status=0
  /tmp/$b check --python-version 3.13 >$b$t.out 2>$b$t.err || status=$?
  echo $b $t exit=$status reveals=$(grep -c 'Revealed type' $b$t.out)
  test "$status" -eq 1
  cat $b$t.paths
  sha256sum $b$t.out $b$t.err
 done
 cmp base$t.paths focus$t.paths
 cmp base$t.out focus$t.out
 cmp base$t.err focus$t.err
done
