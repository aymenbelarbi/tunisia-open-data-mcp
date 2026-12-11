#!/usr/bin/env bash
L=/tmp/claude-0/s/915362962993/scratchpad/audit/logs
cd /home/user/tn-gov-data-mcp
export CARGO_TARGET_DIR=/tmp/claude-0/s/915362962993/scratchpad/tooltarget
( cargo install --locked cargo-deny --version 0.21.0 ) > $L/install_deny.log 2>&1; echo "install cargo-deny@0.21.0 exit=$?" >> $L/SUMMARY.txt
( cargo deny check ) > $L/cargo_deny.log 2>&1; echo "cargo deny check exit=$?" >> $L/SUMMARY.txt
rm -rf /tmp/claude-0/s/915362962993/scratchpad/tooltarget
echo "DENY_DONE $(date -u +%FT%TZ)" >> $L/SUMMARY.txt
