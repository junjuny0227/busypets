#!/bin/sh
# Runs every `expect:` case of every fixture. Exit 0 only if all PASS.
cd "$(dirname "$0")"
rc=0
for f in probe/fixtures/enclosing/sample.*; do
  probe/target/release/conflict check "$f" || rc=1
done
if [ $rc -eq 0 ]; then echo "ALL PASS"; else echo "SOME FAIL"; fi
exit $rc
