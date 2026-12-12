# Independent FastAPI comparison
AI-assisted replay of ty-ci-v1. One of 53 projects. No suite claim.
Bundled imports (ST) scored 4.01% and [await priority](https://github.com/astral-sh/ruff-dev/pull/106) (WA) scored 2.65% on FastAPI at four threads. Neither cleared 5% here. Scores at one thread were −3.41% and −1.24% respectively. The scheduler bypasses these changes at one thread. Median reductions use paired patch/base ratios and the score is the smaller of the two batch reductions.

|Policy|Batch|Threads|Pairs|Reduction (%)|MAD (pp)|Base peak (KiB)|Patch peak (KiB)|Peak Δ (KiB)|Peak Δ (%)|
|---|---|---|---|---|---|---|---|---|---|
|ST|1|4|108|4.58|4.55|103490.00|103938.00|448.00|0.43|
|WA|1|4|108|2.65|4.21|103708.00|104764.00|1056.00|1.02|
|ST|1|1|20|-3.41|6.37|97218.00|97334.00|116.00|0.12|
|WA|1|1|20|2.60|6.84|97280.00|97148.00|-132.00|-0.14|
|ST|2|4|108|4.01|3.07|103588.00|103874.00|286.00|0.28|
|WA|2|4|108|2.79|3.99|103554.00|104794.00|1240.00|1.20|
|ST|2|1|20|1.39|6.29|97240.00|97392.00|152.00|0.16|
|WA|2|1|20|-1.24|3.54|97186.00|97172.00|-14.00|-0.01|

Independent matched runs on Linux x86_64 Intel Xeon Platinum 8573C. CPU quota 4, affinity 0–3. No concurrent builds. VM steal 2.5–2.8% for the four-thread runs. All 54 checked paths matched from separate debug tracing. Exit, SHA-256 of complete stdout and stderr matched in each native run. Each patch passed 91 ty_project library tests (semantic dependency opt-level=0 for tests only). A and WA binaries reused after hash verification. ST built from the diff below. Unchanged allocator.

Native runs timed with perf_counter_ns across subprocess launch to wait4. Peak is the per-batch median of process peak RSS, as measured by wait4. No debug logging or counters in timed runs. Each variant warms up, then alternates AB/BA independently. The variant order reverses every two pairs and again in the second batch. Median extra percentage wall cost for WA vs ST by ratio of local paired ratios was 1.79% and 2.23%. Resampling four-iteration cycles gave descriptive 95% intervals [−0.61, 3.62] and [0.69, 3.85]. Order and runner effects limit comparisons.

Both variants replaced applications.py and param_functions.py in the first four. ST introduced encoders.py and _api.py, WA introduced _asgi.py and _runtime.py. The two largest files had only 10 shared module names out of 28 and 32 extracted by [#99](https://github.com/astral-sh/ruff-dev/pull/99). Its strict majority test leaves the order unchanged. ST can advance multiple importers of the same set. It consults the vendored archive index without decompressing modules.

## Reproduce

Save the files below under /workspace. Check out astral-sh/ruff aa767877ceec82cce3b8359929443b0496303934 under /workspace/base. Fetch fastapi/fastapi at the SHA in schedule/actual into /workspace/proj/fastapi. Use Python 3.12.14, uv, Rust 1.98.0, and Valgrind 3.24.0 for the optional counter. Match the package list in schedule/actual.

```sh
cd /workspace
python -c 'import json; print(*json.load(open("schedule/actual"))["packages"],sep=chr(10))' > pins.txt
(cd proj/fastapi && uv venv --python 3.12.14 .venv && uv pip install --no-deps --python .venv -r ../../pins.txt)
export CARGO_PROFILE_RELEASE_LTO=false
cd base
build() { cargo +1.98.0 build --release --locked -p ty && cp target/release/ty ../"$1"; }
build A
git apply ../aw106.diff
build WA
git apply -R ../aw106.diff
git apply ../schedule/change.diff
build ST
git apply -R ../schedule/change.diff
cd ..
echo 'exec valgrind --tool=cachegrind --cache-sim=no --branch-sim=no --cachegrind-out-file=/dev/null "$@"' >vg
taskset -c 0-3 bash schedule/run
python schedule/run.py WA ir
python cond/table.py schedule/b?
python schedule/contrast.py
```
Cachegrind counts are separate from wall scores. Verified 103 and 503 instructions for control binaries with 100 and 500 NOPs. Both variants checked at four threads AB and BA with complete outputs compared. WA counts were collected in an earlier run on this runner. No instruction win.

<details><summary>schedule/actual</summary>

```
{"name": "fastapi", "git": "db70c3c1a3369c2a0ae26ceb92239abaf305e17b", "cmd": ["check", "--python", ".venv", "fastapi"], "python": "Python 3.12.14 (main, Aug 25 2026, 14:00:49) [Clang 22.1.3 ]", "packages": ["annotated-doc==0.0.7", "annotated-types==0.8.0", "anyio==4.16.0", "-e file:///workspace/proj/fastapi", "idna==3.21", "opentelemetry-api==1.46.0", "pydantic==2.14.4", "pydantic-core==2.50.5", "starlette==1.10.0", "typing-extensions==4.16.0", "typing-inspection==0.4.5"]}
```

</details>

<details><summary>schedule/hashes</summary>

```
cf81fd718f8588549fe85f1f1d50336719b15a36094c146f7c95209ef28ee744  A
1ee65c4d99777cee01710eafc98843df807b217e84eaf3b429abd25c960ca7f5  WA
cf4924a25494a21fa1cc45f54b877f5630b463978068d0b31833617656cc72a5  ST
0ae4d999aea69da2f967c79cebb312f3c337e0d82ca6b291c69a58987c660445  schedule/change.diff
b1220a014eb48550070a18bcee4228b85632c9b4f218c5559198826930121c87  aw106.diff
```

</details>

<details><summary>schedule/run</summary>

```
set -eu
for x in ST WA;do python schedule/run.py $x verify >schedule/$x.check;done
for i in 1 2; do THREADS=4 python schedule/tri.py $i 108 >schedule/b$i;done
for i in 1 2; do THREADS=1 python schedule/tri.py $i 20 >>schedule/b$i;done
python schedule/run.py ST ir >schedule/ST.result
```

</details>

<details><summary>schedule/run.py</summary>

```
import sys,os,tempfile,hashlib,statistics,re,time,json,subprocess as sp,datetime
from pathlib import Path
M=statistics.median
cand,mode,*targets=sys.argv[1:]
P={j['name']:j for j in map(json.loads,open('schedule/actual'))}
def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def stat():return list(map(int,open('/proc/stat').readline().split()[1:9]))
def sha(b):return hashlib.sha256(b).hexdigest()
for project in targets or P:
 for thread in map(int, os.getenv("THREADS", "41")):
  env=dict(os.environ,TY_MAX_PARALLELISM=str(thread),RAYON_NUM_THREADS=str(thread))
  wd=Path('proj',project)
  def cmd(k):return [str(Path(k).resolve()),*P[project]['cmd']]
  def run(k):
   with tempfile.TemporaryFile() as out,tempfile.TemporaryFile() as err:
    argv=cmd(k)
    link=Path("/workspace/schedule/ty")
    link.unlink(missing_ok=True)
    os.link(argv[0],link)
    argv[0]=str(link)
    start=time.perf_counter_ns()
    p=sp.Popen(argv,env=env,cwd=wd,stdout=out,stderr=err)
    _,code,ru=os.wait4(p.pid,0)
    ms=(time.perf_counter_ns()-start)/1e6
    p.returncode=os.waitstatus_to_exitcode(code)
    out.seek(0);err.seek(0)
    return [ms,ru.ru_maxrss,ru.ru_nvcsw,ru.ru_nivcsw,(ru.ru_utime+ru.ru_stime)*1e3,p.returncode,sha(out.read()),sha(err.read())]
  bins=['A',cand]
  def emit(**kwargs):print(json.dumps(dict(candidate=cand,project=project,threads=thread,end=now(),**kwargs)),flush=True)
  if mode=='verify':
   infos=[]
   for k in bins:
    r=sp.run(cmd(k),cwd=wd,env={**env,'TY_LOG':'ty_python_semantic::types=debug'},capture_output=True)
    paths=sorted(x.decode() for x in re.findall(rb"Checking file '([^\n]+)'",r.stderr))
    infos.append([r.returncode,paths,sha(r.stdout)])
   a,b=map(run,bins)
   emit(a=a,b=b,files=infos[0][1],rss_delta=b[1]-a[1],rss_pct=100*(b[1]/a[1]-1),ok=infos[0]==infos[1] and bool(paths) and a[5:]==b[5:] and a[5] in (0,1))
  elif mode=='ir':
   if thread==1:continue
   expected=run('A')[5:]
   def ir(k):
    p=sp.run(['bash','/workspace/vg','--log-file=/workspace/schedule/cg.log',*cmd(k)],cwd=wd,env=env,capture_output=True)
    assert expected==[p.returncode,sha(p.stdout),sha(p.stderr)]
    return int(re.search(rb'I refs:\s*([\d,]+)',Path('schedule/cg.log').read_bytes()).group(1).replace(b',',b''))
   rows=[[ir('A'),ir(cand)],list(reversed([ir(cand),ir('A')]))]
   emit(rows=rows,reduction=[100*(1-b/a) for a,b in rows])
  else:
   warm=list(map(run,bins));before=stat()
   rows=[]
   for i in range(int(mode) if thread==4 else int(os.getenv("SERIAL","12"))):
    d=1 if i%2==0 else -1
    rows.append(list(map(run,bins[::d]))[::d])
   delta=[b-a for a,b in zip(before,stat())]
   ok=all(r[5:]==warm[0][5:] for pair in [warm,*rows] for r in pair)
   red=[100*(1-b[0]/a[0]) for a,b in rows]
   median=M(red)
   def by(idx):return [M(row[k][idx] for row in rows) for k in (0,1)]
   a,b=by(1)
   emit(ok=ok,red=median,mad=M(abs(x-median) for x in red),steal=100*delta[7]/sum(delta),ms=by(0),rss=[a,b],rss_delta=b-a,rss_pct=100*(b/a-1),nvcsw=by(2),cores=[M(row[k][4]/row[k][0] for row in rows) for k in (0,1)],warm=warm,rows=rows)
```

</details>

<details><summary>schedule/tri.py</summary>

```
import sys,os,tempfile,hashlib,statistics,re,time,json,subprocess as sp,datetime
from pathlib import Path
M=statistics.median
cand,mode,*targets=sys.argv[1:]
P={j['name']:j for j in map(json.loads,open('schedule/actual'))}
def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def stat():return list(map(int,open('/proc/stat').readline().split()[1:9]))
def sha(b):return hashlib.sha256(b).hexdigest()
for project in targets or P:
 for thread in map(int, os.getenv("THREADS", "41")):
  env=dict(os.environ,TY_MAX_PARALLELISM=str(thread),RAYON_NUM_THREADS=str(thread))
  wd=Path('proj',project)
  def cmd(k):return [str(Path(k).resolve()),*P[project]['cmd']]
  def run(k):
   with tempfile.TemporaryFile() as out,tempfile.TemporaryFile() as err:
    argv=cmd(k)
    link=Path("/workspace/schedule/ty")
    link.unlink(missing_ok=True)
    os.link(argv[0],link)
    argv[0]=str(link)
    start=time.perf_counter_ns()
    p=sp.Popen(argv,env=env,cwd=wd,stdout=out,stderr=err)
    _,code,ru=os.wait4(p.pid,0)
    ms=(time.perf_counter_ns()-start)/1e6
    p.returncode=os.waitstatus_to_exitcode(code)
    out.seek(0);err.seek(0)
    return [ms,ru.ru_maxrss,ru.ru_nvcsw,ru.ru_nivcsw,(ru.ru_utime+ru.ru_stime)*1e3,p.returncode,sha(out.read()),sha(err.read())]
  bins=['A',cand]
  def emit(**kwargs):print(json.dumps(dict(candidate=cand,project=project,threads=thread,end=now(),**kwargs)),flush=True)
  compare=['ST','WA']
  warms={c:[run('A'),run(c)] for c in compare}
  before=stat()
  data={c:[] for c in compare}
  n=int(mode)
  for i in range(n):
   d=1 if i%2==0 else -1
   candidates=compare if (i//2 + int(cand))%2 else compare[::-1]
   for c in candidates:
    data[c].append(list(map(run,['A',c][::d]))[::d])
  delta=[b-a for a,b in zip(before,stat())]
  for cand,rows in data.items():
   warm=warms[cand]
   ok=all(r[5:]==warm[0][5:] for pair in [warm,*rows] for r in pair)
   red=[100*(1-b[0]/a[0]) for a,b in rows]
   median=M(red)
   def by(idx):return [M(row[k][idx] for row in rows) for k in (0,1)]
   a,b=by(1)
   emit(ok=ok,red=median,mad=M(abs(x-median) for x in red),steal=100*delta[7]/sum(delta),ms=by(0),rss=[a,b],rss_delta=b-a,rss_pct=100*(b/a-1),nvcsw=by(2),cores=[M(row[k][4]/row[k][0] for row in rows) for k in (0,1)],warm=warm,rows=rows)
```

</details>

<details><summary>cond/table.py</summary>

```
import sys,json,csv,random,statistics as s
random.seed(30)
out=csv.writer(sys.stdout)
out.writerow("candidate project threads batch n median_reduction_pct mad_pp ci95lo ci95hi AB BA base_ms patch_ms base_KiB patch_KiB delta_KiB delta_pct base_cores patch_cores cpu_reduction_pct base_switch patch_switch steal_pct ok".split())
for fn in sys.argv[1:]:
 for r in map(json.loads,open(fn)):
  rows=r['rows']
  red=[100*(1-b[0]/a[0]) for a,b in rows]
  cpu=s.median(100*(1-b[4]/a[4]) for a,b in rows)
  blocks=list(zip(red[::2],red[1::2]))
  boot=sorted(s.median(x for block in random.choices(blocks,k=len(blocks)) for x in block) for _ in range(2000))
  out.writerow([r['candidate'],r['project'],r['threads'],fn,len(red),r['red'],r['mad'],boot[50],boot[-51],s.median(red[::2]),s.median(red[1::2]),*r['ms'],*r['rss'],r['rss_delta'],r['rss_pct'],*r['cores'],cpu,*r['nvcsw'],r['steal'],r['ok']])
```

</details>

<details><summary>schedule/contrast.py</summary>

```
import json,random,statistics as s
from math import log,expm1
random.seed(428)
for batch in (1,2):
 R={(x['candidate'],x['threads']):x['rows'] for x in map(json.loads,open('schedule/b'+str(batch)))}
 for thread in (4,1):
  for j,quantity in [(0,'wall'),(1,'RSS'),(4,'CPU')]:
   rp=R['WA',thread]
   mi=R['ST',thread]
   # Time-local contrasts between paired ratios. Cycle includes both candidate orders and both pair orders.
   obs=[log(rb[j]/ra[j])-log(mb[j]/ma[j]) for (ra,rb),(ma,mb) in zip(rp,mi)]
   blocks=[obs[i:i+4] for i in range(0,len(obs),4)]
   stat=lambda items:100*expm1(s.median(x for block in items for x in block))
   bs=sorted(stat(random.choices(blocks,k=len(blocks))) for _ in range(4000))
   print(batch,thread,quantity,'extra percent WA vs ST, 95% CI',stat(blocks),bs[100],bs[-101])
```

</details>

<details><summary>schedule/change.diff</summary>

```
diff --git a/crates/ty_project/src/lib.rs b/crates/ty_project/src/lib.rs
index 7d9dc80751..ee032f457b 100644
--- a/crates/ty_project/src/lib.rs
+++ b/crates/ty_project/src/lib.rs
@@ -1167,6 +1167,22 @@ impl<'a> ProjectFiles<'a> {
             std::cmp::Reverse(bytes)
         });
 
+        // Imports of names from the standard library can trigger cold binding
+        // queries even without a subsequent module member lookup. Start some
+        // of these importers alongside the largest file on small projects.
+        let workers = rayon::current_num_threads();
+        if files.len() > workers && files.len() <= 64 {
+            let window = files.len().min(4 * workers);
+            files[1..window].sort_by_cached_key(|&file| {
+                db.unwind_if_revision_cancelled();
+                if ruff_db::source::is_notebook(db, file) {
+                    return std::cmp::Reverse(0);
+                }
+                let text = ruff_db::source::source_text(db, file);
+                std::cmp::Reverse(bundled_import_count(text.as_str(), db.vendored()))
+            });
+        }
+
         rayon::iter::Either::Right(parallel::schedule_in_order(files))
     }
 
@@ -1286,6 +1302,28 @@ where
     }
 }
 
+/// Approximate how many bundled modules supply named imports. Only a scheduling hint:
+/// we inspect the import header without parsing or resolving names in the project.
+fn bundled_import_count(source: &str, fs: &ruff_db::vendored::VendoredFileSystem) -> usize {
+    use ruff_db::vendored::VendoredPath;
+
+    let header = &source[..source.floor_char_boundary(source.len().min(16 * 1024))];
+    let mut seen = FxHashSet::default();
+    header
+        .lines()
+        .take(128)
+        .filter_map(|line| line.strip_prefix("from ")?.split_once(" import "))
+        .filter(|&(module, _)| {
+            if module.starts_with('.') || !seen.insert(module) {
+                return false;
+            }
+            let path = format!("stdlib/{}", module.replace('.', "/"));
+            fs.exists(VendoredPath::new(&format!("{path}.pyi")))
+                || fs.exists(VendoredPath::new(&format!("{path}/__init__.pyi")))
+        })
+        .count()
+}
+
 #[cfg(test)]
 mod tests {
     use crate::check_file_impl;
@@ -1304,6 +1342,22 @@ mod tests {
     use ty_python_semantic::Db as _;
     use ty_python_semantic::types::check_types;
 
+    #[test]
+    fn bundled_imports_count_distinct_modules_in_header() {
+        let fs = ty_vendored::file_system();
+        let source = "from pathlib import Path
+from pathlib import PurePath
+from collections.abc import (
+    Iterable,
+)
+from .pathlib import Path
+from local_module import x
+import sys";
+        assert_eq!(super::bundled_import_count(source, fs), 2);
+        let long = format!("#{}🦀\nfrom pathlib import Path", "x".repeat(16 * 1024 - 2));
+        assert_eq!(super::bundled_import_count(&long, fs), 0);
+    }
+
     #[test]
     fn check_file_skips_type_checking_when_file_cant_be_read() -> ruff_db::system::Result<()> {
         let project = ProjectMetadata::new("test", SystemPathBuf::from("/"));
```

</details>

<details><summary>aw106.diff</summary>

```
diff --git a/crates/ty_project/src/lib.rs b/crates/ty_project/src/lib.rs
index 7d9dc807513329..4eebf4092d8fc3 100644
--- a/crates/ty_project/src/lib.rs
+++ b/crates/ty_project/src/lib.rs
@@ -1167,6 +1167,29 @@ impl<'a> ProjectFiles<'a> {
             std::cmp::Reverse(bytes)
         });
 
+        // Await expressions can involve both call inference and checking the await
+        // protocol. Start await-heavy files alongside the largest file.
+        let workers = rayon::current_num_threads().min(8);
+        if files.len() > workers {
+            let end = files.len().min(4 * workers);
+            let mut ranked: Vec<_> = (1..end)
+                .filter(|&i| !ruff_db::source::is_notebook(db, files[i]))
+                .map(|i| {
+                    let text = ruff_db::source::source_text(db, files[i]);
+                    let text = text.as_str();
+                    let end = text.floor_char_boundary(text.len().min(32 * 1024));
+                    (std::cmp::Reverse(text[..end].matches("await ").count()), i)
+                })
+                .collect();
+            ranked.sort_unstable();
+            ranked.truncate(workers - 1);
+            ranked.retain(|(std::cmp::Reverse(count), _)| *count > 0);
+            ranked.sort_unstable_by_key(|(_, i)| *i);
+            for (next, (_, i)) in ranked.into_iter().enumerate() {
+                files[next + 1..=i].rotate_right(1);
+            }
+        }
+
         rayon::iter::Either::Right(parallel::schedule_in_order(files))
     }
 
@@ -1480,4 +1503,38 @@ mod tests {
 
         Ok(())
     }
+
+    #[test]
+    fn prioritize_await_heavy_files_without_losing_size_order() -> anyhow::Result<()> {
+        use rayon::iter::ParallelIterator;
+
+        let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build()?;
+        let serial = rayon::ThreadPoolBuilder::new().num_threads(1).build()?;
+        pool.install(|| {
+            let root = SystemPathBuf::from("/project");
+            let system = TestSystem::default();
+            let paths: Vec<_> = (0..6).map(|i| root.join(format!("m{i}.py"))).collect();
+            // Sizes decrease from left to right. Files 2 and 4 tie for the
+            // second highest count. The smaller file 3 has the most awaits.
+            for (i, count) in [0, 0, 1, 2, 1, 0].into_iter().enumerate() {
+                let source = format!(
+                    "#{}\nasync def f():\n    pass\n{}",
+                    "a".repeat(100 * (paths.len() - i)),
+                    "    await f()\n".repeat(count),
+                );
+                system
+                    .memory_file_system()
+                    .write_file_all(&paths[i], &source)?;
+            }
+            let metadata = ProjectMetadata::discover(&root, &system)?;
+            let db = ProjectDatabase::fallible(metadata, system)?;
+            let files = super::ProjectFiles::new(&db, db.project());
+            let scheduled = files.parallel_checks(&db, true);
+            // Drain on one worker to observe the assignment order deterministically.
+            let assigned: Vec<_> = serial.install(|| scheduled.collect());
+            let expected = [0, 2, 3, 1, 4, 5].map(|i| system_path_to_file(&db, &paths[i]).unwrap());
+            assert_eq!(assigned, expected);
+            Ok(())
+        })
+    }
 }
```

</details>

<details><summary>schedule/ST.result</summary>

```
{"candidate": "ST", "project": "fastapi", "threads": 4, "end": "2026-12-12T10:58:16.653437+00:00", "rows": [[2022429440, 2010886998], [2005300544, 2010499847]], "reduction": [0.5707216168688634, -0.25927799279548136]}
```

</details>

<details><summary>schedule/WA.result</summary>

```
{"candidate": "WA", "project": "fastapi", "threads": 4, "end": "2026-12-12T10:22:18.886892+00:00", "rows": [[2007361034, 2009142051], [2005278122, 2008804018]], "reduction": [-0.08872429871027432, -0.17583077186735796]}
```

</details>

## Raw native timing pairs

<details><summary>Elapsed ms and peak KiB</summary>

```
policy,batch,threads,pair,base_ms,patch_ms,base_KiB,patch_KiB
ST,1,4,1,264.039496,231.99738,103492,103896
ST,1,4,2,256.760857,235.897071,103660,103184
ST,1,4,3,244.472128,247.649241,102060,103800
ST,1,4,4,266.117944,247.906188,103312,103576
ST,1,4,5,304.024228,237.685399,103760,103864
ST,1,4,6,249.179373,267.203755,103148,103380
ST,1,4,7,243.084606,243.653029,105020,104096
ST,1,4,8,289.784202,247.90518,104064,103708
ST,1,4,9,298.588192,230.512406,104300,104084
ST,1,4,10,234.980667,232.60951,103436,103700
ST,1,4,11,247.384754,236.017551,104660,104040
ST,1,4,12,298.086946,256.171401,104748,103940
ST,1,4,13,262.055187,232.571722,103084,104372
ST,1,4,14,245.949046,234.792553,104272,104564
ST,1,4,15,244.460286,236.126413,103636,103884
ST,1,4,16,235.610856,241.373651,103168,103452
ST,1,4,17,247.04572,268.678793,104020,104440
ST,1,4,18,244.498248,224.011287,103084,104604
ST,1,4,19,240.329491,228.33459,104032,104076
ST,1,4,20,235.473945,228.929888,103232,104396
ST,1,4,21,235.217944,221.638327,104068,103516
ST,1,4,22,235.339645,239.20738,103224,104300
ST,1,4,23,278.793079,248.834776,103844,103508
ST,1,4,24,233.982087,231.684806,104912,104092
ST,1,4,25,240.555525,231.251413,102572,103624
ST,1,4,26,245.146647,232.612747,103312,103640
ST,1,4,27,248.385385,298.109961,103244,103640
ST,1,4,28,250.102063,236.710026,103108,104024
ST,1,4,29,258.157754,233.011543,103960,103352
ST,1,4,30,243.122805,241.92784,102964,104136
ST,1,4,31,248.741743,278.083947,102856,104340
ST,1,4,32,247.987152,239.46786,103804,104160
ST,1,4,33,246.779975,244.145692,102608,103496
ST,1,4,34,259.05314,265.84971,104080,104608
ST,1,4,35,247.572069,237.994913,102864,103688
ST,1,4,36,241.758633,239.725099,102988,103836
ST,1,4,37,240.862239,232.462523,102980,103640
ST,1,4,38,256.051859,280.741512,104092,104128
ST,1,4,39,246.578167,229.875026,103364,104176
ST,1,4,40,232.786972,253.20002,104408,104476
ST,1,4,41,239.243129,234.612279,103380,103428
ST,1,4,42,294.351698,228.463426,102564,103828
ST,1,4,43,242.43672,236.149724,102536,104020
ST,1,4,44,231.698197,224.432788,103492,104284
ST,1,4,45,243.939143,228.508544,103924,104220
ST,1,4,46,246.290841,227.917196,102864,103868
ST,1,4,47,232.758207,220.438307,103536,103692
ST,1,4,48,258.881682,233.66874,103292,104144
ST,1,4,49,239.751156,223.978757,103632,103256
ST,1,4,50,239.939864,222.545561,104192,103956
ST,1,4,51,265.87491,236.486779,103152,104988
ST,1,4,52,237.534809,223.521157,103516,104212
ST,1,4,53,267.664858,226.238187,103140,104156
ST,1,4,54,235.980076,232.476554,104824,103516
ST,1,4,55,234.44443,229.06077,103260,104116
ST,1,4,56,252.541885,228.758551,104688,103956
ST,1,4,57,240.502807,266.864038,103508,104192
ST,1,4,58,253.930296,227.279033,104460,103452
ST,1,4,59,245.909976,232.967288,103996,104020
ST,1,4,60,305.69257,278.456227,103488,104220
ST,1,4,61,241.624713,280.540466,103184,103896
ST,1,4,62,236.534923,235.463834,104964,104620
ST,1,4,63,278.936728,227.910788,103500,103936
ST,1,4,64,245.934988,236.680017,103364,104088
ST,1,4,65,235.45355,226.965116,105156,103520
ST,1,4,66,241.492127,224.917727,104068,103836
ST,1,4,67,238.491202,288.926339,103104,103872
ST,1,4,68,245.385577,233.298523,102852,104512
ST,1,4,69,244.603581,231.044086,104000,103632
ST,1,4,70,249.897122,233.655125,105468,104572
ST,1,4,71,240.302806,228.407165,102740,104092
ST,1,4,72,249.038207,257.43736,103556,103364
ST,1,4,73,252.280254,263.522726,103564,104916
ST,1,4,74,255.235042,234.3687,103304,104472
ST,1,4,75,243.00647,276.575982,104644,104572
ST,1,4,76,247.719084,234.387347,104668,103320
ST,1,4,77,273.760657,241.036447,104720,104824
ST,1,4,78,246.427241,287.575255,102828,103124
ST,1,4,79,257.254936,238.202377,103388,104408
ST,1,4,80,267.569553,229.885292,103428,104924
ST,1,4,81,288.133207,261.198458,103936,103116
ST,1,4,82,244.028122,281.234266,103368,103708
ST,1,4,83,244.961985,254.393578,103104,104696
ST,1,4,84,273.451995,239.479869,102976,103836
ST,1,4,85,261.548827,232.274717,102596,104344
ST,1,4,86,319.749899,239.302718,104072,103952
ST,1,4,87,239.895593,244.26935,102972,103384
ST,1,4,88,240.03829,237.881233,104328,103900
ST,1,4,89,241.064998,238.068359,102896,103444
ST,1,4,90,309.627986,231.855525,104636,103708
ST,1,4,91,249.198616,261.250475,103188,104008
ST,1,4,92,241.803756,230.785207,103172,103944
ST,1,4,93,250.970857,248.799817,103468,103136
ST,1,4,94,298.798073,241.647574,102980,103188
ST,1,4,95,242.317529,231.270646,103252,103848
ST,1,4,96,250.18293,235.554528,104124,103780
ST,1,4,97,240.162507,244.991353,103888,104584
ST,1,4,98,294.347636,238.795921,104444,103940
ST,1,4,99,247.37964,229.042726,103148,103560
ST,1,4,100,250.47464,273.566018,103108,103896
ST,1,4,101,236.820841,250.985606,103720,103600
ST,1,4,102,245.097772,237.297685,104364,103812
ST,1,4,103,242.264277,237.20843,103644,103668
ST,1,4,104,249.764619,270.541284,102880,104508
ST,1,4,105,240.43375,256.410592,104048,103832
ST,1,4,106,253.421972,227.463601,103444,103748
ST,1,4,107,267.551124,238.622036,104680,104496
ST,1,4,108,292.991505,239.37924,103056,104732
WA,1,4,1,247.660264,236.027732,103232,104540
WA,1,4,2,345.268172,248.79887,104676,105572
WA,1,4,3,248.195476,233.838829,103432,105368
WA,1,4,4,240.044484,244.876554,103440,105548
WA,1,4,5,238.419597,265.488867,103916,103364
WA,1,4,6,276.495271,244.993548,103936,104876
WA,1,4,7,254.364151,236.679895,105076,103744
WA,1,4,8,237.720683,231.962654,103496,105228
WA,1,4,9,241.750227,231.388258,104040,104964
WA,1,4,10,229.504041,230.286716,102472,105252
WA,1,4,11,363.894091,243.985221,104148,105144
WA,1,4,12,308.632953,260.255356,102968,104400
WA,1,4,13,266.601335,255.652364,104744,103904
WA,1,4,14,233.800552,240.661176,103168,105060
WA,1,4,15,275.345479,284.266213,103772,102888
WA,1,4,16,233.907553,222.421994,103768,105076
WA,1,4,17,255.172216,232.767294,104140,105236
WA,1,4,18,251.007579,233.528648,103804,103700
WA,1,4,19,232.881102,283.617545,102060,104552
WA,1,4,20,238.712435,238.046001,102856,104780
WA,1,4,21,304.033681,236.255249,103756,103464
WA,1,4,22,243.017861,244.645417,103684,103852
WA,1,4,23,241.442948,238.147821,104624,105196
WA,1,4,24,257.296439,252.486123,104412,105044
WA,1,4,25,279.375645,258.417805,104512,103596
WA,1,4,26,298.039718,267.219757,103380,104080
WA,1,4,27,238.527727,240.557224,104964,104756
WA,1,4,28,243.634481,250.157531,105000,104772
WA,1,4,29,255.997107,319.897708,103632,105256
WA,1,4,30,236.831202,244.69256,103488,104744
WA,1,4,31,248.575297,229.563316,104992,104800
WA,1,4,32,266.966062,277.372545,105212,103312
WA,1,4,33,258.884988,298.41328,105232,105092
WA,1,4,34,248.572348,239.931499,103236,103676
WA,1,4,35,242.366317,238.274988,102920,105376
WA,1,4,36,259.224586,272.441698,104688,104996
WA,1,4,37,256.105028,237.142785,102800,103920
WA,1,4,38,242.839818,233.872025,102508,104876
WA,1,4,39,237.003116,231.731833,103024,104968
WA,1,4,40,296.593322,247.321291,104832,104916
WA,1,4,41,238.575344,245.508324,103488,104508
WA,1,4,42,236.470879,234.093366,103964,104112
WA,1,4,43,237.962446,234.536331,102924,104968
WA,1,4,44,290.631173,243.708257,104264,106032
WA,1,4,45,237.430579,233.670276,103488,104848
WA,1,4,46,230.337254,277.651325,103312,105100
WA,1,4,47,240.766091,226.242366,103376,103316
WA,1,4,48,233.461177,236.532858,102940,105332
WA,1,4,49,247.003309,229.722469,103892,104816
WA,1,4,50,289.517788,232.600582,103348,103880
WA,1,4,51,243.004013,274.994828,103276,104084
WA,1,4,52,248.075385,235.444854,104032,104576
WA,1,4,53,232.585874,231.697703,104052,104132
WA,1,4,54,240.1497,233.534617,103036,105008
WA,1,4,55,284.429711,230.981232,102792,105036
WA,1,4,56,242.951722,245.950311,104336,105584
WA,1,4,57,240.09103,239.448012,104256,104624
WA,1,4,58,267.558056,238.12579,103180,103888
WA,1,4,59,294.112036,373.995284,103984,103808
WA,1,4,60,253.383416,264.133009,105156,103708
WA,1,4,61,242.680956,236.196388,103196,104972
WA,1,4,62,235.04717,239.748158,104852,104988
WA,1,4,63,237.380353,233.578634,104640,105080
WA,1,4,64,244.497644,236.569687,103152,104396
WA,1,4,65,280.146744,233.316192,103164,104096
WA,1,4,66,245.206791,234.828198,103284,103412
WA,1,4,67,245.090613,229.795651,103484,102804
WA,1,4,68,258.483453,232.595432,105728,105112
WA,1,4,69,236.383631,278.354315,103340,105000
WA,1,4,70,241.509277,232.74716,103204,104160
WA,1,4,71,248.012197,252.47708,103500,105760
WA,1,4,72,323.981825,305.509464,102860,104700
WA,1,4,73,254.194177,281.253049,103944,104916
WA,1,4,74,247.019878,240.959176,103212,104708
WA,1,4,75,230.861844,228.616149,103272,104024
WA,1,4,76,245.129063,287.122045,103980,105236
WA,1,4,77,262.749959,238.008422,103296,104864
WA,1,4,78,241.87196,233.92103,103032,105160
WA,1,4,79,255.798407,282.979656,103772,103560
WA,1,4,80,238.413308,286.641882,103136,102968
WA,1,4,81,247.794383,232.310911,103800,105156
WA,1,4,82,260.016794,249.28085,103376,103632
WA,1,4,83,254.484843,244.478596,104676,104720
WA,1,4,84,263.997998,291.015155,103436,103252
WA,1,4,85,241.509946,233.47719,103708,104140
WA,1,4,86,248.96558,263.543501,102768,104004
WA,1,4,87,236.251846,235.579293,102428,103664
WA,1,4,88,328.734691,246.868925,105596,103360
WA,1,4,89,251.329713,226.043155,103808,104888
WA,1,4,90,293.031167,321.880059,103448,103656
WA,1,4,91,245.666916,245.688561,103088,104984
WA,1,4,92,292.172755,290.519555,103700,105128
WA,1,4,93,245.339135,260.658469,103536,105168
WA,1,4,94,245.568395,236.115587,102584,104332
WA,1,4,95,242.230795,233.533782,103744,102808
WA,1,4,96,301.889225,247.79356,104360,105140
WA,1,4,97,270.303748,250.197647,104988,103960
WA,1,4,98,252.192678,245.582742,102480,104780
WA,1,4,99,241.784353,238.326537,104988,104976
WA,1,4,100,252.405534,231.659715,104316,105520
WA,1,4,101,244.947879,238.523207,104208,104780
WA,1,4,102,260.263121,257.128352,104812,105300
WA,1,4,103,243.807082,236.660617,103708,105644
WA,1,4,104,245.588465,233.297501,104308,103152
WA,1,4,105,244.722932,242.102004,104692,103736
WA,1,4,106,299.606257,265.754962,103940,104580
WA,1,4,107,254.39198,246.017463,105488,104156
WA,1,4,108,263.261778,245.453427,103940,104756
ST,1,1,1,620.202159,677.44142,97156,97616
ST,1,1,2,656.206907,676.901645,97168,97288
ST,1,1,3,626.646372,675.666823,97332,97208
ST,1,1,4,668.057924,692.540298,96964,97428
ST,1,1,5,766.683506,701.318802,97236,97288
ST,1,1,6,650.183348,713.552048,97092,97368
ST,1,1,7,702.077421,644.046337,97332,97360
ST,1,1,8,677.183805,617.679556,97008,97408
ST,1,1,9,679.524915,819.580945,97292,97272
ST,1,1,10,655.547242,619.973013,97272,97276
ST,1,1,11,642.733992,653.653574,97192,97252
ST,1,1,12,681.246036,668.77441,97220,97304
ST,1,1,13,624.810162,652.24115,97196,97480
ST,1,1,14,705.015014,628.167089,97228,97364
ST,1,1,15,673.864492,740.005145,97124,97316
ST,1,1,16,639.96447,755.190132,97128,96988
ST,1,1,17,735.56757,805.784838,97216,97352
ST,1,1,18,657.904879,701.324622,97324,97228
ST,1,1,19,667.268048,646.460583,97236,97436
ST,1,1,20,699.728862,614.026862,97292,97452
WA,1,1,1,657.18353,639.084314,97396,97036
WA,1,1,2,650.735218,657.926279,97388,97116
WA,1,1,3,695.995287,663.791632,97416,97100
WA,1,1,4,643.323108,673.277744,97216,97172
WA,1,1,5,650.336658,656.307291,97212,97276
WA,1,1,6,719.859539,702.298646,97284,97204
WA,1,1,7,641.378692,665.924118,97348,96964
WA,1,1,8,679.139738,630.301229,97328,96956
WA,1,1,9,644.9548,695.850108,96888,97120
WA,1,1,10,779.78724,675.431713,97224,97388
WA,1,1,11,616.849938,766.396617,96980,96956
WA,1,1,12,619.244102,741.145477,96824,97256
WA,1,1,13,702.45968,743.316954,96920,97264
WA,1,1,14,880.211159,700.20692,97220,97228
WA,1,1,15,772.66931,682.022766,97484,97320
WA,1,1,16,662.112285,634.533125,97472,96996
WA,1,1,17,826.19024,661.412533,97316,97124
WA,1,1,18,661.081893,669.11182,96688,97272
WA,1,1,19,885.406946,765.848809,97332,97088
WA,1,1,20,733.316082,704.041556,97276,97276
ST,2,4,1,252.786516,280.907211,103720,104072
ST,2,4,2,243.847516,227.594443,103192,104072
ST,2,4,3,242.575545,255.635201,104056,104076
ST,2,4,4,256.022541,242.842951,103820,103860
ST,2,4,5,245.213775,330.386196,102852,103388
ST,2,4,6,241.667335,264.367698,104212,104632
ST,2,4,7,275.394972,250.619231,102664,103508
ST,2,4,8,257.037242,306.984636,104004,104192
ST,2,4,9,291.60105,292.547628,103256,104984
ST,2,4,10,238.680603,229.036733,103708,104340
ST,2,4,11,260.474624,376.067263,104380,103640
ST,2,4,12,263.300302,237.903569,103004,103556
ST,2,4,13,253.280155,229.318948,103240,103708
ST,2,4,14,262.844266,243.978462,104664,105176
ST,2,4,15,244.630948,234.883707,102952,103900
ST,2,4,16,250.401519,234.562734,103396,103872
ST,2,4,17,286.812337,228.975361,105400,103776
ST,2,4,18,253.030614,234.4759,102252,103820
ST,2,4,19,245.28979,242.744249,102612,103644
ST,2,4,20,239.913911,228.244286,102408,103300
ST,2,4,21,250.71998,268.098904,104804,103264
ST,2,4,22,271.34192,229.761552,103616,104396
ST,2,4,23,237.370082,238.319258,102876,103584
ST,2,4,24,238.682499,232.918082,104428,103836
ST,2,4,25,265.078939,276.056214,103176,103972
ST,2,4,26,253.902287,242.103308,102912,103932
ST,2,4,27,243.475518,227.359936,104020,103752
ST,2,4,28,238.735039,233.982106,105604,104536
ST,2,4,29,241.640783,236.289808,103884,103580
ST,2,4,30,249.755963,241.25552,103352,103644
ST,2,4,31,238.191349,231.958903,103560,104064
ST,2,4,32,261.90191,313.370687,102480,103516
ST,2,4,33,254.977276,238.452922,104076,104328
ST,2,4,34,249.336104,229.285866,103724,103700
ST,2,4,35,238.904048,245.657221,103044,103700
ST,2,4,36,281.828239,230.430429,103860,103948
ST,2,4,37,240.977063,239.881904,102888,103828
ST,2,4,38,241.976393,234.526078,103168,103512
ST,2,4,39,259.823192,233.206394,103080,104524
ST,2,4,40,281.085504,226.003978,103388,104272
ST,2,4,41,244.354571,243.219488,101968,103484
ST,2,4,42,242.411468,236.752272,104640,103644
ST,2,4,43,248.278999,240.793155,104752,104060
ST,2,4,44,243.072836,241.318849,105132,104116
ST,2,4,45,246.218124,235.596385,104008,103932
ST,2,4,46,243.35036,273.726249,102952,103448
ST,2,4,47,250.057992,228.241251,105540,103712
ST,2,4,48,251.235152,234.566816,103720,104024
ST,2,4,49,249.951613,234.340946,103452,103892
ST,2,4,50,288.931733,263.003459,105384,105308
ST,2,4,51,274.903046,259.006125,103520,103704
ST,2,4,52,243.30188,228.342359,103172,103708
ST,2,4,53,243.464125,242.23818,103460,103948
ST,2,4,54,276.144105,227.675566,103248,104384
ST,2,4,55,256.279154,228.196649,103492,103940
ST,2,4,56,239.353952,265.626166,102184,103484
ST,2,4,57,236.593864,240.380468,103084,103928
ST,2,4,58,253.711173,231.627014,104532,103264
ST,2,4,59,241.083365,232.433454,103044,104100
ST,2,4,60,263.714082,227.118475,103092,103624
ST,2,4,61,244.474406,224.681203,104336,103256
ST,2,4,62,233.250602,226.775935,103344,103876
ST,2,4,63,237.321996,226.316442,103952,104064
ST,2,4,64,249.882198,228.017115,103900,103648
ST,2,4,65,233.051521,221.469354,102608,103340
ST,2,4,66,289.528108,228.857112,103216,103736
ST,2,4,67,240.316388,361.087257,104184,104016
ST,2,4,68,255.976924,238.676369,103252,103924
ST,2,4,69,249.62709,232.443172,104388,103748
ST,2,4,70,271.020163,224.714005,103144,103952
ST,2,4,71,239.969883,237.132794,102172,105164
ST,2,4,72,244.469241,224.432235,104900,104092
ST,2,4,73,235.189351,241.527608,104656,103984
ST,2,4,74,278.70116,244.716092,103252,102640
ST,2,4,75,233.94292,235.539253,103244,103964
ST,2,4,76,273.993644,253.594226,105060,103304
ST,2,4,77,237.980333,229.08604,103932,103880
ST,2,4,78,243.269849,230.544621,102408,104156
ST,2,4,79,252.608979,259.134792,104008,103484
ST,2,4,80,237.144801,232.888719,104848,104156
ST,2,4,81,252.876646,231.971442,103016,104348
ST,2,4,82,241.619369,231.876013,104000,103516
ST,2,4,83,240.961601,229.336183,103512,104112
ST,2,4,84,245.217108,234.249162,104528,103632
ST,2,4,85,273.512525,232.339161,102076,104684
ST,2,4,86,241.712758,232.173169,103236,103664
ST,2,4,87,244.739807,232.908103,104176,104120
ST,2,4,88,255.001586,243.440877,103348,103648
ST,2,4,89,298.896322,269.513985,104256,103572
ST,2,4,90,239.081115,233.99376,104260,104592
ST,2,4,91,241.923032,237.076088,104560,103680
ST,2,4,92,271.922509,267.492453,104468,103776
ST,2,4,93,249.187485,239.454918,102996,104160
ST,2,4,94,244.198562,233.871598,103212,103316
ST,2,4,95,239.922398,231.997174,103252,104268
ST,2,4,96,271.798513,289.598725,102980,103576
ST,2,4,97,241.052641,233.177929,105296,104308
ST,2,4,98,237.210125,230.167449,104596,104004
ST,2,4,99,239.968209,227.110558,102444,103848
ST,2,4,100,294.020886,233.315791,104788,103388
ST,2,4,101,238.940155,246.481735,103644,103584
ST,2,4,102,237.619345,235.086932,105084,103784
ST,2,4,103,239.590159,231.932603,105228,104152
ST,2,4,104,238.364248,233.176049,104900,103964
ST,2,4,105,239.813477,236.191138,103396,103448
ST,2,4,106,271.828962,232.175386,103872,104576
ST,2,4,107,238.819976,230.047426,105452,103484
ST,2,4,108,232.883943,226.406803,105424,104220
WA,2,4,1,246.680629,234.05969,103612,104188
WA,2,4,2,246.296961,233.423468,103112,103480
WA,2,4,3,259.032948,287.187746,103416,103884
WA,2,4,4,244.207721,241.94395,103116,104376
WA,2,4,5,246.93065,243.94154,103556,103400
WA,2,4,6,320.411774,374.756348,103356,103404
WA,2,4,7,341.145957,315.328658,102912,105048
WA,2,4,8,245.974861,238.607625,103428,103272
WA,2,4,9,249.532272,230.487022,102648,105076
WA,2,4,10,314.237548,305.957674,103300,103152
WA,2,4,11,280.825677,259.684563,104392,103844
WA,2,4,12,244.258432,282.547667,104452,104260
WA,2,4,13,239.877302,291.113343,102852,103632
WA,2,4,14,239.235721,250.874334,103900,104428
WA,2,4,15,287.345705,248.593195,104056,104724
WA,2,4,16,253.30469,236.417483,103484,104476
WA,2,4,17,235.277521,235.703088,102540,104204
WA,2,4,18,241.959009,235.328565,103340,105080
WA,2,4,19,285.663116,236.807038,102640,105164
WA,2,4,20,247.645231,238.228318,103752,104440
WA,2,4,21,258.139457,243.872929,103168,104788
WA,2,4,22,250.298471,230.940038,103692,105004
WA,2,4,23,250.648723,282.212949,102724,105656
WA,2,4,24,245.330097,246.530976,105072,103344
WA,2,4,25,245.750833,288.82032,102800,103688
WA,2,4,26,249.287161,244.219143,103316,104784
WA,2,4,27,249.462427,284.521425,104516,105336
WA,2,4,28,248.771437,252.089526,102596,105140
WA,2,4,29,237.716612,237.404064,104876,103512
WA,2,4,30,247.115054,298.912244,104092,105020
WA,2,4,31,251.813898,258.274849,103172,104168
WA,2,4,32,246.077275,234.051426,105048,104292
WA,2,4,33,233.225595,260.306012,103816,102984
WA,2,4,34,239.544845,258.303594,104196,104912
WA,2,4,35,252.551083,272.031897,105412,103108
WA,2,4,36,257.365922,244.560518,103940,104608
WA,2,4,37,265.2651,248.760035,103312,105236
WA,2,4,38,285.070019,236.157085,102532,104368
WA,2,4,39,233.804763,241.874854,104516,104320
WA,2,4,40,277.340019,240.753898,103936,104656
WA,2,4,41,256.715366,250.766398,104404,105280
WA,2,4,42,288.117874,241.554395,103744,105464
WA,2,4,43,251.264591,247.33846,103532,105404
WA,2,4,44,248.455101,289.900264,102072,103324
WA,2,4,45,237.657205,246.439066,104260,105084
WA,2,4,46,232.414235,229.258577,103224,104924
WA,2,4,47,252.220579,237.367421,104104,104020
WA,2,4,48,297.999126,247.505441,104244,104172
WA,2,4,49,251.958015,234.592394,103572,103784
WA,2,4,50,241.983053,231.854984,102732,105880
WA,2,4,51,251.200643,246.333891,103424,105332
WA,2,4,52,277.043982,233.047488,103028,103752
WA,2,4,53,243.774784,242.938191,104720,105332
WA,2,4,54,233.423212,235.023257,103656,105144
WA,2,4,55,277.000262,332.980567,104576,103404
WA,2,4,56,250.712928,240.267613,103364,103984
WA,2,4,57,237.238663,235.555265,104780,105664
WA,2,4,58,242.102785,238.697945,102780,103004
WA,2,4,59,244.069317,231.304635,103588,105272
WA,2,4,60,240.900917,234.04607,103312,103460
WA,2,4,61,242.90649,241.983209,102740,105444
WA,2,4,62,275.034735,234.082428,105084,104296
WA,2,4,63,247.415247,237.20758,102980,104964
WA,2,4,64,238.236015,267.47841,103848,105472
WA,2,4,65,232.541549,245.197885,103500,103812
WA,2,4,66,235.137994,226.243519,102608,104908
WA,2,4,67,245.009109,230.539288,105296,103576
WA,2,4,68,264.266454,261.022865,102312,104800
WA,2,4,69,247.610874,239.890906,105300,104396
WA,2,4,70,241.686206,229.942624,104444,104896
WA,2,4,71,243.334588,232.816075,105500,105452
WA,2,4,72,287.739053,229.598934,102832,105412
WA,2,4,73,244.658179,329.316392,105028,105036
WA,2,4,74,276.825814,240.884359,103484,104628
WA,2,4,75,256.386298,244.246711,103252,104304
WA,2,4,76,305.807313,226.769392,103048,105064
WA,2,4,77,263.446062,246.591056,104400,105284
WA,2,4,78,234.147327,241.071887,103168,104708
WA,2,4,79,241.767431,245.383026,102948,105588
WA,2,4,80,237.118257,241.182418,102952,105360
WA,2,4,81,240.285403,280.274318,103404,103932
WA,2,4,82,246.780694,237.480506,103992,105256
WA,2,4,83,273.687541,247.119745,103496,104124
WA,2,4,84,240.141808,238.165246,104180,105388
WA,2,4,85,239.690253,235.336397,103596,105432
WA,2,4,86,242.284164,229.827678,104960,102800
WA,2,4,87,249.845206,263.729129,103604,105620
WA,2,4,88,296.659321,240.312241,104172,104448
WA,2,4,89,283.147021,260.546953,104268,104852
WA,2,4,90,246.153763,241.735144,103136,104804
WA,2,4,91,236.324284,240.513345,104324,105792
WA,2,4,92,248.117778,266.892905,103388,104776
WA,2,4,93,245.303043,230.574581,103684,105000
WA,2,4,94,257.802541,272.2016,103368,104400
WA,2,4,95,247.425043,239.188656,103236,104868
WA,2,4,96,242.632241,232.53816,103504,105016
WA,2,4,97,242.624525,240.177154,103464,103492
WA,2,4,98,272.291099,233.781783,104384,103608
WA,2,4,99,304.696877,264.643844,103404,105180
WA,2,4,100,251.999427,236.896242,105680,105048
WA,2,4,101,243.261705,241.164736,104924,105112
WA,2,4,102,281.057373,240.339297,103552,105476
WA,2,4,103,236.4543,240.424812,104468,105116
WA,2,4,104,239.601774,268.063102,103104,105436
WA,2,4,105,244.1162,234.901813,102988,105096
WA,2,4,106,242.299175,233.354635,104644,104236
WA,2,4,107,252.070638,235.397039,104796,105268
WA,2,4,108,262.55899,233.507819,104208,105140
ST,2,1,1,651.845116,642.817244,97124,97608
ST,2,1,2,739.277925,640.99792,97272,97444
ST,2,1,3,646.258102,656.605614,97296,97316
ST,2,1,4,713.943376,633.946268,97352,97280
ST,2,1,5,648.668191,661.005074,96932,97260
ST,2,1,6,706.985892,653.655356,97396,97560
ST,2,1,7,645.779922,629.950144,97244,97392
ST,2,1,8,704.687578,663.837001,97128,97288
ST,2,1,9,616.046265,669.607478,97232,97448
ST,2,1,10,648.712594,758.753821,97236,97356
ST,2,1,11,675.079731,716.229193,97188,97284
ST,2,1,12,646.785903,707.870224,97320,97152
ST,2,1,13,710.016982,677.81407,97564,97492
ST,2,1,14,727.749289,669.953802,97284,97324
ST,2,1,15,673.847634,630.332616,96916,97392
ST,2,1,16,635.42429,686.434967,97380,97688
ST,2,1,17,608.251049,638.876622,97344,97032
ST,2,1,18,684.265744,674.744418,97124,97448
ST,2,1,19,648.665897,823.438191,97236,97408
ST,2,1,20,738.957492,725.899085,97184,97540
WA,2,1,1,680.887523,689.773336,96888,96852
WA,2,1,2,645.016983,686.315849,97372,97248
WA,2,1,3,674.708864,647.314157,97308,96876
WA,2,1,4,658.23862,676.727601,96932,97144
WA,2,1,5,682.482426,696.682361,97308,97020
WA,2,1,6,671.050951,710.371793,97308,97508
WA,2,1,7,728.514485,680.177935,96824,97220
WA,2,1,8,642.442608,649.997798,96976,97376
WA,2,1,9,725.816373,649.606408,97004,97060
WA,2,1,10,640.963765,666.828542,96856,97180
WA,2,1,11,673.145991,672.667741,97324,96940
WA,2,1,12,674.167351,677.152213,97104,97032
WA,2,1,13,784.901285,792.07237,97196,97184
WA,2,1,14,690.304382,689.173129,97324,97320
WA,2,1,15,638.677962,693.307539,97436,97208
WA,2,1,16,652.892481,716.194718,97172,97144
WA,2,1,17,631.187053,706.745682,97236,97164
WA,2,1,18,693.279968,672.226791,96888,97192
WA,2,1,19,701.906536,648.402169,97348,97212
WA,2,1,20,641.409014,650.630097,97176,97124
```

</details>
