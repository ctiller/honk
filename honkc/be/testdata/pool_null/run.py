"""Raw pool-like arithmetic retains null behavior without a typed proof."""
from pathlib import Path
import argparse,json,os,subprocess
p=argparse.ArgumentParser();p.add_argument('--compiler',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
a.out.mkdir(parents=True,exist_ok=False);a.out=a.out.resolve();here=Path(__file__).resolve().parent;root=here.parents[3];env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'}
def run(name,command):
 command=list(map(str,command));q=subprocess.run(command,cwd=root,env=env,capture_output=True,text=True)
 (a.out/(name+'.command.json')).write_text(json.dumps(command)+'\n');(a.out/(name+'.stdout')).write_text(q.stdout);(a.out/(name+'.stderr')).write_text(q.stderr)
 assert q.returncode==0,(name,q.stdout,q.stderr);return q.stdout
opt=a.out/'optimized';opt.mkdir();dest=opt/'raw_decode.clif'
run('optimize',[a.compiler,'run',here/'optimize.honk','--',here/'raw_decode.clif',dest])
comments='\n'.join(x for x in (here/'raw_decode.clif').read_text().splitlines() if x.startswith(';'))
dest.write_text(comments+'\n'+dest.read_text())
for name,directory in [('original',here),('optimized',opt)]:
 out=run(name,[a.compiler,'run','honkc/be/x64/isel_test.honk','--',directory])
 assert '24 runs (0 interpreter-only), 96 native outcomes compared, 0 modules failed' in out,out
(a.out/'result.json').write_text(json.dumps(dict(status='PASS',native_outcomes=96,raw_ir_proof_events=0))+'\n')
