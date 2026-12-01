#!/usr/bin/env python3
"""Saved-local proof consumption and behavior, not a timing benchmark."""
import argparse, hashlib, json, os, re, subprocess, shutil
from pathlib import Path
# Exact before/after regression evidence; never compiler proof authority.
def graph(body):
 blocks={};current=None
 for line in body.splitlines():
  m=re.match(r'block(\d+)(?:\(.*\))?:$',line)
  if m:current=int(m[1]);blocks[current]=[]
  elif current is not None and line.strip() and line.strip()!='}':blocks[current].append(line.strip())
 edges={b:[int(x) for x in re.findall(r'\bblock(\d+)',lines[-1])] for b,lines in blocks.items()}
 return blocks,edges

def reaches(edges,entry,goal,removed=None):
 seen=set();todo=[entry]
 while todo:
  b=todo.pop()
  if b==goal:return True
  if b in seen:continue
  seen.add(b);todo.extend(z for n,z in enumerate(edges[b]) if (b,n)!=removed)
 return False

def decodes(defs):
 # Each nullable decode `select (icmp eq raw, 0), 0, (iadd base, raw)`:
 # select value -> (raw offset, chosen non-null arm).
 zero=lambda v:bool(re.fullmatch(r'iconst\.i\d+ 0',defs.get(v,'')))
 out={}
 for value,d in defs.items():
  m=re.fullmatch(r'select (v\d+), (v\d+), (v\d+)',d)
  if not m:continue
  predicate,yes,no=m.groups();c=re.fullmatch(r'icmp (eq|ne) (v\d+), (v\d+)',defs.get(predicate,''))
  if not c or zero(c[2])==zero(c[3]):continue
  raw=c[3] if zero(c[2]) else c[2];null,chosen=(yes,no) if c[1]=='eq' else (no,yes)
  address=re.fullmatch(r'iadd (v\d+), (v\d+)',defs.get(chosen,'').split(' = ')[-1])
  if zero(null) and address and raw in address.groups():out[value]=(raw,chosen)
 return out

def align(body,after):
 # after (-O1) with its values renamed to body's (-O0) names. The two
 # number the values be/opt's later copies make (recursive unrolling, base
 # cases inlined: the copies are of the function as each level optimized
 # it, so their sizes differ) differently; names are not semantic. Block by
 # block, each -O1 line is matched to the first later -O0 line (as it is,
 # or with uses of a decode replaced by its chosen arm) equal to it up to a
 # one-to-one renaming of values consistent with the lines matched before;
 # unmatched -O1 defs (a chosen arm moved) to any unmatched -O0 line so.
 # The check that follows judges the renamed text as before.
 bare=lambda line:re.sub(r'^(v\d+) ![^=]*(?= = )',r'\1',line)
 defs=dict(re.findall(r'^\s*(v\d+)(?: ![^=\n]*)? = ([^\n]+)$',body,re.M))
 sub={v:chosen for v,(raw,chosen) in decodes(defs).items()}
 raws={v:raw for v,(raw,chosen) in decodes(defs).items()}
 def variants(line):
  out=[line];lhs,sep,rhs=line.rpartition(' = ') if re.match(r'v\d+ = ',line) else ('','',line)
  br=re.fullmatch(r'brif (v\d+), (.*)',rhs)
  if br and br[1] in raws:out.append(f'brif {raws[br[1]]}, {br[2]}')
  else:out.append(lhs+sep+re.sub(r'\bv\d+\b',lambda m:sub.get(m[0],m[0]),rhs))
  return out
 ren={}
 def unify(a,b):
  ta=re.split(r'(\bv\d+\b)',a);tb=re.split(r'(\bv\d+\b)',b)
  if len(ta)!=len(tb):return None
  m={}
  for x,y in zip(ta,tb):
   if re.fullmatch(r'v\d+',x) and re.fullmatch(r'v\d+',y):
    have=ren.get(y,m.get(y))
    if have is None:
     if x in ren.values() or x in m.values():return None
     m[y]=x
    elif have!=x:return None
   elif x!=y:return None
  return m
 def best(o,line):
  # The renaming that keeps the most names as they are (the -O1 line may
  # use a chosen arm where -O0 used its decode, or not).
  ms=[m for v in variants(o) if (m:=unify(v,line)) is not None]
  return max(ms,key=lambda m:sum(k==v for k,v in m.items()),default=None)
 ob,_=graph(body);nb,_=graph(after);left=[];spare=[]
 for b,lines in nb.items():
  old=[bare(x) for x in ob.get(b,[])];j=0
  for line in (bare(x) for x in lines):
   for k in range(j,len(old)):
    m=best(old[k],line)
    if m is not None:ren.update(m);spare+=old[j:k];j=k+1;break
   else:left.append(line)
  spare+=old[j:]
 for line in left:
  for k,o in enumerate(spare):
   m=best(o,line)
   if m is not None:ren.update(m);del spare[k];break
 top=max([int(v[1:]) for v in re.findall(r'\bv\d+\b',body+after)]+[0])
 fresh={}
 def name(m):
  v=m[0]
  if v in ren:return ren[v]
  if v not in fresh:fresh[v]=f'v{top+1+len(fresh)}'
  return fresh[v]
 return re.sub(r'\bv\d+\b',name,after)

