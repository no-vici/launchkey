#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
if [[ -z "$version" ]]; then
  echo "error: could not read version from Cargo.toml" >&2
  exit 1
fi

tarball="launchkey-$version.tar.gz"
tmp_tar="$(mktemp)"
tar --exclude='./target' --exclude='./.git' --exclude="./$tarball" \
  --transform="s,^\.,launchkey-$version," \
  -czf "$tmp_tar" .
mv "$tmp_tar" "$root/$tarball"
echo "Created $tarball"
