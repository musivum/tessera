#!/bin/sh
# The cases of mutants.sh, over a cargo that writes the lists a case
# gives and ends with its code, in place of cargo mutants and of the
# tests of tessera-capi.
#   test-mutants.sh
# Run from the root of the repository.
set -eu

script=$(pwd)/.github/scripts/mutants.sh
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
cases=0
failures=0
capi='crates/tessera-capi/src/c.rs:1:2: replace f -> bool with true'
kernel='crates/tessera-kernels/src/a.rs:3:4: replace <impl A for B<&[u8]>>::g -> u32 with 0'
core='crates/tessera-core/src/pieces.rs:5:6: replace == with != in drive'
field='crates/tessera-kernels/src/a.rs:7:8: delete field x from struct Y expression'

mkdir "$root/bin"
cat > "$root/bin/cargo" <<'CARGO'
#!/bin/sh
# cargo test ends with test.code, and its build alone with build.code;
# cargo mutants --output mutants.out/NAME writes the lists of NAME.lists,
# if there are any, and ends with NAME.code. Each call is a line of ran.
echo "$*" >> ran
case "$*" in
    test*--no-run) exit "$(cat build.code)" ;;
    test*) exit "$(cat test.code)" ;;
esac
name=${3#mutants.out/}
if [ -d "$name.lists" ]; then
    cp -R "$name.lists" "$3/mutants.out"
fi
exit "$(cat "$name.code")"
CARGO
# A clock that goes seven seconds on each time it is read.
cat > "$root/bin/date" <<'DATE'
#!/bin/sh
now=$(cat clock)
echo $((now + 7)) > clock
echo "$now"
DATE
chmod +x "$root/bin/cargo" "$root/bin/date"
echo 1000 > "$root/clock"

lines() {
    awk -v n="$1" 'BEGIN { while (n-- > 0) print "mutant" }'
}

# lists RUN CODE CAUGHT TIMEOUT MISSED...: what a run of cargo-mutants
# gives: its code, the lengths of two lists and the names of the third.
# With a code alone, no list. noticed RUN LIST MUTANT... adds names to
# one of the others.
lists() {
    name=$root/$1
    echo "$2" > "$name.code"
    rm -rf "$name.lists"
    [ $# -gt 2 ] || return 0
    mkdir "$name.lists"
    lines "$3" > "$name.lists/caught.txt"
    lines "$4" > "$name.lists/timeout.txt"
    shift 4
    for mutant in "$@"; do echo "$mutant"; done > "$name.lists/missed.txt"
}

noticed() {
    list=$root/$1.lists/$2.txt
    shift 2
    for mutant in "$@"; do echo "$mutant"; done >> "$list"
}

fail() {
    echo "test-mutants: $1"
    cat "$root/out"
    failures=$((failures + 1))
}

# expect NAME CODE [TEXT]: the script's code over the lists, and a text
# of its messages.
expect() {
    cases=$((cases + 1))
    code=0
    : > "$root/ran"
    (cd "$root" && CARGO="" PATH="$root/bin:$PATH" sh "$script" --shard 0/6 > out 2>&1) || code=$?
    if [ "$code" -ne "$2" ]; then
        fail "$1: ended with $code, not $2"
    elif [ $# -gt 2 ] && ! grep -qF -- "$3" "$root/out"; then
        fail "$1: no message with $3"
    fi
}

# called NAME CALL...: these were the calls of cargo.
called() {
    name=$1
    shift
    for call in "$@"; do echo "$call"; done > "$root/calls"
    cmp -s "$root/calls" "$root/ran" || {
        diff "$root/calls" "$root/ran" || :
        fail "$name: other calls of cargo"
    }
}

echo 0 > "$root/build.code"
echo 0 > "$root/test.code"
lists callers 70
lists own 0
expect "a diff with no mutant" 0
called "a diff with no mutant" "mutants --output mutants.out/own --shard 0/6"
lists own 0 9 0
expect "every mutant caught" 0
called "every mutant caught" "mutants --output mutants.out/own --shard 0/6"
lists own 2 9 0 "$capi"
expect "a missed mutant" 1 "$capi"
lists own 3 9 1 "$capi"
expect "a missed mutant behind a timeout" 1 "$capi"
lists own 4 0 0
expect "tests that fail with no mutant" 4
lists own 5
expect "a diff that does not match the tree" 5

lists own 3 0 1
expect "an endless loop, the only mutant" 0
lists own 3 163 9
expect "timeouts among caught mutants" 0
lists own 3 3 3
expect "as many timeouts as other mutants" 0
lists own 3 2 3
expect "more timeouts than other mutants" 1 "3 timed out and 2 did not"
lists own 3 2 3 "$kernel"
lists callers 0 0 0
noticed callers caught "$kernel"
expect "timeouts among missed mutants that the caller catches" 0
lists own 3 0 2
expect "too few timeouts to tell" 0

lists own 2 9 0 "$kernel" "$core"
lists callers 0 0 0
noticed callers caught "$kernel" "$core"
expect "missed by their own crate, caught by the caller" 0
called "missed by their own crate, caught by the caller" \
    "mutants --output mutants.out/own --shard 0/6" \
    "test --quiet --locked --profile mutants --package tessera-capi --no-run" \
    "test --quiet --locked --profile mutants --package tessera-capi" \
    "mutants --output mutants.out/callers --file crates/tessera-core/** --file crates/tessera-kernels/** --test-package tessera-capi --baseline skip --timeout 81 --no-shuffle --jobs 2 --re ^crates/tessera-kernels/src/a\\.rs:3:4: replace <impl A for B<&\\[u8\\]>>::g -> u32 with 0\$ --re ^crates/tessera-core/src/pieces\\.rs:5:6: replace == with != in drive\$"
lists callers 2 0 0 "$field"
noticed callers caught "$kernel" "$core"
expect "a deleted field no one asked for" 0
lists callers 2 0 0 "$kernel"
noticed callers caught "$core"
expect "missed by the caller too" 1 "$kernel"
lists callers 3 9 0
noticed callers caught "$core"
noticed callers timeout "$kernel"
expect "one that times out in the caller's tests" 1 "$kernel"
lists callers 0 0 0
expect "none that the filter by name found" 1 "$core"
lists own 2 9 0 "$capi" "$kernel"
noticed callers caught "$kernel"
expect "one of each, the caller's caught" 1 "$capi"
echo 101 > "$root/test.code"
expect "the caller's tests fail with no mutant" 101
echo 102 > "$root/build.code"
expect "the caller's tests do not build" 102

if [ "$failures" -ne 0 ]; then
    echo "test-mutants: $failures failed"
    exit 1
fi
echo "test-mutants: $cases cases as expected"
