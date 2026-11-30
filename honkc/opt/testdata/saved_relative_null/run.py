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

def check_chosen_uses(old,new,name):
 previous=target(old,name);current=dict(target(new,name));assert previous and len(previous)==len(current),'missing target identity'
 evidence=[]
 for symbol,body in previous:
  assert symbol in current,'changed function identity';after=current[symbol]
  defs=dict(re.findall(r'^\s*(v\d+) = ([^\n]+)$',body,re.M));newdefs=dict(re.findall(r'^\s*(v\d+) = ([^\n]+)$',after,re.M))
  calls=lambda text:re.findall(r'^\s*(v\d+) = call %'+re.escape(symbol)+r'\(([^)]*)\)$',text,re.M)
  oldcalls=calls(body);newcalls=calls(after);assert len(oldcalls)==len(newcalls)==2,'expected both recursive uses'
  blocks,edges=graph(body);newblocks,newedges=graph(after);assert edges==newedges,'changed target CFG';entry=next(iter(blocks))
  for (result,args),(newresult,newargs) in zip(oldcalls,newcalls):
   assert result==newresult,'changed call identity';expected=args.split(', ');changed=0
   useblock=next(b for b,lines in blocks.items() if any(line.startswith(result+' = call ') for line in lines))
   assert any(line.startswith(result+' = call ') for line in newblocks[useblock]),'call moved to a different block'
   for arg,value in enumerate(expected):
    select=re.fullmatch(r'select (v\d+), (v\d+), (v\d+)',defs.get(value,''))
    if not select:continue
    predicate,yes,no=select.groups();compare=re.fullmatch(r'icmp (eq|ne) (v\d+), (v\d+)',defs.get(predicate,''));assert compare,'missing exact offset predicate'
    cc,a,z=compare.groups();zero=lambda v:bool(re.fullmatch(r'iconst\.i\d+ 0',defs.get(v,'')))
    assert zero(a)!=zero(z),'ambiguous zero comparison';raw=z if zero(a) else a
    null,chosen=(yes,no) if cc=='eq' else (no,yes);assert zero(null),'missing nullable zero arm'
    address=re.fullmatch(r'iadd (v\d+), (v\d+)',defs.get(chosen,''));assert address and raw in address.groups(),'missing exact storage address addition'
    assert newdefs.get(chosen)==defs[chosen],'chosen address calculation changed'
    assert newdefs.get(raw)==defs[raw],'raw offset definition changed'
    gates=[]
    for b,lines in blocks.items():
     guard=re.fullmatch(r'brif '+raw+r', block(\d+)(?:\([^)]*\))?, block(\d+)(?:\([^)]*\))?',lines[-1])
     if not guard:continue
     nonnull,nullblock=map(int,guard.groups())
     if nonnull!=nullblock and nonnull!=entry and reaches(edges,entry,useblock) and not reaches(edges,entry,useblock,(b,0)):
      gates.append((b,nonnull))
    assert gates,'no exact nonzero edge dominates old use'
    expected[arg]=chosen;changed+=1;evidence.append(dict(function=symbol,call_result=result,argument=arg,old_selected=value,chosen=chosen,raw=raw,guard_edges=gates))
   assert changed==1,'expected one nullable argument per recursive call'
   assert newargs.split(', ')==expected,'exact chosen arm not used or unrelated argument changed'
 assert len(evidence)==2*len(previous),'missing replaced uses'
 return evidence

def digest(path):return hashlib.sha256(Path(path).read_bytes()).hexdigest()
p=Path(__file__).resolve().parents[4]
fixtures=Path(__file__).resolve().parent
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--honkc',type=Path,required=True)
ap.add_argument('--baseline-honkc',type=Path,required=True)
ap.add_argument('--out',type=Path,required=True)
ap.add_argument('--native',action='store_true')
a=ap.parse_args();shutil.rmtree(a.out,ignore_errors=True);a.out.mkdir(parents=True);rows=[]
cases=json.loads((fixtures/'cases.json').read_text())
base_env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'}
def parts(stderr, unoptimized=False):
 starts=[m.start() for m in re.finditer(r'^data %gs_stacks ',stderr,re.M)]
 if unoptimized:
  if len(starts)!=1:raise ValueError('expected one unoptimized module dump')
  return stderr[starts[0]:],stderr[starts[0]:]
 if len(starts)!=2:raise ValueError('expected pre/post module dumps')
 end=re.search(r'^x64: kept ',stderr[starts[1]:],re.M)
 return stderr[starts[0]:starts[1]],stderr[starts[1]:starts[1]+end.start() if end else len(stderr)]
def target(post,name):
 # The function itself and any copy of it (be/opt's self-inline, `<name>__self`).
 return re.findall(r'^function %([^ (]*_'+name+r'(?:__self)?)\([^\n]*\n(.*?^})',post,re.M|re.S)
