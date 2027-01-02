#!/bin/sh
# One file again at the base, whose readings were 2 GB above the record of
# an earlier day.
W=$HOME/git/tessera-rb2-count
export PG_SYSROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk
export PG_CONFIG=$HOME/git/tessera-reader-boundary-2/target/pg19/bin/pg_config
git -C "$W" switch -q --detach 5885c741 || exit 1
cd "$HOME/git/tessera-wide-values" || exit 1
for n in 1 2; do cargo run -q --release -p tessera-wide -- run --deadline 120 --source "$W" --only delta-4MiB; done
