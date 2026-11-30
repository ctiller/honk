#!/usr/bin/env python3
"""Check real admitted store proofs, populated opt-in corruptions and execution."""
from pathlib import Path
import argparse,hashlib,json,os,re,shutil,subprocess
ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--honkc',type=Path,required=True);ap.add_argument('--baseline-honkc',type=Path,required=True);ap.add_argument('--out',type=Path,required=True);ap.add_argument('--backends',default='ir,x64');a=ap.parse_args();a.out=a.out.resolve();shutil.rmtree(a.out,ignore_errors=True);a.out.mkdir(parents=True);a.honkc=a.honkc.resolve();a.baseline_honkc=a.baseline_honkc.resolve()
here=Path(__file__).resolve().parent;root=here.parents[3];cases=json.loads((here/'cases.json').read_text());required={'construct':1,'rebind':2,'self_zero':1,'offset_fit':1,'widths':4};rows=[]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def modules(text):
 starts=[x.start() for x in re.finditer(r'^data %gs_stacks ',text,re.M)];assert starts,'missing IR dump';return text[starts[0]:starts[1]] if len(starts)>1 else text[starts[0]:],text[starts[-1]:]
def witnesses(text):
 return len(re.findall(r'v\d+ ! range\(0, 0\) (?:proven|fuzz|sorry) = icmp eq v\d+, v\d+',text))
def masks(text):
 found=[]
 for symbol,body in re.findall(r'^function %([^ (]+)[^\n]*\n(.*?^})',text,re.M|re.S):
  defs=dict(re.findall(r'^\s*(v\d+)(?: ! [^=\n]+)? = ([^\n]+)$',body,re.M))
  for v,rhs in defs.items():
   sel=re.fullmatch(r'select (v\d+), (v\d+), (v\d+)',rhs)
   if not sel:continue
   flag,zero,off=sel.groups();sub=re.fullmatch(r'isub (v\d+), (v\d+)',defs.get(off,''));cmp=re.fullmatch(r'icmp eq (v\d+), (v\d+)',defs.get(flag,''))
   if sub and cmp and sub[1]==cmp[1] and defs.get(zero)==defs.get(cmp[2])=='iconst.i64 0':found.append(dict(symbol=symbol,selected=v,offset=off))
 return found
for name,case in cases.items():
 for backend in a.backends.split(','):
  for mode in (['proven','none','fact-before','fact-after'] if backend=='ir' else ['proven','none']):
   label=name+'-'+backend+'-'+mode;directory=a.out/label;directory.mkdir();env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'};env.update(HONKC_IR_DUMP='1',HONKC_OPT_DUMP='1',HONKC_NONNULL_STORE_AUDIT='1',TMPDIR=str(directory))
   if mode=='fact-before':env['HONKC_FACT_CHECK']='1'
   if mode=='fact-after':env['HONKC_FACT_CHECK']='after'
   command=[str(a.honkc),'run','--backend',backend,'-O0' if mode=='none' else '-O1',str(here/(name+'.honk'))];r=subprocess.run(command,cwd=root,env=env,capture_output=True,text=True,timeout=120);(directory/'stdout.log').write_text(r.stdout);(directory/'stderr.log').write_text(r.stderr);row=dict(case=name,backend=backend,mode=mode,status=r.returncode,stdout=r.stdout,command=command,source_sha256=digest(here/(name+'.honk')))
   try:
    assert r.returncode==(70 if case['kind']=='trap' else 0),'execution failed/trap changed';assert r.stdout==case['stdout'],'behavior oracle changed'
    if case['kind']=='trap':
     message={'self_zero':'non-null relative reference encodes as null','offset_fit':'relative reference offset overflow'}[name]
     assert len(re.findall(r'^honk runtime error: '+re.escape(message)+r' \('+re.escape(str(here/(name+'.honk')))+r':\d+\)$',r.stderr,re.M))==1,'wrong trap diagnostic'
    pre,post=modules(r.stderr);count=witnesses(pre);row.update(witnesses=count,pre_masks=len(masks(pre)),post_masks=len(masks(post)))
    assert count==(required.get(name,0) if mode!='none' else 0),'positive audit not exercised or fallback admitted'
    if name in required and mode in ['proven','fact-after']:
     assert masks(pre),'no populated original mask';assert not masks(post),'checked encode mask was not consumed'
     assert 'isub ' in post,'offset arithmetic disappeared'
    if mode=='none' or name not in required:
     control_env={k:v for k,v in env.items() if k!='HONKC_NONNULL_STORE_AUDIT'};base=subprocess.run([str(a.baseline_honkc),*command[1:]],cwd=root,env=control_env,capture_output=True,text=True,timeout=120);(directory/'baseline.stderr.log').write_text(base.stderr)
     assert (r.returncode,r.stdout)==(base.returncode,base.stdout),'trust-none/fallback runtime changed'
     # Native traps contain random temp paths and ASLR frame addresses.
     # Preserve exact IR and diagnostics, and compare frame offsets separately.
     def stable_stderr(text):
      pattern='^'+re.escape(str(directory))+r'/honkc-x64-[0-9a-f]{8}-[0-9]+-[0-9]+/prog\(\+0x([0-9a-f]+)\) \[0x[0-9a-f]+\]$'
      return re.sub(pattern,r'<native frame +0x\1>',text,flags=re.M)
     assert stable_stderr(r.stderr)==stable_stderr(base.stderr),'trust-none/fallback IR, diagnostic or frame offsets changed'
     row['baseline_none_or_fallback_exact_except_native_frame_paths_and_aslr']=True
    row['ok']=True
   except (AssertionError,KeyError,ValueError) as e:row.update(ok=False,error=str(e))
   rows.append(row);(a.out/'results.json').write_text(json.dumps(dict(compiler_sha256=digest(a.honkc),baseline_sha256=digest(a.baseline_honkc),rows=rows),indent=2)+'\n');print('PASS' if row['ok'] else 'FAIL',label,row.get('error',''),flush=True)
   if not row['ok']:raise SystemExit(1)
print('PASS',len(rows),'store proof/runtime controls',flush=True)
