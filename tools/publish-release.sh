#!/usr/bin/env bash
set -euo pipefail

die() {
    echo "$*" >&2
    exit 1
}

version=${1-}
[[ $# -eq 1 && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Usage: $0 <version>, for example $0 0.2.0"
tag=v$version

cd "$(dirname "$0")/.."
[[ $(git branch --show-current) == master ]] || die "Switch to master first."
[[ -z $(git status --porcelain) ]] || die "Commit or stash your changes first."
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || die "$tag already exists."

if ! grep -qx "version = \"$version\"" Cargo.toml; then
    sed -i "s/^version = \".*\"\$/version = \"$version\"/" Cargo.toml
    cargo update --workspace
    git commit -am "Release $version"
fi
git tag "$tag"
git push --atomic origin master "$tag"