def decoded_guards(body):
 # Identify nullable decode Select results independently of event trace.
 decodes=set(re.findall(r'^\s*(v\d+) = select v\d+, v\d+, v\d+$',body,re.M))
 return sum(len(re.findall(r'\b(?:brif|icmp (?:eq|ne)) '+v+r'(?:,|\b)',body)) for v in decodes)
for name,case in cases.items():
 for mode in (['proven','none'] if a.native else ['proven','none','fact-before','fact-after']):
  directory=a.out/(name+'-'+mode);directory.mkdir()
  env=dict(base_env,HONKC_IR_DUMP='1',HONKC_OPT_DUMP='1',HONKC_ZERO_TRACE='1')
  if mode=='fact-before':env['HONKC_FACT_CHECK']='1'
  if mode=='fact-after':env['HONKC_FACT_CHECK']='after'
  if a.native:env.update(HONKC_X64_KEEP='1',TMPDIR=str(directory.resolve()))
  command=[str(a.honkc.resolve()),'run','--backend','x64' if a.native else 'ir','-O0' if mode=='none' else '-O1',str(fixtures/(name+'.honk'))]
  r=subprocess.run(command,cwd=p,env=env,capture_output=True,text=True,timeout=120)
  (directory/'stderr.log').write_text(r.stderr);(directory/'stdout.log').write_text(r.stdout)
  row={'case':name,'mode':mode,'status':r.returncode,'stdout':r.stdout,'expected':case['stdout'],'ok':r.returncode==0 and r.stdout==case['stdout'],'command':command}
  try:
   pre,post=parts(r.stderr,mode=='fact-before');(directory/'before.clif').write_text(pre);(directory/'after.clif').write_text(post)
   events=[dict(zip(['event','func','generation','sid','node','field','width','maps','uses'],map(int,m))) for m in re.findall(r'zero-eq: event=(\d+) func=(\d+) generation=(\d+) sid=(\d+) node=(\d+) field=(\d+) width=(\d+) maps=(\d+) uses=(\d+)',r.stderr)]
   row['events']=events;targets=target(post,case['target']);row['target_symbols']=[t[0] for t in targets]
   if mode=='fact-before':
    row['optimizer_not_run']=True
    row['ok']=row['ok'] and not events
   if mode in ['proven','fact-after'] and name in ['bintrees_saved','tree_saved']:
    if not targets:raise ValueError('missing recursive target function')
    row['target_decoded_guards']=sum(decoded_guards(body) for _,body in targets)
    row['decoded_recursive_arguments']=sum(len(set(re.findall(r'^\s*(v\d+) = select v\d+, v\d+, v\d+$',body,re.M)) & set(re.findall(r'\bv\d+\b',' '.join(re.findall(r'call %[^\n]+',body))))) for _,body in targets)
    # Real event, successful checker alias transport and real guard rewrite.
    br=subprocess.run([str(a.baseline_honkc.resolve()),*command[1:]],cwd=p,env=env,capture_output=True,text=True,timeout=120)
    (directory/'baseline.stderr.log').write_text(br.stderr);bp,bq=parts(br.stderr)
    assert br.returncode==0 and br.stdout==case['stdout'] and bp==pre,'baseline behavior or before-IR changed'
    # The before/after comparison needs a baseline without the rewrite: one
    # identical to the candidate (the gate's invocation) has no before.
    same=digest(a.baseline_honkc)==digest(a.honkc)
    row['chosen_recursive_uses']=None if same else check_chosen_uses(bq,post,case['target'])
    row['ok']=row['ok'] and len(events)>=2 and sum(e['maps']>0 and e['uses']>0 for e in events)>=2 and row['target_decoded_guards']==0 and row['decoded_recursive_arguments']==0 and (same or len(row['chosen_recursive_uses'])==2)
   if mode=='none':
    br=subprocess.run([str(a.baseline_honkc.resolve()),*command[1:]],cwd=p,env=env,capture_output=True,text=True,timeout=120)
    (directory/'baseline.stderr.log').write_text(br.stderr);bp,bq=parts(br.stderr)
    row['baseline_none_ir_unchanged']=br.returncode==r.returncode and br.stdout==r.stdout and bp==pre and bq==post
    row['ok']=row['ok'] and not events and row['baseline_none_ir_unchanged']
   if a.native:
    kept=re.findall(r'^x64: kept (.+)$',r.stderr,re.M)
    if len(kept)!=1:raise ValueError('missing retained executable')
    binary=Path(kept[0])/'prog';row['binary']=str(binary);row['binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
    if shutil.which('objdump'):
     with (directory/'honk.asm').open('w') as f:subprocess.run(['objdump','-d','-Mintel',str(binary)],stdout=f,check=True)
  except (AssertionError,ValueError,OSError,subprocess.SubprocessError) as e:row.update(ok=False,error=str(e))
  rows.append(row);(a.out/'results.json').write_text(json.dumps(rows,indent=2)+'\n');print(('PASS' if row['ok'] else 'FAIL'),name,mode,flush=True)
  if not row['ok']:raise SystemExit(1)
