#!/usr/bin/env python3
"""Check compile-only store requests, exact identities, compatibility and shared cap."""
from pathlib import Path
import argparse,hashlib,json,os,subprocess
ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--honkc',type=Path,required=True);ap.add_argument('--baseline-honkc',type=Path,required=True);ap.add_argument('--out',type=Path,required=True);a=ap.parse_args();a.out=a.out.resolve();a.out.mkdir(parents=True,exist_ok=False);here=Path(__file__).resolve().parent;root=here.parents[3];rows=[];env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'}
counts={'construct':1,'optional':2,'rebind':2,'call_effect':1,'self_zero':1,'offset_fit':1,'narrowed_optional':1,'widths':4};checked={'construct','rebind','self_zero','offset_fit','widths'}
source=a.out/'capped.honk';source.write_text('struct N { value:i64, next:N&<u32>? }\nfn main() {\nvar pool:N[>..]=[];\nlet a: N& = pool.push(N{value:1,next:null});\n'+''.join('pool.push(N{value:0,next:a});\n' for _ in range(300))+'}\n');paths={name:here/(name+'.honk') for name in counts};paths['capped']=source
for name,source in paths.items():
 outputs=[]
 for repeat in range(2):
  cmd=[str(a.honkc.resolve()),'opt-obligations','--json',str(source)];r=subprocess.run(cmd,cwd=root,env=env,capture_output=True,text=True,timeout=120);label=name+'-'+str(repeat);(a.out/(label+'.stdout.jsonl')).write_text(r.stdout);(a.out/(label+'.stderr.log')).write_text(r.stderr);row=dict(case=name,repeat=repeat,command=cmd,status=r.returncode,source_sha256=hashlib.sha256(source.read_bytes()).hexdigest())
  try:
   assert r.returncode==0,'query failed';records=[json.loads(line) for line in r.stdout.splitlines()];assert all(x['schema']=='honk.opt-opportunity.v1' for x in records);summary=records[-1];assert summary['kind']=='summary';ops=records[:-1];stores=[x for x in ops if x['transform']=='relative_store_encode_null_mask'];assert summary['opportunities']==len(ops)<=256;assert summary['relative_store_opportunities']==len(stores);assert summary['execution']=='none' and summary['full_compilation_validated'] is False;assert summary['row_order']=='payload_then_relative_then_store_not_priority';assert summary['candidate_counts_complete'] is True;assert summary['omitted_candidates']==sum(summary['omitted_by_transform'].values());assert len({tuple(x['id']) for x in ops})==len(ops)
   if name=='capped':assert len(stores)==256 and summary['omitted_by_transform']['relative_store_encode_null_mask']==44 and summary['truncated'] is True
   else:assert len(stores)==counts[name]
   for x in stores:
    region=x['region'];assert x['id']==[x['program']['sid'],region['store_context'],region['field']];assert x['identity_scope']=='this_frozen_query_only' and x['identity_kind']=='spec_store_field_rhs';assert x['source']['path']==str(source) and x['source']['line']>0 and x['source']['col']>0;assert all(region[k]>=0 for k in ['store_context','rhs','field','declaration','storage_type']);assert x['requested_proposition']['kind']=='nonzero_evaluated_reference';ob={o['kind']:o for o in x['obligations']};assert set(ob)=={'semantic_nonnull_source_plan','program_tier_admission','owned_source_slot_layout','exact_store_ir_binding','pinned_select_consumer'};status=ob.pop('semantic_nonnull_source_plan')['status'];assert status==('established' if name in checked or name=='capped' else 'unsupported_analysis');assert all(o['status']=='not_run' for o in ob.values());assert x['missing_evidence']==([] if status=='established' else ['supported_independently_checked_nonnull_source_plan']);request,=x['rewrite_requests'];assert request['consumer']=='checked_pinned_select' and request['eligibility']=='not_run' and request['ir_event_identity'] is None;assert x['ranking_basis']=='static_unprofiled_unsorted' and x['hotness']=='unknown' and x['benefit']==dict(kind='unmeasured',measured_samples=0)
   if name!='capped':
    baseline=subprocess.run([str(a.baseline_honkc.resolve()),*cmd[1:]],cwd=root,env=env,capture_output=True,text=True,timeout=120);(a.out/(label+'.baseline.stdout.jsonl')).write_text(baseline.stdout);(a.out/(label+'.baseline.stderr.log')).write_text(baseline.stderr);assert baseline.returncode==0;old=[json.loads(line) for line in baseline.stdout.splitlines()];# These two fixture projections are assignment places, not decoded reads.
    places={(line,col) for line,text in enumerate(source.read_text().splitlines(),1) for col in [text.find('.next .=')+1] if col>0}
    is_place=lambda x:x['transform']=='relative_null_guard' and (x['source']['line'],x['source']['col']) in places
    assert not any(is_place(x) for x in ops),'assignment place reported as read'
    assert ops==[x for x in old if x['kind']=='opportunity' and not is_place(x)],'read, store or payload rows changed'
   row.update(ok=True,stores=len(stores));outputs.append(r.stdout)
  except (AssertionError,KeyError,ValueError,TypeError) as e:row.update(ok=False,error=str(e))
  rows.append(row);(a.out/'results.json').write_text(json.dumps(rows,indent=2)+'\n');print('PASS' if row['ok'] else 'FAIL',label,row.get('error',''),flush=True)
  if not row['ok']:raise SystemExit(1)
 assert outputs[0]==outputs[1],'query nondeterministic'
print('PASS',len(rows),'store queries',flush=True)