def check_chosen_uses(old,new,name):
 # old is the IR after be/opt at -O0 and new at -O1, both from the compiler
 # under test: -O0 keeps every nullable decode, and has the same functions,
 # blocks and value names. Facts aside, new must be old with uses of a decode
 # replaced by its chosen arm (a test of the decode by a test of its offset),
 # the defs left dead dropped, a chosen arm's def free to move, and nothing
 # else changed; each replaced use must sit behind a nonzero edge of a test
 # of that offset; no recursive call may still pass a decode.
 previous=target(old,name);current=dict(target(new,name));assert previous and len(previous)==len(current),'missing target identity'
 current={symbol:align(body,current[symbol]) for symbol,body in previous if symbol in current}
 bare=lambda line:re.sub(r'^(v\d+) ![^=]*(?= = )',r'\1',line)
 evidence=[]
 for symbol,body in previous:
  assert symbol in current,'changed function identity';after=current[symbol]
  pat=r'^\s*(v\d+)(?: ![^=\n]*)? = ([^\n]+)$'
  defs=dict(re.findall(pat,body,re.M));newdefs=dict(re.findall(pat,after,re.M))
  dec=decodes(defs);sub={v:chosen for v,(raw,chosen) in dec.items()};floating=set(sub.values())
  blocks,edges=graph(body);newblocks,newedges=graph(after);assert edges==newedges,'changed target CFG';entry=next(iter(blocks))
  used=set(re.findall(r'\bv\d+\b',re.sub(r'^\s*v\d+(?: ![^=\n]*)? = ','',after,flags=re.M)))
  def guarded(raw,useblock):
   for b,lines in newblocks.items():
    g=re.fullmatch(r'brif '+raw+r', block(\d+)(?:\([^)]*\))?, block(\d+)(?:\([^)]*\))?',lines[-1])
    if g and g[1]!=g[2] and int(g[1])!=entry and not reaches(newedges,entry,useblock,(b,0)):return True
   return False
  def rewrite(rhs):return re.sub(r'\bv\d+\b',lambda m:sub.get(m[0],m[0]),rhs)
  defined=lambda line:(re.match(r'(v\d+) = ',line) or [None,None])[1]
  for v in floating&used:
   assert v in newdefs and bare(newdefs[v]) in (defs[v],rewrite(defs[v])),f'{symbol}: chosen arm {v} changed'
  for b,lines in blocks.items():
   have=[bare(x) for x in newblocks[b] if defined(bare(x)) not in floating];i=0
   for line in (bare(x) for x in lines):
    if defined(line) in floating:continue
    lhs,sep,rhs=line.rpartition(' = ') if defined(line) else ('','',line)
    br=re.fullmatch(r'brif (v\d+), (.*)',rhs)
    r=lhs+sep+(f'brif {dec[br[1]][0]}, {br[2]}' if br and br[1] in dec else rewrite(rhs))
    if i<len(have) and have[i]==line:i+=1
    elif i<len(have) and have[i]==r:
     i+=1
     for v in ([] if br else set(re.findall(r'\bv\d+\b',rhs))&set(sub)):
      assert guarded(dec[v][0],b),f'{symbol} block{b}: {v} replaced by {sub[v]} without a nonzero test of {dec[v][0]} before it'
      call=re.fullmatch(r'(v\d+) = call %([^(]*)\((.*)\)',r)
      if call:evidence.append(dict(function=symbol,block=b,call=call[1],old_selected=v,chosen=sub[v],raw=dec[v][0]))
    else:
     assert defined(line) and defined(line) not in used,f'{symbol} block{b}: {line!r} changed or dropped while used'
   assert i==len(have),f'{symbol} block{b}: {have[i]!r} is not in the -O0 IR'
  for result,args in re.findall(r'^\s*(v\d+) = call %[^ (]*_'+name+r'(?:__self)?\(([^)]*)\)$',after,re.M):
   assert not set(args.split(', '))&set(dec),f'{symbol}: {result} still passes a nullable decode'
 assert len(evidence)>=2,'fewer than two recursive uses replaced'
 return evidence

