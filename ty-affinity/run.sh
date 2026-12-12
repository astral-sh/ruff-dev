set -e
while ! test -s cand; do sleep 2; done
sleep 2
sha256sum base cand 106.diff > hashes
for b in 1 2; do
 date -u; uptime; cat /sys/fs/cgroup/cpu.stat
 python bench.py $b > b$b
 sleep 3
done
date -u; uptime; cat /sys/fs/cgroup/cpu.stat
