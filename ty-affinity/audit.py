import json,csv
assert json.load(open('manifest'))==json.load(open('ty-await/manifest'))
work={p['github_url'].split('/')[-1]:p.get('check_paths',[]) for p in json.load(open("manifest"))["packages"] if p.get('install') or p.get('deps')}
assert len(work)==53
for path in ('freeze',):
 rows=[json.loads(l) for l in open('ty-await/'+path)]
 assert {p['name']:p['cmd'][3:] for p in rows}==work
print("53/53 project names and check paths verified for the full public freeze.")
print("Not timed locally:",sorted(set(work)-{'fastapi'}))
rows=list(csv.DictReader(open('ty-await/default.csv')))
for t in ['1','4']:
 subset=[r for r in rows if r['threads']==t]
 assert len(subset)==53 and {r['project'] for r in subset}==set(work)
 assert all(r['file_match']==r['exit_match']=='True' for r in subset)
 print(t,"threads, output differences",[r['project'] for r in subset if r['output_match']=='False'])
 for r in subset:
  a,b=(float(r[k+'_peak_KiB']) for k in ['base','candidate'])
  assert b-a==float(r['delta_KiB'])
  assert abs(100*(b/a-1)-float(r['delta_percent']))<0.0001
 print("largest RSS increase",max(subset,key=lambda r:float(r['delta_percent'])))
