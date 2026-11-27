#!/usr/bin/env python3
"""Nominal defaults, inference, capture identity and clone invariants."""
from pathlib import Path
import argparse,json,subprocess,sys,tempfile
p=argparse.ArgumentParser();p.add_argument('--honkc',type=Path,required=True);p.add_argument('--out',type=Path);p.add_argument('--repo',type=Path);a=p.parse_args()
here=Path(__file__).resolve().parent;repo=a.repo.resolve() if a.repo else here.parents[3]
out=a.out.resolve() if a.out else Path(tempfile.mkdtemp(prefix='honk-nominal-defaults-'))
if a.out:out.mkdir(parents=True,exist_ok=False)
rows=[]
for group in ['arguments','enum_constants','component']:
 result=subprocess.run([sys.executable,str(here/group/'run.py'),'--repo',str(repo),'--honkc',str(a.honkc.resolve()),'--out',str(out/group)])
 rows.append(dict(name=group,status=result.returncode));(out/'steps.json').write_text(json.dumps(rows,indent=2)+'\n')
sys.exit(any(row['status'] for row in rows))
