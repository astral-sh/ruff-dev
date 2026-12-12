from bench import check
import os,random,sys,shutil,json
# Eight placement blocks, every execution role equally likely left or right.
exe,n,n4=sys.argv[1:]; n4=int(n4)
rng=random.Random(3200)
for batch in range(2):
 for t in [1,4]:
  blocks=[(sgn,ctl) for _ in range(4) for sgn in [0,1] for ctl in [0,1]]
  rng.shuffle(blocks)
  index=[0,0]
  for block,(sgn,ctl) in enumerate(blocks):
   count=(n4//8 if not ctl else n4//16) if t==4 else 2
   assert count%2==0
   files=['pres-left','pres-right'][::(-1 if sgn else 1)]
   names=['base', 'control' if ctl else exe]
   for x in [0,1][::(-1 if rng.randrange(2) else 1)]:
    shutil.copy('tri-base' if names[x] in ('base','control') else exe,files[x])
   for i in range(-1,count):
    ix=-1 if i<0 else index[ctl]+i
    pair={}
    for x in [0,1][::(-1 if (batch+i)%2 else 1)]:
     r=check(n,files[x],t,batch,ix)
     r.update(block=block,role=names[x],inode=os.stat(files[x]).st_ino)
     pair[names[x]]=r
    print(json.dumps(pair),flush=True,file=sys.stderr if ctl else sys.stdout)
    assert all(pair[names[0]][k]==pair[names[1]][k] for k in ('out','err','status'))
   index[ctl]+=count
