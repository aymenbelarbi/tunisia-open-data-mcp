import json,glob,collections
recs={}
for f in sorted(glob.glob('answers/C*.json')):
  if 'verified' in f: continue
  for r in json.load(open(f))['records']: recs[r['question_id']]=(f,r)
qs=json.load(open('questions.json'))
for cat in (11,12):
  ids=[q['question_id'] for q in qs if q['category_number']==cat]
  print('cat',cat,len(ids), ids[0], ids[-1], [i for i in ids if not (ids[0]<=i<=ids[-1])])
  for k in ('decision_status','implementation_status','evidence_status'):
    c=collections.Counter(recs[i][1][k] for i in ids); print(' ',k,dict(c))
  for k in ('decision_status','implementation_status','evidence_status'):
    for i in ids:
      v=recs[i][1][k]
      if v in ('IMPLEMENTED','NOT_APPLICABLE','INSUFFICIENT_EVIDENCE','CONFLICTING','DECIDED') : print('   ',i,k,v)
import re
print('-----tokens')
gaps={g['gap_id']:g for g in json.load(open('synth/gaps.json'))} if isinstance(json.load(open('synth/gaps.json')),list) else None
if gaps is None:
  gj=json.load(open('synth/gaps.json')); print(type(gj), list(gj.keys())[:5])
ra=json.load(open('synth/review_all.json'))
s=json.dumps(ra)
qids={q['question_id'] for q in qs}
import os
for fn in ('synth/category/11.md','synth/category/12.md'):
  t=open(fn).read()
  print('==',fn)
  for tok in sorted(set(re.findall(r'\[\[([^\]]+)\]\]',t))):
    if tok.startswith('Q'):
      if tok not in qids: print('BAD Q',tok)
    elif tok.startswith('G-'):
      if tok not in gaps: print('BAD G',tok)
    elif tok.startswith('CR:') or tok.startswith('TD:'):
      if '"%s"'%tok[3:] not in s: print('BAD CR/TD',tok)
    elif tok.startswith('#'): pass
    else: print('OTHER',tok)
  # decisions table rows
  sect=t.split('## Decisions required')[1].split('## Validation')[0]
  for line in sect.splitlines():
    if line.startswith('|') and '[[Q' in line:
      cells=line.split('|')
      q=re.findall(r'Q\d+',cells[3]); g=re.findall(r'G-Q\d+-\d+',cells[4])
      ds={x:recs[x][1]['decision_status'] for x in q}
      gq={x:(gaps[x]['question_id'],gaps[x]['owner_role'],gaps[x]['type']) for x in g if x in gaps}
      print(cells[1].strip()[:60],'|',cells[2].strip(),'|',ds,'|',gq)
