#!/usr/bin/env python3
"""Focused x64 correctness and before/after IR artifacts; no timing benchmark."""
import argparse, hashlib, json, re, shutil, subprocess
from pathlib import Path
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--honkc',required=True,type=Path)
ap.add_argument('--baseline-honkc',type=Path)
ap.add_argument('--repo-root',type=Path,default=Path(__file__).resolve().parents[4])
ap.add_argument('--out',required=True,type=Path)

a=ap.parse_args();a.out.mkdir(parents=True,exist_ok=False)
here=Path(__file__).resolve().parent
cases={'direct_field':('0\n1\n','positive'),'direct_deref':('-1\n7\n','positive'),'widths':('0\n1\n'*4,'positive'),
       'local_link_fallback':('0\n1\n','any'),'evaluation_once_fallback':('0\n1\n2\n','any'),
       'pool_fallback':('0\n1\n','positive')}
cases.update({
    'pool_rebound': ('7\n11\n13\n2\n1\n', 'positive'),
    'pool_effectful_receiver': ('0\n1\n2\n', 'any'),
    'pool_direct': ('0\n1\n', 'positive'),
    'pool_copied': ('0\n1\n', 'positive'),
    **{f'pool_copied_u{bits}': ('-1\n7\n', 'positive') for bits in (8,16,32,64)},
})
pattern=re.compile(r'(?P<f>v\d+) ! range\(0, 0\) (?:proven|fuzz|sorry) = icmp ne v\d+, v\d+\n\s*v\d+ = select (?P=f), v\d+, v\d+')
rows=[]
def ir_parts(stderr):
 starts=[m.start() for m in re.finditer(r'^data %gs_stacks ',stderr,re.M)]
 if len(starts)!=2:raise ValueError('expected exactly pre-opt and post-opt IR dumps, got '+str(len(starts)))
 return stderr[starts[0]:starts[1]],stderr[starts[1]:]
for name,(expected,coverage) in cases.items():
 for mode in ['proven','none']:
  label=name+'-'+mode;tmp=a.out/label;tmp.mkdir()
  binary=tmp.resolve()/'prog'
  cmd=[str(a.honkc.resolve()),'build','--trust=unverified','--stdlib',str(a.repo_root.resolve()/'stdlib'),'--ir-dump','--opt-dump',
       '--backend','x64','-O1' if mode=='proven' else '-O0','-o',str(binary),str(here/(name+'.honk'))]
  built=subprocess.run(cmd,cwd=a.repo_root,capture_output=True,text=True,timeout=120)
  if built.returncode==0:p=subprocess.run([str(binary)],cwd=a.repo_root,capture_output=True,text=True,timeout=120)
  else:p=built
  (tmp/'build.stderr.log').write_text(built.stderr);(tmp/'stderr.log').write_text(p.stderr);(tmp/'stdout.log').write_text(p.stdout)
  row=dict(case=name,mode=mode,status=p.returncode,stdout=p.stdout,expected=expected,command=cmd)
  try:
   pre,post=ir_parts(built.stderr)
   (tmp/'before.clif').write_text(pre);(tmp/'after.clif').write_text(post)
   row['witnesses']=len(pattern.findall(pre));row['remaining_bridges']=len(pattern.findall(post))
   covered=row['witnesses']>0 if mode=='proven' and coverage=='positive' else row['witnesses']==0 if mode=='none' or coverage=='zero' else True
   row['ok']=p.returncode==0 and p.stdout==expected and covered
   row['all_bridges_consumed']=row['remaining_bridges']==0
   # Independently identify original nullable decodes, then their pointer
   # comparisons; disappearing bridge syntax alone is insufficient.
   decoded=set()
   for match in re.finditer(r'(?P<eq>v\d+) = icmp eq v\d+, v\d+\n(?:[^\n]*\n){0,2}\s*(?P<value>v\d+) = select (?P=eq), v\d+, v\d+',post):
    decoded.add(match.group('value'))
   row['remaining_decoded_truth_tests']=sum(len(re.findall(r'icmp ne '+re.escape(v)+r', v\d+\b',post)) for v in decoded)
   if mode=='proven' and coverage=='positive':
    row['ok']=row['ok'] and row['all_bridges_consumed']
    if name in ('direct_field','widths'):row['ok']=row['ok'] and row['remaining_decoded_truth_tests']==0
   row['binary']=str(binary);row['binary_sha256']=hashlib.sha256(binary.read_bytes()).hexdigest()
   if shutil.which('objdump'):
    with (tmp/'candidate.asm').open('w') as f:subprocess.run(['objdump','-d','-Mintel',str(binary)],stdout=f,check=True)
   if mode=='none' and a.baseline_honkc:
    bbinary=tmp.resolve()/'baseline-prog'
    base=subprocess.run([str(a.baseline_honkc.resolve()),*cmd[1:-2],str(bbinary),cmd[-1]],cwd=a.repo_root,capture_output=True,text=True,timeout=120)
    (tmp/'baseline.stderr.log').write_text(base.stderr)
    bpre,bpost=ir_parts(base.stderr)
    bout=subprocess.run([str(bbinary)],cwd=a.repo_root,capture_output=True,text=True,timeout=120) if base.returncode==0 else base
    row['baseline_none_ir_unchanged']=bout.returncode==p.returncode and bout.stdout==p.stdout and bpre==pre and bpost==post
    row['ok']=row['ok'] and row['baseline_none_ir_unchanged']
  except (ValueError,OSError,subprocess.CalledProcessError) as e:row.update(ok=False,error=str(e))
  rows.append(row);(a.out/'results.json').write_text(json.dumps(rows,indent=2)+'\n')
  print(('PASS' if row['ok'] else 'FAIL'),label,'witnesses',row.get('witnesses'),flush=True)
  if not row['ok']:raise SystemExit(1)
