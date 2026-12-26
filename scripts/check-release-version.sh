#!/bin/sh
# Checks that the release tag matches the version of the program, so a file
# never carries another version than its release.
# Usage: scripts/check-release-version.sh vX.Y.Z
set -eu
tag=$1
cargo_version=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
npm_version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' apps/desktop/package.json)
status=0
for version in "Cargo.toml:$cargo_version" "apps/desktop/package.json:$npm_version"; do
    if [ "v${version#*:}" != "$tag" ]; then
        echo "tag $tag does not match ${version%%:*} (${version#*:})" >&2
        status=1
    fi
done
exit $status
