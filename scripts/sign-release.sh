#!/usr/bin/env bash
set -euo pipefail

tag="${1:?Usage: scripts/sign-release.sh vX.Y.Z}"
key="${WIREUP_SIGNING_KEY:-$HOME/.ssh/wireup-release-signing.pub}"

[ "$(gh release view "$tag" --json isDraft --jq .isDraft)" = "true" ] || { echo "The $tag release is already published, so it can no longer be signed." >&2; exit 1; }

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

gh api "repos/{owner}/{repo}/releases/$(gh release view "$tag" --json databaseId --jq .databaseId)/assets" --jq '.[] | [.name, .uploader.login] | @tsv' > "$dir/assets"
[ "$(awk -F '\t' '$1 == "SHA256SUMS" { print $2 }' "$dir/assets")" = "github-actions[bot]" ] || { echo "SHA256SUMS on $tag was not uploaded by the release workflow." >&2; exit 1; }

gh release download "$tag" --pattern 'wireup-*.tar.gz' --pattern SHA256SUMS --dir "$dir"
(cd "$dir" && shasum -a 256 -c SHA256SUMS)

printf '%s\n%s' "$tag" "$(cat "$dir/SHA256SUMS")" > "$dir/message"
ssh-keygen -q -Y sign -f "$key" -n wireup-release "$dir/message"
mv "$dir/message.sig" "$dir/SHA256SUMS.sig"
ssh-keygen -Y verify -f config/allowed_signers -I release@wire-up.dev -n wireup-release -s "$dir/SHA256SUMS.sig" < "$dir/message"

gh release upload "$tag" "$dir/SHA256SUMS.sig" --clobber
gh release edit "$tag" --draft=false --latest
echo "Published $tag."
