#!/usr/bin/env python3
"""Check source spans against reviewed rejection tokens and valid neighbors."""
import argparse, hashlib, json, os, re, subprocess
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[4])
p.add_argument('--honkc', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
a=p.parse_args();repo=a.repo.resolve();compiler=a.honkc.resolve();out=a.out.resolve()
out.mkdir(parents=True,exist_ok=False)
env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_')}
env['HONK_STDLIB']=str(repo/'stdlib')
rows=[]
def run(name,text,token,message):
 source=out/(name+'.honk');source.write_text(text)
 expected=None
 if token:
  matches=[(i+1,line.index(token)+1) for i,line in enumerate(text.splitlines()) if token in line]
  assert len(matches)==1,(name,matches)
  expected=matches[0]
 command=[str(compiler),'check',str(source)]
 result=subprocess.run(command,cwd=repo,env=env,capture_output=True,text=True,timeout=60)
 (out/(name+'.stdout')).write_text(result.stdout);(out/(name+'.stderr')).write_text(result.stderr)
 loc=re.search(r':(\d+):(\d+): (?:error: )?'+re.escape(message),result.stderr) if token else None
 actual=tuple(map(int,loc.groups())) if loc else None
 ok=result.returncode==(1 if token else 0) and (actual==expected if token else True)
 rows.append(dict(name=name,status=result.returncode,expected=expected,actual=actual,message=message,ok=ok,command=command,source_sha256=hashlib.sha256(source.read_bytes()).hexdigest()))
 print(('PASS ' if ok else 'FAIL ')+name,flush=True)
 (out/'result.json').write_text(json.dumps(dict(compiler=str(compiler),compiler_sha256=hashlib.sha256(compiler.read_bytes()).hexdigest(),rows=rows),indent=2)+'\n')
excl=(repo/'tests/errors_tc/excl_method_receiver_nested_shrink_reject.honk').read_text()
method=(repo/'tests/errors_tc/param_default_effect_unhandled_method_reject.honk').read_text()
# Variants preserve the reviewed rejection and move its named source token.
for indent in [0,4,12]:
 old='    (excl a).g();'
 assert old in excl
 new=' '*indent+'((excl a)).g();'
 run('exclusive_'+str(indent),excl.replace(old,new),'excl a)).g()', 'cannot call g: it shrinks a while r is still used')
for value in ['1','123','98765']:
 assert 'return 1.take();' in method
 text=method.replace('return 1.take();','return '+value+'.take();')
 run('method_'+value,text,value+'.take();','unhandled capability Value in call to take')
# These reviewed diagnostics name the borrowed operand, not its lend marker.
for kind in ['let','var']:
 path='tests/errors_tc/excl_borrow_'+kind+'_alias_escape_reject.honk'
 run('alias_escape_'+kind,(repo/path).read_text(),'c;', 'a borrow of the excl parameter cfg cannot escape')
for path in ['tests/lifetimes/nested_excl_parameter_shrink_ok.honk','tests/effects/param_default_effects_ok.honk']:
 run(Path(path).stem,(repo/path).read_text(),None,'')
print(str(sum(r['ok'] for r in rows))+'/'+str(len(rows))+' expected outcomes',flush=True)
raise SystemExit(int(any(not r['ok'] for r in rows)))
