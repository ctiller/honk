#!/usr/bin/env python3
"""Compile-only relative-null diagnostics; JSON never authorizes optimization."""
import argparse,hashlib,json,os,subprocess
from pathlib import Path
ap=argparse.ArgumentParser(description=__doc__)
ap.add_argument('--honkc',type=Path,required=True);ap.add_argument('--baseline-honkc',type=Path,required=True);ap.add_argument('--out',type=Path,required=True)
a=ap.parse_args();a.out.mkdir(parents=True,exist_ok=False);a.out=a.out.resolve();a.honkc=a.honkc.resolve();a.baseline_honkc=a.baseline_honkc.resolve()
here=Path(__file__).resolve().parent;root=Path(__file__).resolve().parents[4];cases=json.loads((here/'expectations.json').read_text());rows=[]
env={k:v for k,v in os.environ.items() if not k.startswith('HONKC_') and k!='HONK_STDLIB'}
quoted=a.out/'quoted"relative.honk';quoted.write_bytes((here/'fixtures/direct.honk').read_bytes());cases['quoted_path']=cases['direct']
stages={'program_tier_admission','lowering_layout_agreement','ir_event_binding','ssa_transport','guard_consumer'}
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def parse(result):
 records=[json.loads(x) for x in result.stdout.splitlines()]
 assert all(isinstance(x,dict) and x.get('schema')=='honk.opt-opportunity.v1' for x in records),'bad JSONL record'
 summary=[x for x in records if x.get('kind')=='summary'];assert len(summary)==1
 opportunities=[x for x in records if x.get('kind')=='opportunity'];assert len(opportunities)+1==len(records)
 return opportunities,summary[0]
