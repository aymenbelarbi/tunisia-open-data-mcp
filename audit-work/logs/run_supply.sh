#!/usr/bin/env bash
L=/tmp/claude-0/s/915362962993/scratchpad/audit/logs
until grep -q '^DONE' $L/SUMMARY.txt 2>/dev/null; do sleep 20; done
cd /home/user/tn-gov-data-mcp
export CARGO_TARGET_DIR=/tmp/claude-0/s/915362962993/scratchpad/tooltarget
( cargo install --locked cargo-audit ) > $L/install_audit.log 2>&1; echo "install cargo-audit exit=$?" >> $L/SUMMARY.txt
( cargo audit ) > $L/cargo_audit.log 2>&1; echo "cargo audit exit=$?" >> $L/SUMMARY.txt
( cargo install --locked cargo-deny ) > $L/install_deny.log 2>&1; echo "install cargo-deny exit=$?" >> $L/SUMMARY.txt
( cargo deny check ) > $L/cargo_deny.log 2>&1; echo "cargo deny check exit=$?" >> $L/SUMMARY.txt
( cargo update --dry-run --locked 2>&1 || cargo update --dry-run ) > $L/cargo_update_dryrun.log 2>&1; echo "cargo update --dry-run exit=$?" >> $L/SUMMARY.txt
rm -rf /tmp/claude-0/s/915362962993/scratchpad/tooltarget
echo "SUPPLY_DONE $(date -u +%FT%TZ)" >> $L/SUMMARY.txt
