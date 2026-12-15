#!/bin/sh
# Builds spikes/out/merge-lab/{repo,feat-a,feat-b}: two worktrees with UNCOMMITTED edits to the same line.
set -eu
cd "$(dirname "$0")"
LAB="$PWD/out/merge-lab"
rm -rf "$LAB"
mkdir -p "$LAB/repo"
export GIT_AUTHOR_NAME=lab GIT_AUTHOR_EMAIL=lab@example.invalid GIT_COMMITTER_NAME=lab GIT_COMMITTER_EMAIL=lab@example.invalid
git -C "$LAB/repo" init -q -b main
cat > "$LAB/repo/calc.rs" <<'RS'
fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn total(xs: &[i32]) -> i32 {
    let mut sum = 0;
    for x in xs {
        sum += x;
    }
    sum
}
RS
printf 'other\n' > "$LAB/repo/other.txt"
git -C "$LAB/repo" add -A
git -C "$LAB/repo" commit -q -m init
git -C "$LAB/repo" worktree add -q -b feat-a "$LAB/feat-a"
git -C "$LAB/repo" worktree add -q -b feat-b "$LAB/feat-b"
# same function, same line, different edits; plus a non-overlapping untracked file in each
sed -i '' 's/sum += x;/sum += x * 2;/' "$LAB/feat-a/calc.rs"
sed -i '' 's/sum += x;/sum += x + 1;/' "$LAB/feat-b/calc.rs"
echo a > "$LAB/feat-a/only-a.txt"
echo b > "$LAB/feat-b/only-b.txt"
echo "merge-lab ready: $LAB/feat-a $LAB/feat-b"
