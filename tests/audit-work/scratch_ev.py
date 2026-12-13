import json,glob,sys
R={}
for f in glob.glob('answers/C*.json'):
    if 'verified' in f: continue
    d=json.load(open(f)); recs=d['records']
    if isinstance(recs,dict): recs=list(recs.values())
    for r in recs: R[r['question_id']]=r
for q in sys.argv[1:]:
    r=R[q]; print('##',q)
    for e in (r.get('evidence') or [])[:5]:
        print('  ',e.get('ref'),'::',(e.get('note') or '')[:150])
