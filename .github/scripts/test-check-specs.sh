#!/bin/sh
# The cases of the links of check-specs.sh, over a small repository and a
# small checkout of relblocks made in a temporary folder. The commands it
# calls have their own tests, and pass here.
#   test-check-specs.sh
set -eu

scripts=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
failures=0

git() {
    command git -c user.email=test@example.org -c user.name=test \
        -c commit.gpgsign=false -c tag.gpgsign=false "$@"
}

# relblocks: at the tag box-v1 a requirement, at box-v2 another in its
# place.
mkdir -p "$root/relblocks/openspec/specs/box"
cd "$root/relblocks"
git init -q -b main
for version in 1 2; do
    printf '# box\n\n### Requirement: The lid, version %s\n' "$version" \
        > openspec/specs/box/spec.md
    git add -A
    git commit -q -m "version $version"
    git tag "box-v$version"
done
commit=$(git rev-parse box-v1)

# A repository of one capability, whose design holds the line of a case.
mkdir -p "$root/bin" "$root/tessera/.github/scripts" \
    "$root/tessera/openspec/specs/shelf"
cd "$root/tessera"
printf '#!/bin/sh\n' > "$root/bin/openspec"
for script in contracts masks trust greengage; do
    cp "$root/bin/openspec" ".github/scripts/check-$script.sh"
done
cp "$scripts/check-specs.sh" .github/scripts/
chmod +x "$root/bin/openspec" .github/scripts/*
PATH=$root/bin:$PATH
cat > openspec/specs/shelf/spec.md <<'EOF'
### Requirement: The shelf
It SHALL hold.

#### Scenario: A box
- **WHEN** a box stands on it
- **THEN** it holds
- **Verified by:** `shelf.sh`
EOF
echo true > shelf.sh
echo 'Read them.' > AGENTS.md
cp AGENTS.md CONTRIBUTING.md
git init -q -b main

# expect <what the check says, or "pass"> <case> <the design's line>
expect() {
    printf '# shelf\n\n%s\n\n## Files\n\n- `shelf.sh`\n' "$3" \
        > openspec/specs/shelf/design.md
    git add -A
    if .github/scripts/check-specs.sh > "$root/log" 2>&1; then
        said=pass
    else
        said=$(cat "$root/log")
    fi
    case "$said" in
    *"$1"*) echo "ok: $2" ;;
    *)
        echo "FAILED: $2: expected \"$1\", got: $said" >&2
        failures=$((failures + 1))
        ;;
    esac
}

# The addresses are put together here, so that this file holds no link.
site=https://github.com
blocks=$site/musivum/relblocks/blob
spec=openspec/specs/box/spec.md
lid=$spec#requirement-the-lid-version
shelf=../shelf/spec.md
shelf=$shelf#requirement-the

RELBLOCKS=$root/relblocks
export RELBLOCKS
expect pass "a requirement at a tag" "[box]($blocks/box-v1/$lid-1)"
expect pass "a requirement at a commit" "[box]($blocks/$commit/$lid-1)"
expect pass "a file, at the end of a sentence" "See $blocks/box-v2/$spec."
expect pass "a folder" "[box]($site/musivum/relblocks/tree/box-v1/openspec/specs)"
expect "no #requirement-the-lid-version-2 in $spec of relblocks at box-v1" \
    "a requirement only at another revision" "[box]($blocks/box-v1/$lid-2)"
expect "no lid.md in relblocks at box-v1" "a file that is not there" \
    "[box]($blocks/box-v1/lid.md)"
expect "box-v3 is no tag or commit of relblocks" "a tag that is not there" \
    "[box]($blocks/box-v3/$spec)"
expect "main is no tag or commit of relblocks" "a branch" \
    "[box]($blocks/main/$spec)"
expect "box-v2~1 is no tag or commit of relblocks" "a tag's parent" \
    "[box]($blocks/box-v2~1/$spec)"
expect pass "another repository" "[box]($site/musivum/other/blob/main/$lid-9)"
expect pass "a local requirement" "[shelf]($shelf-shelf)"
expect "no requirement #requirement-the-wall in shelf" "a broken local one" \
    "[shelf]($shelf-wall)"
RELBLOCKS=$root/nowhere
expect "is no checkout" "a checkout that is not there" \
    "[box]($blocks/box-v1/$lid-1)"
unset RELBLOCKS
expect pass "no checkout named" "[box]($blocks/box-v1/$lid-2)"
expect "no requirement #requirement-the-wall in shelf" \
    "a broken local one with no checkout named" "[shelf]($shelf-wall)"

exit "$((failures > 0))"
