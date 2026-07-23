#!/usr/bin/env bash
# Smoke-tests `cargo package` for every publishable crate in the workspace.
#
# Path dependencies that pin a `version` (as ours do, see CONTRIBUTING.md
# "Versioning") can only be packaged once the dependency they point at is
# resolvable from a registry -- `cargo package` always checks crates-io for
# them, even with --no-verify, and ignores [patch] overrides. Since these
# crates haven't been published yet, we fake that registry locally: vendor
# the real third-party dependency tree with `cargo vendor`, then after
# packaging each of our own crates (in the leaf-first order from
# CONTRIBUTING.md), drop its .crate contents into the same vendor directory
# so the next crate in line can resolve it too.
set -euo pipefail

VENDOR_DIR="$(mktemp -d)"
trap 'rm -rf "$VENDOR_DIR"' EXIT

mkdir -p .cargo
cargo vendor "$VENDOR_DIR" > .cargo/config.toml

# name -> version, read from the workspace itself so this keeps working as
# crates are bumped independently (see CONTRIBUTING.md "Versioning").
declare -A crate_version
while IFS=$'\t' read -r name version; do
  crate_version["$name"]="$version"
done < <(cargo metadata --no-deps --format-version=1 \
  | python3 -c 'import json,sys; [print(f"{p["name"]}\t{p["version"]}") for p in json.load(sys.stdin)["packages"]]')

vendor_local_pkg() {
  local pkg_name=$1 version=$2
  local dest="${VENDOR_DIR}/${pkg_name}"
  rm -rf "$dest"
  mkdir -p "$dest"
  tar xzf "target/package/${pkg_name}-${version}.crate" -C "$dest" --strip-components=1
  python3 - "$pkg_name" "$version" "$VENDOR_DIR" <<'PY'
import hashlib
import json
import os
import sys

pkg_name, version, vendor_dir = sys.argv[1], sys.argv[2], sys.argv[3]
pkg_dir = os.path.join(vendor_dir, pkg_name)

checksums = {}
for root, _dirs, files in os.walk(pkg_dir):
    for name in files:
        path = os.path.join(root, name)
        rel = os.path.relpath(path, pkg_dir)
        with open(path, "rb") as fh:
            checksums[rel] = hashlib.sha256(fh.read()).hexdigest()

crate_path = f"target/package/{pkg_name}-{version}.crate"
with open(crate_path, "rb") as fh:
    package_sum = hashlib.sha256(fh.read()).hexdigest()

with open(os.path.join(pkg_dir, ".cargo-checksum.json"), "w") as fh:
    json.dump({"files": checksums, "package": package_sum}, fh)
PY
}

# Leaf-first publish order, see CONTRIBUTING.md "Versioning".
crates=(core dsp fec fronthaul rt phy hal mac)

failed=0
for c in "${crates[@]}"; do
  pkg_name="tpt-spectrumos-$c"
  echo "== packaging $pkg_name =="
  if cargo package -p "$pkg_name" --no-verify --allow-dirty; then
    vendor_local_pkg "$pkg_name" "${crate_version[$pkg_name]}"
  else
    echo "::error::Failed to package $pkg_name"
    failed=1
  fi
done

echo "== packaging facade (tpt-spectrumos) =="
if ! cargo package -p tpt-spectrumos --no-verify --allow-dirty; then
  echo "::error::Failed to package tpt-spectrumos (facade)"
  failed=1
fi

exit $failed
