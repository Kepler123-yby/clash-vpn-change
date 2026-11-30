#!/usr/bin/env bash
# Build both Linux download archives from the locked Cargo dependencies.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."

package_id=$(cargo pkgid --locked -p clash-vpn-change)
version=${package_id##*#}
version=${version##*@}
out="dist/$version"
mkdir -p "$out"
stage=$(mktemp -d "$out/.build-linux.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

# Both musl targets ship their C runtime. Use Rust's bundled linker so the
# build machine needs neither a system musl compiler nor an ARM cross-GCC.
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
export CARGO_PROFILE_RELEASE_STRIP=symbols
target_dir=${CARGO_TARGET_DIR:-target}
install -m 644 LICENSE "$stage/LICENSE"
for cpu in x86_64 aarch64; do
    target="$cpu-unknown-linux-musl"
    cargo build --locked --release --target "$target" --target-dir "$target_dir"
    bin="$target_dir/$target/release/clash-vpn-change"
    headers=$(readelf -lW -dW "$bin")
    if [[ $headers == *INTERP* || $headers == *NEEDED* ]]; then
        echo "$target: expected a statically linked executable" >&2
        exit 1
    fi
    arch=$cpu
    if [[ $cpu == aarch64 ]]; then arch=arm64; fi
    install -m 755 "$bin" "$stage/clash-vpn-change"
    tar --owner=0 --group=0 --numeric-owner --mtime=@0 -C "$stage" -cf - clash-vpn-change LICENSE |
        gzip -n > "$stage/clash-vpn-change-linux-$arch.tar.gz"
done
mv -- "$stage"/clash-vpn-change-linux-*.tar.gz "$out/"