p=Path(__file__).resolve().parents[4]
fixtures=Path(__file__).resolve().parent
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--honkc',type=Path,required=True)
ap.add_argument('--baseline-honkc',type=Path,help='a compiler to compare -O0 output with byte for byte (none mode)')
ap.add_argument('--out',type=Path,required=True)
ap.add_argument('--native',action='store_true')
a=ap.parse_args();shutil.rmtree(a.out,ignore_errors=True);a.out.mkdir(parents=True);rows=[]
cases=json.loads((fixtures/'cases.json').read_text())
base_env=dict(os.environ)
def parts(stderr, unoptimized=False):
 starts=[m.start() for m in re.finditer(r'^data %gs_stacks ',stderr,re.M)]
 if unoptimized:
  if len(starts)!=1:raise ValueError('expected one unoptimized module dump')
  return stderr[starts[0]:],stderr[starts[0]:]
 if len(starts)!=2:raise ValueError('expected pre/post module dumps')
 end=re.search(r'^x64: kept ',stderr[starts[1]:],re.M)
 return stderr[starts[0]:starts[1]],stderr[starts[1]:starts[1]+end.start() if end else len(stderr)]
def execute(honkc,level,name,directory):
 # The program at level with the IR dumps and ZeroEq trace on stderr: on the
 # interpreter, or (--native) built by be/x64 into directory/prog and run.
 flags=[level,'--ir-dump','--opt-dump','--zero-trace','--stdlib',str(p/'stdlib')];src=str(fixtures/(name+'.honk'))
 if not a.native:
  r=subprocess.run([str(honkc.resolve()),'run','--backend','ir',*flags,src],cwd=p,env=base_env,capture_output=True,text=True,timeout=120);r.binary=None;return r
 directory.mkdir(exist_ok=True);binary=directory/'prog'
 b=subprocess.run([str(honkc.resolve()),'build','--backend','x64',*flags,src,'-o',str(binary)],cwd=p,env=base_env,capture_output=True,text=True,timeout=120)
 if b.returncode!=0:b.binary=None;return b
 r=subprocess.run([str(binary)],cwd=p,env=base_env,capture_output=True,text=True,timeout=120)
 r.stderr=b.stderr+r.stderr;r.binary=binary;return r
def target(post,name):
 # The function itself and any copy of it (be/opt's self-inline, `<name>__self`).
 return re.findall(r'^function %([^ (]*_'+name+r'(?:__self)?)\([^\n]*\n(.*?^})',post,re.M|re.S)
def decoded_guards(body):
 # Identify nullable decode Select results independently of event trace.
 decodes=set(re.findall(r'^\s*(v\d+) = select v\d+, v\d+, v\d+$',body,re.M))
 return sum(len(re.findall(r'\b(?:brif|icmp (?:eq|ne)) '+v+r'(?:,|\b)',body)) for v in decodes)
