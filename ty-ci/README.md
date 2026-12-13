# Avoiding dictionary key bindings in files without potential readers

This branch stores measurements for [the implementation](https://github.com/astral-sh/ruff-dev/commit/9d9685db8fac6994c349a011762878eb7943333d). The release builds use Rust 1.98.0 with LTO off. The patch applies to unmodified Ruff at `91da9cefa4ea5c9582a03ee75846139db9425e34`.

## Independent reproduction

Download [ind.tgz](ind.tgz) and unpack it in /tmp. The archive contains independent timings, RSS, output hashes, file checks, compiler, environment and scripts. Generate the patch in a clone of astral-sh/ruff-dev and confirm the hash.

```sh
git fetch origin charlie/ty-unused-dictionary-bindings
git diff --abbrev=10 91da9cefa4ea5c9582a03ee75846139db9425e34 9d9685db8fac6994c349a011762878eb7943333d >/tmp/phone.patch
sha256sum /tmp/phone.patch
# 18f865f12f6d4fe59e7a6ed7a2a40a6459df32102298c55b3be586ae6e647924
cd /tmp
echo "acd7c85f950e903b07166c8b67502337725950f62041d3b833378f36c852cca5  ind.tgz" | sha256sum -c -
tar xzf ind.tgz
```

Follow the instructions in `repro/README.md`. On the supplemental phonenumbers v9.0.45 check, both batches agree on a reduction of at least 15.33% at one thread and 13.00% at four. See [independent.csv](independent.csv) for variability, wall time and native peak memory.

