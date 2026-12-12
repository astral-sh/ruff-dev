# Four-thread Django on aa767877

The only nonmatching check in bundled.audit was Django at f608b2407eb85b6874ba1b80c7fd4967bfef8164, CPython 3.12.14, four threads, 909 checked files. The patch does not run above 64 files. All checked path multisets, statuses and native stderr matched. The diagnostic counts, locations and kinds matched. The initial native and traced baseline rendered stdout digest 0adaf3db… . The candidate's native digest 1d34fb68… also occurs in the unmodified one-thread audit. Its traced digest 5452745f… also occurs in native four-thread runs of main. Hashes are SHA-256 of entire output without filtering. Exact changes appear in django-exception-*.diff.

Run from the frozen Django checkout.

```sh
for i in $(seq 1 32); do
    TY_MAX_PARALLELISM=4 RAYON_NUM_THREADS=4 /tmp/base check --python .venv django | sha256sum
done
```

The logs bundled-exception-* compare these reruns against all four-thread hashes, stopping if all are observed.

The minimal two-file fixtures cover the same two cycles as the Django evidence for PR #106. Run bash mini.sh in cases-exception. These compare unmodified and patched ty with unchanged inputs in both orders and with one worker for deterministic execution. The same source yields different displayed types when only the command-line order changes.

- related_lookups.py lines 75 and 84 use an inherited attribute. A narrowed reassignment constructs a list from the same attribute, so the inferred element type depends on itself. The presence of the inherited Unknown in the cycle depends on when the consumer requests that attribute.
- query.py lines 996 and 2255 assign to select. Inference of select and values_select is mutually recursive. A consumer accessing values_select early changes whether Unknown or Divergent appears in the inferred tuple entries. One follow-up note also changes.

Both four-thread candidate output hashes were also obtained byte-for-byte in native four-thread runs of main. See bundled-exception-retry replay 15 and bundled-exception-log replay 2. Both builds gave identical output on each of the four minimal fixture runs.
