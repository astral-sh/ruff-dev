import difflib,json,pathlib as pp,sys
a={r['name']:r for r in map(json.loads,open('p6.audit1'))}
for r in map(json.loads,open(sys.argv[1])):
 n=r["name"]
 for b in ('sbase','p6'):
  if a[n][b]!=r[b]:
   print(n,b,a[n][b]['output'][:8],r[b]['output'][:8])
   if b=='p6' and r['ok'] and a[n]['ok']:continue
   content=[pp.Path(f'corpus_p6/{n}.{t}.{b}').read_text().splitlines(keepends=True) for t in [1,4]]
   pp.Path(n+'.'+b+'.diff').write_text(''.join(difflib.unified_diff(*content, fromfile='1 thread',tofile='4 threads')))
