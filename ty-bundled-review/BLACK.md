# Longer independent Black replay

The initial ten-pair Black screen at four threads showed a 17.18% slowdown. The following two fresh batches use the same frozen input, runner, binaries, flags, warmup and alternating paired order. The patched binary named replay is a symlink to bundled. Both thread counts matched on all 43 files, full stdout and stderr and status. Host contention is substantial.

|Threads|Batch|Pairs|Base ms|Patch ms|Reduction|MAD pp|95% interval|Peak RSS KiB, base → patch|Change KiB (%)|
|---:|---:|---:|---:|---:|---:|---:|---|---|---|
|4|1|128|487.26|501.13|-0.86%|14.41|[-6.83, +4.38]|106278 → 105976|-302 (-0.28%)|
|4|2|128|452.64|478.02|-1.54%|9.36|[-5.12, -0.13]|106278 → 105892|-386 (-0.36%)|
|1|1|24|1099.39|1149.60|-7.00%|20.66|[-22.23, +10.92]|99416 → 99496|+80 (+0.08%)|
|1|2|24|987.68|1109.57|-2.41%|26.20|[-33.15, +8.64]|99356 → 99446|+90 (+0.09%)|

Black wall-time scores are -1.54% at four threads and -7.00% at one thread. The one-thread path bypasses the change. Four-thread Cachegrind instruction reductions were +0.006% and -0.146% (ABBA).

Extract [the supplement](black.tgz) and [initial evidence](raw.tgz) to /tmp/bi. Follow the [instructions](README.md) through building both executables, then run `bash black`. The timing columns are medians. The reduction is computed from the median paired ratio and its interval uses a paired block bootstrap. [Detailed summary](replay.summary) also includes CPU time and context switches. This replay is independent of the patch author's measurements and covers one project.