for name,case in cases.items():
 # The interpreter asserts every trusted fact on every run (honkc/README.md).
 for mode in ['proven','none']:
  directory=a.out/(name+'-'+mode);directory.mkdir()
  level='-O0' if mode=='none' else '-O1'
  command=[str(a.honkc.resolve()),'build' if a.native else 'run','--backend','x64' if a.native else 'ir',level,str(fixtures/(name+'.honk'))]
  r=execute(a.honkc,level,name,directory)
  (directory/'stderr.log').write_text(r.stderr);(directory/'stdout.log').write_text(r.stdout)
  row={'case':name,'mode':mode,'status':r.returncode,'stdout':r.stdout,'expected':case['stdout'],'ok':r.returncode==0 and r.stdout==case['stdout'],'command':command}
  try:
   pre,post=parts(r.stderr);(directory/'before.clif').write_text(pre);(directory/'after.clif').write_text(post)
   events=[dict(zip(['event','func','generation','sid','node','field','width','maps','uses'],map(int,m))) for m in re.findall(r'zero-eq: event=(\d+) func=(\d+) generation=(\d+) sid=(\d+) node=(\d+) field=(\d+) width=(\d+) maps=(\d+) uses=(\d+)',r.stderr)]
   row['events']=events;targets=target(post,case['target']);row['target_symbols']=[t[0] for t in targets]
   if mode=='proven' and name in ['bintrees_saved','tree_saved']:
    if not targets:raise ValueError('missing recursive target function')
    row['target_decoded_guards']=sum(decoded_guards(body) for _,body in targets)
    row['decoded_recursive_arguments']=sum(len(set(re.findall(r'^\s*(v\d+) = select v\d+, v\d+, v\d+$',body,re.M)) & set(re.findall(r'\bv\d+\b',' '.join(re.findall(r'call %[^\n]+',body))))) for _,body in targets)
    # Real event, successful checker alias transport and real guard rewrite,
    # judged against the same compiler's -O0 IR (no other compiler needed).
    ref=directory/'O0';ref.mkdir()
    br=execute(a.honkc,'-O0',name,ref)
    (ref/'stderr.log').write_text(br.stderr);bp,bq=parts(br.stderr);(ref/'after.clif').write_text(bq)
    bare=lambda ir:re.sub(r' ![^=\n]*(?= = )','',re.sub(r'^zero-eq: .*\n','',ir,flags=re.M))
    assert br.returncode==0 and br.stdout==case['stdout'] and bare(bp)==bare(pre),'-O0 behavior or before-IR (facts aside) differs'
    row['chosen_recursive_uses']=check_chosen_uses(bq,post,case['target'])
    row['ok']=row['ok'] and len(events)>=2 and sum(e['maps']>0 and e['uses']>0 for e in events)>=2 and row['target_decoded_guards']==0 and row['decoded_recursive_arguments']==0 and len(row['chosen_recursive_uses'])>=2
   if mode=='none':
    row['ok']=row['ok'] and not events
    if a.baseline_honkc:
     br=execute(a.baseline_honkc,level,name,directory/'baseline')
     (directory/'baseline.stderr.log').write_text(br.stderr);bp,bq=parts(br.stderr)
     row['baseline_none_ir_unchanged']=br.returncode==r.returncode and br.stdout==r.stdout and bp==pre and bq==post
     row['ok']=row['ok'] and row['baseline_none_ir_unchanged']
   if a.native:
    if r.binary is None:raise ValueError('missing executable')
    binary=r.binary;row['binary']=str(binary);row['binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
    if shutil.which('objdump'):
     with (directory/'honk.asm').open('w') as f:subprocess.run(['objdump','-d','-Mintel',str(binary)],stdout=f,check=True)
  except (AssertionError,ValueError,OSError,subprocess.SubprocessError) as e:row.update(ok=False,error=str(e))
  rows.append(row);(a.out/'results.json').write_text(json.dumps(rows,indent=2)+'\n');print(('PASS' if row['ok'] else 'FAIL'),name,mode,flush=True)
  if not row['ok']:raise SystemExit(1)
