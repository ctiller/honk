import argparse,hashlib,json,os,subprocess,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--honkc',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();a.out.mkdir(parents=True,exist_ok=False)
r=Path(__file__).resolve().parent;repo=r.parents[3];compiler=a.honkc.resolve();rows=[]
env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_')}
for case in json.loads((r/'cases.json').read_text()):
 source=(repo if case['file'].startswith('tests/') else r)/case['file'];start=time.monotonic();proc=subprocess.run([str(compiler), 'check', "--stdlib", str(repo / "stdlib"), str(source)],cwd=repo,env=env,capture_output=True,text=True)
 ok=(proc.returncode==0) if case['expect_ok'] else proc.returncode==1 and case['reject_contains'] in proc.stdout+proc.stderr
 runtime=[]
 if ok and case['expect_ok']:
  for backend in ['c','x64']:
   command=[str(compiler),'run','--stdlib',str(repo/'stdlib')]+([] if backend=='c' else ['--backend','x64'])+[str(source)]
   run=subprocess.run(command,cwd=repo,env=env,capture_output=True,text=True);good=run.returncode==0 and run.stdout==case['stdout'];ok=ok and good
   runtime.append(dict(backend=backend,status=run.returncode,stdout=run.stdout,stderr=run.stderr,ok=good))
 row={**case,'status':proc.returncode,'ok':ok,'stdout':proc.stdout,'stderr':proc.stderr,'runtime':runtime,'seconds':time.monotonic()-start,'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest()};rows.append(row);print(case['file'],proc.returncode,'PASS' if ok else 'FAIL',flush=True)
(a.out/'results.json').write_text(json.dumps({'compiler':str(compiler),'compiler_sha256':hashlib.sha256(compiler.read_bytes()).hexdigest(),'passed':sum(x['ok'] for x in rows),'failed':sum(not x['ok'] for x in rows),'rows':rows},indent=2)+'\n')
raise SystemExit(int(any(not x['ok'] for x in rows)))
