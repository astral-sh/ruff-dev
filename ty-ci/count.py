"""Run from the source checkout after timing. Requires a clean patched worktree."""
import collections, hashlib, json, os, pathlib, subprocess, tempfile
root = pathlib.Path.cwd()
out = root.parent / 'proof'
p = root / "crates/ty_python_semantic/src/types/call/bind.rs"
original = p.read_text()
s = original.replace("        if found_match && !should_retry_after_provisional_arity {", """        if found_match && !should_retry_after_provisional_arity {
            for (_, pending) in &rejected {
                match pending {
                    PendingRejection::Inference => eprintln!("COUNT recovery 1"),
                    PendingRejection::Arguments(progress) => eprintln!("COUNT prefix {}", call_arguments.len() - progress.next),
                }
            }""", 1)
s = s.replace("                return (mode == Validate::PauseOnRejection).then_some(argument_index);", """                if mode == Validate::StopOnRejection {
                    eprintln!("COUNT after {}", self.arguments.len() - argument_index);
                }
                return (mode == Validate::PauseOnRejection).then_some(argument_index);""")
s = s.replace("        for (index, pending) in rejected {", """        for (index, pending) in rejected {
            match &pending {
                PendingRejection::Inference => eprintln!("COUNT needed 1"),
                PendingRejection::Arguments(progress) => eprintln!("COUNT resumed {}", call_arguments.len() - progress.next),
            }""")
assert s.count("COUNT ") == 5
try:
    p.write_text(s)
    subprocess.run(["cargo","+1.98.0","--config",os.path.expanduser("~/.cargo/config.toml"),
                    "build","--offline","--locked","--release","-p","ty"],check=True,
                   env=dict(os.environ, CARGO_INCREMENTAL='0', CARGO_PROFILE_RELEASE_LTO="off"))
finally:
    p.write_text(original)
with tempfile.TemporaryFile() as events:
    result = subprocess.run([root / "target/release/ty", "check", "--python", ".venv", "numpy"],
                      env=dict(os.environ, TY_MAX_PARALLELISM="1", RAYON_NUM_THREADS="1"),
                      cwd='/workspace/proj/numpy', stdout=subprocess.PIPE, stderr=events)
    baseline = json.loads((out/"t1b0").read_text().splitlines()[0])[2]
    assert [result.returncode, hashlib.sha256(result.stdout).hexdigest()] == baseline[2:4]
    counts = collections.Counter()
    total = collections.Counter()
    other = hashlib.sha256()
    events.seek(0)
    for line in events:
        if line.startswith(b"COUNT "):
            _, key, n = line.decode().split()
            counts[key] += 1
            total[key] += int(n)
        else:
            other.update(line)
    assert other.hexdigest() == baseline[4]
    print(json.dumps(dict(events=counts, work=total)))
