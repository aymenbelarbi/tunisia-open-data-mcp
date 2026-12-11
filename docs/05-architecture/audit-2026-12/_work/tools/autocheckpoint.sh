#!/usr/bin/env bash
# Checkpoint the scratchpad to the branch every INTERVAL seconds, but only when an output changed.
# Start: nohup tools/autocheckpoint.sh >/dev/null 2>&1 &     Stop: touch <scratchpad>/.stop-autocheckpoint
A=/tmp/claude-0/s/915362962993/scratchpad/audit
S=/tmp/claude-0/s/915362962993/scratchpad
INTERVAL=${INTERVAL:-480}
fingerprint() { (cd "$A" && find maps review research answers synth gh workflows tools -type f ! -name '*.pyc' -printf '%p %s %T@\n' 2>/dev/null | sort | sha1sum | cut -d' ' -f1); }
last=""
echo $$ > "$S/.autocheckpoint.pid"
while [ ! -e "$S/.stop-autocheckpoint" ]; do
  now=$(fingerprint)
  if [ "$now" != "$last" ]; then
    summary=$(python3 "$A/tools/status.py" --json 2>/dev/null | python3 -c "
import json,sys
s=json.load(sys.stdin)
u=s['units']; x=s['sweeps']
d=lambda v: v.startswith('done')
print('units analysed %d/13, verified %d/13; sweeps %d/5 (verified %d/5); research %d/4; answer files %d' % (
 sum(d(v['map']) and d(v['review']) for v in u.values()), sum(d(v['verify']) for v in u.values()),
 sum(d(v['review']) for v in x.values()), sum(d(v['verify']) for v in x.values()),
 sum(d(v) for v in s['research'].values()), len(s['answers'])))" 2>/dev/null)
    "$A/tools/checkpoint.sh" "periodic — ${summary:-state changed}" >> "$S/.autocheckpoint.log" 2>&1 && last=$now
  fi
  date -u +%FT%TZ > "$S/.autocheckpoint.heartbeat"
  sleep "$INTERVAL"
done
rm -f "$S/.autocheckpoint.pid"
