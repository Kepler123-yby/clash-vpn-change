#!/usr/bin/env bash
# Build a disk image for the current macOS host architecture.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(uname -s) != Darwin ]]; then
    echo 'This disk image must be built on macOS.' >&2
    exit 1
fi

case $(uname -m) in
    arm64) target=aarch64-apple-darwin; arch=arm64 ;;
    x86_64) target=x86_64-apple-darwin; arch=x86_64 ;;
    *) echo 'Unsupported macOS architecture.' >&2; exit 1 ;;
esac

package_id=$(cargo pkgid --locked -p clash-vpn-change)
version=${package_id##*#}
version=${version##*@}
out="dist/$version"
mkdir -p "$out"
stage=$(mktemp -d "$out/.build-macos.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

target_dir=${CARGO_TARGET_DIR:-target}
cargo build --locked --release --target "$target" --target-dir "$target_dir"
mkdir "$stage/payload"
install -m 755 "$target_dir/$target/release/clash-vpn-change" "$stage/payload/clash-vpn-change"
install -m 644 LICENSE "$stage/payload/LICENSE"
cat > "$stage/payload/安装说明.txt" <<'EOF'
打开磁盘映像后，在终端运行以下命令安装或升级。

mkdir -p "$HOME/.local/bin"
install -m 755 /Volumes/clash-vpn-change/clash-vpn-change "$HOME/.local/bin/clash-vpn-change"
export PATH="$HOME/.local/bin:$PATH"
clash-vpn-change --version

启动 Clash Verge Rev 并加载订阅后，可运行 clash-vpn-change --region JP。
如需在新终端中直接运行命令，可将上面的 export 命令加入 ~/.zshrc。
升级前请停止正在运行的命令。卸载时运行 rm "$HOME/.local/bin/clash-vpn-change"。
EOF

image="clash-vpn-change-$version-macos-$arch.dmg"
hdiutil create -srcfolder "$stage/payload" -volname clash-vpn-change -format UDZO "$stage/$image"
hdiutil verify "$stage/$image"
mv -- "$stage/$image" "$out/"