def check(name,repeat,source,result,expect):
 assert result.returncode==0,'query failed'
 assert 'MUST_NOT_EXECUTE' not in result.stdout,'input program executed'
 opportunities,summary=parse(result);relative=[x for x in opportunities if x['transform']=='relative_null_guard'];payload=[x for x in opportunities if x['transform']=='payload_copy_view'];stores=[x for x in opportunities if x['transform']=='relative_store_encode_null_mask'];pools=[x for x in opportunities if x['transform']=='pool_origin_reuse']
 assert len(relative)+len(payload)+len(stores)+len(pools)==len(opportunities)
 assert summary['pool_origin_opportunities']==len(pools)
 assert summary['relative_store_opportunities']==len(stores)
 assert summary['opportunities']==len(opportunities)<=256
 assert summary['relative_null_opportunities']==len(relative) and summary['payload_copy_opportunities']==len(payload)
 assert summary['execution']=='none' and summary['full_compilation_validated'] is False
 assert summary['claims_evaluation']=='deferred' and summary['embed_resolution']=='deferred' and summary['global_initializers']=='not_evaluated'
 assert summary['stage']=='post_static_front_opt_bce_pre_evaluation' and summary['row_order']=='payload_then_relative_then_store_then_pool_not_priority'
 assert summary['ranking_basis']=='static_unprofiled_unsorted' and summary['limit']==256
 assert summary['candidate_counts_complete'] is True
 assert summary['omitted_candidates']==sum(summary['omitted_by_transform'].values())==summary['omitted_candidates_lower_bound']
 assert summary['truncated']==(summary['omitted_candidates']>0)
 assert len(relative)>=expect.get('relative_min',0) and len(payload)>=expect.get('payload_min',0)
 for key,got in [('relative_count',len(relative)),('payload_count',len(payload))]:
  if key in expect:assert got==expect[key],(key,got)
 assert summary['omitted_candidates']>=expect.get('omitted_min',0)
 assert len({tuple(x['id']) for x in opportunities})==len(opportunities),'duplicate exact identity'
 for row in relative:
  region=row['region'];assert row['id']==[row['program']['sid'],region['projection'],-1]
  assert row['identity_scope']=='this_frozen_query_only' and row['identity_kind']=='spec_projection'
  assert row['source']['path']==str(source) and row['source']['line']>0 and row['source']['col']>0
  assert all(isinstance(region[k],int) and region[k]>=0 for k in ['projection','object','object_type','structure','instance','field','declaration','storage_type','value_type'])
  assert row['requested_proposition']==dict(kind='zero_equivalence',lhs='loaded_optional_reference',rhs=expect.get('encoding','signed_storage_offset'),condition='valid_storage_at_this_exact_field')
  obligations={x['kind']:x for x in row['obligations']}
  assert set(obligations)==stages|{'semantic_zero_equivalence_plan'}
  assert all(obligations[k]['status']=='not_run' for k in stages),'compile-only query claimed IR/trust validation'
  semantic=obligations['semantic_zero_equivalence_plan']['status'];assert semantic in ['established','unsupported_analysis']
  assert row['missing_evidence']==([] if semantic=='established' else ['supported_independently_checked_core_plan'])
  if 'checked' in expect:assert (semantic=='established')==expect['checked']
  if semantic=='established':assert region['binder']>=0 and row['plan_limitation']=='none' and row['core_plan']['encoding_width'] in [1,2,4,8] and row['core_plan']['field_offset']>=0
  else:assert row['core_plan'] is None
  requests={x['consumer']:x for x in row['rewrite_requests']};assert set(requests)=={'raw_offset_guard','branch_dominated_select_arm'}
  assert requests['raw_offset_guard']['required_proposition']=='zero_equivalence' and requests['raw_offset_guard']['availability']=='implemented'
  assert requests['branch_dominated_select_arm']['required_proposition']=='nonzero_edge_dominates_this_use' and requests['branch_dominated_select_arm']['availability']=='implemented'
  assert requests['branch_dominated_select_arm']['applicability']=='generic_ir_select_use_substitution' and requests['branch_dominated_select_arm']['evidence_basis']=='exact_select_condition_and_dominating_edge'
  assert all(x['eligibility']=='not_run' for x in requests.values())
  assert requests['raw_offset_guard']['ir_event_identity'] is None
  assert requests['branch_dominated_select_arm']['branch_identity'] is None and requests['branch_dominated_select_arm']['use_identity'] is None
  assert row['static_evidence']['guard_uses']=='not_analyzed' and row['analysis_complete'] is False
  assert row['benefit']==dict(kind='unmeasured',measured_samples=0) and row['hotness']=='unknown' and row['ranking_basis']=='static_unprofiled_unsorted'
 for key,field in [('widths','encoding_width'),('offsets','field_offset')]:
  if key in expect:assert set(expect[key])<={r['core_plan'][field] for r in relative if r['core_plan'] is not None}
 assert len({r['region']['instance'] for r in relative})>=expect.get('instances_min',0)
 # Existing payload rows retain their exact schema, IDs and observations.
 base=subprocess.run([str(a.baseline_honkc),'opt-obligations','--json',str(source)],cwd=root,env=env,capture_output=True,text=True,timeout=120)
 (a.out/f'{name}-{repeat}.baseline.stdout.jsonl').write_text(base.stdout);(a.out/f'{name}-{repeat}.baseline.stderr.log').write_text(base.stderr)
 assert base.returncode==0,'baseline query source invalid'
 old,_=parse(base);assert payload==[x for x in old if x['transform']=='payload_copy_view'],'legacy payload row changed'
 return dict(relative=len(relative),payload=len(payload),omitted=summary['omitted_candidates'])
def save():
 (a.out/'results.json').write_text(json.dumps(dict(compiler_sha256=digest(a.honkc),baseline_sha256=digest(a.baseline_honkc),rows=rows),indent=2)+'\n')
for name,expect in cases.items():
 source=quoted if name=='quoted_path' else here/'fixtures'/(name+'.honk');outputs=[]
 for repeat in range(2):
  cmd=[str(a.honkc),'opt-obligations','--json',str(source)];r=subprocess.run(cmd,cwd=root,env=env,capture_output=True,text=True,timeout=120)
  (a.out/f'{name}-{repeat}.stdout.jsonl').write_text(r.stdout);(a.out/f'{name}-{repeat}.stderr.log').write_text(r.stderr)
  row=dict(name=name,repeat=repeat,source_sha256=digest(source),command=cmd,status=r.returncode)
  try:row.update(check(name,repeat,source,r,expect),ok=True)
  except (AssertionError,KeyError,TypeError,ValueError,AttributeError) as e:row.update(ok=False,error=str(e))
  rows.append(row);save();print('PASS' if row['ok'] else 'FAIL',name,repeat,row.get('error',''),flush=True)
  if not row['ok']:raise SystemExit(1)
  outputs.append(r.stdout)
 assert outputs[0]==outputs[1],name+' nondeterministic'
print('PASS',len(cases)*2,'queries, exact determinism and legacy-row compatibility',flush=True)
