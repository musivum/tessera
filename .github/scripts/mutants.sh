#!/bin/sh
# The mutants of the crates (.cargo/mutants.toml), each judged by the
# tests of its own crate. Those of tessera-core and tessera-kernels that
# are missed there are judged again by the tests of tessera-capi, which
# calls both crates and catches some of them.
#   mutants.sh [argument of cargo mutants]...
# cargo-mutants takes the limit of a mutant's tests from the time of the
# mutated crates' own tests, whichever tests judge it: with others, it
# stops a mutant before the test that would catch it, and a timeout
# counts as no failure. So the second run has its limit from the time of
# tessera-capi's tests with no mutant, which must pass.
# Fails on a missed mutant, on a run that did not finish, and on mutants
# that mostly time out, which judges nothing. Run from the root of the
# repository. mutants.out has a folder for each run and missed.txt, the
# mutants no test caught.
set -eu

cargo=${CARGO:-cargo}
out=mutants.out
missed=$out/missed.txt
asked=$out/asked.txt
failed=0

# run NAME ARGUMENT...: one run of cargo-mutants, its lists in
# $out/NAME/mutants.out, a folder that is absent when a diff asks for no
# mutant.
run() {
    name=$1
    shift
    code=0
    "$cargo" mutants --output "$out/$name" "$@" || code=$?
    # 2 is a missed mutant and 3 a timeout, which hides the missed.
    case $code in
        0 | 2 | 3) ;;
        *) exit "$code" ;;
    esac
    lists=$out/$name/mutants.out
}

rm -rf "$out/own" "$out/callers"
mkdir -p "$out/own" "$out/callers"
: > "$missed"
: > "$asked"

run own "$@"
if [ -d "$lists" ]; then
    judged=$(cat "$lists/caught.txt" "$lists/missed.txt" | wc -l)
    timeout=$(($(wc -l < "$lists/timeout.txt")))
    # An endless loop is a timeout too, but a rare one.
    if [ "$timeout" -ge 3 ] && [ "$timeout" -gt "$judged" ]; then
        echo "mutants: $timeout timed out and $((judged)) did not: the limit is too short, or these loop without end and belong in .cargo/mutants.toml, $lists/timeout.txt" >&2
        failed=1
    fi
    again='^crates/tessera-(core|kernels)/'
    grep -E "$again" "$lists/missed.txt" > "$asked" || :
    grep -Ev "$again" "$lists/missed.txt" > "$missed" || :
fi

if [ -s "$asked" ]; then
    "$cargo" test --quiet --locked --profile mutants --package tessera-capi --no-run
    start=$(date +%s)
    "$cargo" test --quiet --locked --profile mutants --package tessera-capi
    # Two mutants at once, and a build of the examples of the documents.
    limit=$((($(date +%s) - start) * 3 + 60))
    set --
    while IFS= read -r mutant; do
        set -- "$@" --re "^$(printf '%s\n' "$mutant" | sed 's/[][\\.^$*+?(){}|]/\\&/g')\$"
    done < "$asked"
    run callers --file 'crates/tessera-core/**' \
        --file 'crates/tessera-kernels/**' --test-package tessera-capi \
        --baseline skip --timeout "$limit" --no-shuffle --jobs 2 "$@"
    # What was asked for and not caught is missed, one that timed out or
    # did not run too. The run may hold more than that: a filter by name
    # lets every mutant that deletes a field through (cargo-mutants 27.1).
    awk 'FILENAME == ARGV[1] { caught[$0]; next } !($0 in caught)' \
        "$lists/caught.txt" "$asked" >> "$missed"
fi

if [ -s "$missed" ]; then
    echo "mutants: no test catches these:" >&2
    cat "$missed" >&2
    failed=1
fi
exit "$failed"
