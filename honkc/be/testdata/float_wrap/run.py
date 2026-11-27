#!/usr/bin/env python3
"""Exercise wrapping conversions against an integer oracle and inspect native IR."""
import argparse, hashlib, json, math, os, random, re, shutil, struct, subprocess
from pathlib import Path
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--compiler',type=Path,required=True)
ap.add_argument('--source',type=Path,default=Path(__file__).resolve().parents[4])
ap.add_argument('--out',type=Path,required=True)
ap.add_argument('--expect',choices=['baseline','candidate'],default='candidate')
a=ap.parse_args(); out=a.out.resolve();out.mkdir(parents=True,exist_ok=False)
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
rng=random.Random(29663)
values={}
for width,fmt,ifmt in [(64,'d','Q'),(32,'f','I')]:
 bits=[0,1,1<<(width-1)]
 for number in [1.0,128.0,256.0,32768.0,65536.0,2.0**31,2.0**32,2.0**63,2.0**64]:
  b=struct.unpack('<'+ifmt,struct.pack('<'+fmt,number))[0]
  for delta in [-1,0,1]:
   bits.extend([b+delta,(b+delta)|(1<<(width-1))])
 bits += [rng.getrandbits(width) for _ in range(64)]
 vals=[struct.unpack('<'+fmt,struct.pack('<'+ifmt,b))[0] for b in bits]
 vals += [0.5,-0.5,2.5,-2.5,float('inf'),-float('inf'),float('nan')]
 values[width]=vals
kinds=[s+str(w) for w in [8,16,32,64] for s in ['i','u']]
def result(v,kind):
 w=int(kind[1:]); n=(math.trunc(v) if math.isfinite(v) else 0) % (1<<w)
 if kind[0]=='i' and n >= 1<<(w-1):n-=1<<w
 return str(n)
def literal(v):
 if math.isnan(v):return '(0.0 / 0.0)'
 if math.isinf(v):return '(-1.0 / 0.0)' if v<0 else '(1.0 / 0.0)'
 return repr(v)
expected=''.join(' '.join(result(v,k) for k in kinds)+'\n' for vals in values.values() for v in vals)
code='---\nspec: ["docs/design/language/06.3-conversions.md#6.3"]\nexpect: "ok"\nstdout: """\n'+''.join('    '+line+'\n' for line in expected.splitlines())+'    """\n---\nimport std;\nimport os;\nprogram main(args: const u8[:][:]) / { Stdio, Foreign } {\n'
for w,vals in values.items():
 code+=f'    var xs{w}: f{w}[>..] = ['+', '.join(literal(v) for v in vals)+'];\n'
 code+=f'    for v in xs{w} '+ '{ print(f"'+' '.join('{v as! '+k+'}' for k in kinds)+'"); }\n'
code+='}\n'
(out/'wrap.honk').write_text(code);(out/'expected.stdout').write_text(expected)
env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'}
env.update(HONKC_X64_KEEP='1',HONKC_OPT_TRUST='proven',HONKC_IR_DUMP='1',HONKC_OPT_DUMP='1',TMPDIR=str(out))
cmd=[str(a.compiler.resolve()),'run','--backend','x64',str(out/'wrap.honk')]
(out/'input.json').write_text(json.dumps(dict(command=cmd,source=str(a.source.resolve()),compiler_sha256=sha(a.compiler),runner_sha256=sha(__file__),case_sha256=sha(out/'wrap.honk')),indent=2)+'\n')
p=subprocess.run(cmd,cwd=a.source,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=500)
(out/'actual.stdout').write_bytes(p.stdout);(out/'build.log').write_bytes(p.stderr)
assert p.returncode==0,(p.returncode,str(out/'build.log'))
assert p.stdout.decode()==expected,'semantic mismatch'
kept=re.findall(rb'^x64: kept (.+)$',p.stderr,re.M);assert len(kept)==1
binary=Path(os.fsdecode(kept[0]))/'prog';assert binary.resolve().is_relative_to(out)
shutil.copy2(binary,out/'program')
with (out/'program.asm').open('w') as f:subprocess.run(['objdump','-d','-Mintel',out/'program'],stdout=f,check=True)
functions=re.findall(r'^function %s0_main[^\n]*\n[\s\S]*?^}\n',p.stderr.decode(),re.M);assert len(functions)==2,len(functions)
for phase,txt in zip(['before','after'],functions): (out/(phase+'.clif')).write_text(txt)
counts=[len(re.findall(r'fcvt_to_sint\.',txt)) for txt in functions]
record=dict(status='PASS',expect=a.expect,values=sum(map(len,values.values())),outcomes=len(kinds)*sum(map(len,values.values())),conversion_instructions=counts,compiler_sha256=sha(a.compiler),binary_sha256=sha(out/'program'),semantics='Independent Python truncation and integer modulo, including adjacent floating-point boundary values and nonfinite inputs.')
(out/'observation.json').write_text(json.dumps(record,indent=2)+'\n')
assert counts[0]==0 if a.expect=='baseline' else counts[0]>=2,counts
(out/'result.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps(record),flush=True)
