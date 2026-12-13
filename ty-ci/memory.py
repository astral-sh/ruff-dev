"""Full native CLI output and peak RSS on both thread settings."""
import json,os,sys,hashlib,tempfile,subprocess,time
from pathlib import Path
variant=sys.argv[1]
for record in map(json.loads,open('/tmp/freeze')):
    name=record['name']
    if sys.argv[2:] and name not in sys.argv[2:]:
        continue
    directory=Path('/workspace/proj')/name
    if not directory.exists():directory=Path('/workspace/extra')/name
    if name=='numpy' and not sys.argv[2:]:continue
    for threads in [1,4]:
        env=dict(os.environ,TY_MAX_PARALLELISM=str(threads),RAYON_NUM_THREADS=str(threads))
        def run(binary):
            with tempfile.TemporaryFile() as output:
                start=time.perf_counter_ns()
                process=subprocess.Popen(['/tmp/'+binary,*record['cmd']],cwd=directory,env=env,stdout=output,stderr=subprocess.STDOUT)
                _,status,stats=os.wait4(process.pid,0)
                ms=(time.perf_counter_ns()-start)/1e6
                process.returncode=os.waitstatus_to_exitcode(status)
                output.seek(0)
                data=output.read()
                Path('/tmp/'+name+'.'+binary+'.'+str(threads)).write_bytes(data)
                return [ms,stats.ru_maxrss,process.returncode,hashlib.sha256(data).hexdigest()]
        a=run('base')
        b=run(variant)
        print(json.dumps(dict(project=name,threads=threads,baseline=a,candidate=b,ok=a[2:]==b[2:] and a[2] in (0,1),rss_delta=b[1]-a[1],rss_pct=100*(b[1]/a[1]-1))),flush=True)
