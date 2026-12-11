import re, json, sys
lines = open('BRIEF.md', encoding='utf-8').read().split('\n')
start = next(i for i,l in enumerate(lines) if l.startswith('## 7. Canonical audit question bank'))
end = next(i for i,l in enumerate(lines) if l.startswith('## 8. Final completion gate'))
CATS = {
 1:"Product boundary and value proposition",
 2:"Capability architecture and MCP surface design",
 3:"Source integration and data acquisition",
 4:"Canonical data model and semantic interoperability",
 5:"Data quality, provenance, temporal meaning, and usage rights",
 6:"Data representation, query model, and analytical execution",
 7:"Workflow orchestration, results, and failure semantics",
 8:"MCP protocol, client interoperability, and developer experience",
 9:"Evolution, versioning, and extensibility",
 10:"Commercial access, entitlements, and usage accounting",
 11:"Security architecture",
 12:"Performance architecture",
}
cat=None; sub=None; tunisia=False; qs=[]
for l in lines[start:end]:
    m = re.match(r'^#{1,2} (\d+)\. (.+)$', l)
    if m and int(m.group(1)) in CATS and not tunisia:
        cat=int(m.group(1)); sub=None; continue
    if l.startswith('## Tunisia-specific assessment questions'):
        tunisia=True; continue
    m = re.match(r'^### Primary owner: Category (\d+)', l)
    if m:
        cat=int(m.group(1)); sub="Tunisia-specific supplement"; continue
    m = re.match(r'^#{2,3} (\d+\.\d+) (.+)$', l)
    if m and not tunisia:
        sub=f"{m.group(1)} {m.group(2)}"; continue
    m = re.match(r'^\d+\. \*\*(Q\d{3})\.\*\* (.+)$', l)
    if m:
        qs.append(dict(question_id=m.group(1), category_number=cat, primary_category=f"{cat}. {CATS[cat]}", subcategory=sub, question=m.group(2).strip()))
ids=[q['question_id'] for q in qs]
assert len(qs)==252 and len(set(ids))==252, len(qs)
assert sorted(ids)==[f"Q{i:03d}" for i in range(1,253)]
json.dump(qs, open('questions.json','w',encoding='utf-8'), ensure_ascii=False, indent=1)
from collections import Counter
print(Counter(q['category_number'] for q in qs))
for q in qs:
    if q['question_id'] in ('Q001','Q112','Q175','Q239','Q247','Q248','Q251','Q252'): print(q['question_id'], q['primary_category'], '|', q['subcategory'])
