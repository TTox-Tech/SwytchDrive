#!/usr/bin/env bash
# Merge this repository's main into the public repository and push it (F-247).
# Run by .github/workflows/sync-public.yml in a full checkout of main. Never rewrites the public
# history. On a conflict it pushes nothing and fails.
#   SYNC_DEPLOY_KEY   private SSH key that may write to the public repository only
#   SYNC_SIGNING_KEY  private SSH key that signs the merge commit
set -euo pipefail
TARGET=${SYNC_TARGET:-git@github.com:swytchcodehq/swytchdrive.git}
: "${SYNC_DEPLOY_KEY:?is not set. See docs/RELEASE.md, section 6}" "${SYNC_SIGNING_KEY:?is not set. See docs/RELEASE.md, section 6}"

umask 077
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%s\n' "$SYNC_DEPLOY_KEY" > "$tmp/deploy"
printf '%s\n' "$SYNC_SIGNING_KEY" > "$tmp/sign"
unset SYNC_DEPLOY_KEY SYNC_SIGNING_KEY
# GitHub's own host key, from https://api.github.com/meta. Any other host is refused.
echo "github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl" > "$tmp/hosts"
export GIT_SSH_COMMAND="ssh -i $tmp/deploy -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=$tmp/hosts"

email=204815940+MrCh0p808@users.noreply.github.com
echo "$email $(ssh-keygen -y -f "$tmp/sign")" > "$tmp/signers"
g() {
  git -c user.name=MrCh0p808 -c user.email="$email" -c gpg.format=ssh -c user.signingkey="$tmp/sign" \
    -c gpg.ssh.allowedSignersFile="$tmp/signers" -c core.hooksPath=/dev/null "$@"
}

from=$(git rev-parse HEAD)
g fetch -q "$TARGET" main
if git merge-base --is-ancestor "$from" FETCH_HEAD; then echo "The public repository already has everything."; exit 0; fi
g checkout -q --detach FETCH_HEAD
if ! g merge -S --no-ff -m "chore: sync from the development repository" "$from"; then
  echo "::error::Both repositories changed the same lines. Nothing was pushed. Merge by hand once, then the sync works again."
  exit 1
fi
[ "$(g log -1 --format=%G?)" = G ] || { echo "::error::The merge is not signed. Nothing was pushed."; exit 1; }
g push -q "$TARGET" HEAD:main
echo "The public repository has everything up to ${from:0:7}."
