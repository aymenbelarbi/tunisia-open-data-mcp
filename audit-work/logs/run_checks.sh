#!/usr/bin/env bash
cd /home/user/tn-gov-data-mcp
L=/tmp/claude-0/s/915362962993/scratchpad/audit/logs
export CARGO_INCREMENTAL=0
echo "commit $(git rev-parse HEAD) $(date -u +%FT%TZ)" > $L/SUMMARY.txt
run() { name=$1; shift; echo "==> $*" > $L/$name.log; ( "$@" ) >> $L/$name.log 2>&1; rc=$?; echo "$name exit=$rc :: $*" >> $L/SUMMARY.txt; }
run test_all cargo test --workspace --all-targets --no-fail-fast --locked
run test_doc cargo test --workspace --doc --no-fail-fast --locked
run fmt cargo fmt --all --check
run check_docs ./scripts/check-docs.sh
run clippy cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
echo "DONE $(date -u +%FT%TZ)" >> $L/SUMMARY.txt
