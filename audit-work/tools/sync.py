#!/usr/bin/env python3
"""Mirror the audit working directory between the scratchpad and the repository.
  sync.py to-repo   <scratchpad_dir> <repo_audit_work_dir>   (agent markdown is stored as *.md.txt; extraneous files in the target are removed)
  sync.py from-repo <repo_audit_work_dir> <scratchpad_dir>   (*.md.txt is restored to *.md; nothing is deleted)
"""
import os, shutil, sys, fnmatch, filecmp
mode, src, dst = sys.argv[1], sys.argv[2].rstrip('/'), sys.argv[3].rstrip('/')
EXCLUDE_DIRS = {'scratch', '__pycache__'}
EXCLUDE_FILES = ['existing_issues.json', 'issues_p*.json', 'existing_issues_open.md', '.status_table.txt', 'install_*.log', 'cargo_deny.log', '*.pyc']
def excluded(name): return any(fnmatch.fnmatch(name, p) for p in EXCLUDE_FILES)
wanted = set()
for root, dirs, files in os.walk(src):
    dirs[:] = [d for d in dirs if d not in EXCLUDE_DIRS]
    rel = os.path.relpath(root, src)
    for f in files:
        if mode == 'to-repo' and excluded(f): continue
        s = os.path.join(root, f)
        name = f
        if mode == 'to-repo' and f.endswith('.md') and not (rel == '.' and f == 'STATUS.md'): name = f + '.txt'
        if mode == 'from-repo' and f.endswith('.md.txt'): name = f[:-4]
        d = os.path.normpath(os.path.join(dst, rel, name))
        wanted.add(d)
        os.makedirs(os.path.dirname(d), exist_ok=True)
        if not (os.path.exists(d) and filecmp.cmp(s, d, shallow=False)):
            shutil.copy2(s, d)
if mode == 'to-repo':
    for root, dirs, files in os.walk(dst, topdown=False):
        for f in files:
            p = os.path.normpath(os.path.join(root, f))
            if p not in wanted and not f.endswith('.tail.log'): os.remove(p)
        if root != dst and not os.listdir(root): os.rmdir(root)
print(f"{mode}: {len(wanted)} files")
