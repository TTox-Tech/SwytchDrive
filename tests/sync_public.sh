#!/usr/bin/env bash
# The sync to the public repository, on throwaway local repositories (F-247). No network.
set -euo pipefail
script=$(cd "$(dirname "$0")/.." && pwd)/scripts/sync-public.sh
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
export HOME=$tmp GIT_CONFIG_NOSYSTEM=1 SYNC_TARGET=$tmp/public.git
git config --global user.name t; git config --global user.email t@example.com; git config --global init.defaultBranch main
ssh-keygen -q -t ed25519 -N '' -f "$tmp/k"
SYNC_SIGNING_KEY=$(cat "$tmp/k"); SYNC_DEPLOY_KEY=$SYNC_SIGNING_KEY; export SYNC_SIGNING_KEY SYNC_DEPLOY_KEY
public() { git -C "$tmp/public.git" "$@"; }
sync() { (git checkout -q main; "$script"; ); }

git init -q "$tmp/dev"; cd "$tmp/dev"
printf 'link dev\n\n\n\ntext\n' > a; git add a; git commit -qm one
git clone -q --bare . "$tmp/public.git"
git clone -q "$tmp/public.git" "$tmp/p"; sed -i 's/link dev/link public/' "$tmp/p/a"; git -C "$tmp/p" commit -qam links; git -C "$tmp/p" push -q
old=$(public rev-parse main)

echo more > b; git add b; git commit -qm two
sync | grep -q "has everything up to"
[ "$(public show main:b)" = more ] && public show main:a | grep -q "link public"
public merge-base --is-ancestor "$old" main && public merge-base --is-ancestor "$(git rev-parse main)" main
[ "$(public log -1 --format=%an main)" = MrCh0p808 ] && public cat-file commit main | grep -q "BEGIN SSH SIGNATURE"
echo "PASS a change arrives, signed, and the public history and its own links stay"

now=$(public rev-parse main); sync | grep -q "already has everything"; [ "$(public rev-parse main)" = "$now" ]
echo "PASS nothing new makes no commit"

git checkout -q main; sed -i 's/link dev/link other/' a; git commit -qam three
if sync > "$tmp/out" 2>&1; then echo "FAIL a conflict was accepted"; exit 1; fi
grep -q "Nothing was pushed" "$tmp/out"; [ "$(public rev-parse main)" = "$now" ]
echo "PASS a conflict pushes nothing and fails"

if (unset SYNC_DEPLOY_KEY; "$script") > "$tmp/out" 2>&1; then echo "FAIL ran without a key"; exit 1; fi
grep -q "RELEASE.md" "$tmp/out"
echo "PASS a missing key is named"
