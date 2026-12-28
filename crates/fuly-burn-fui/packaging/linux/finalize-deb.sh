#!/bin/sh
# cargo-packager 0.11.8 不支持 deb 的 postinst/postrm，也不会设置特权文件权限。
# 将本目录的助手、sudoers 白名单、udev 规则和维护者脚本装进生成的 .deb。
# 用法：packaging/linux/finalize-deb.sh <cargo-packager 生成的 .deb>
set -eu

if [ "$#" -ne 1 ]; then
  echo "usage: $0 <path-to-.deb>" >&2
  exit 2
fi

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "$1" in
  /*) deb=$1 ;;
  *) deb=$(pwd)/$1 ;;
esac
if [ ! -f "$deb" ]; then
  echo "finalize-deb: .deb not found: $deb" >&2
  exit 1
fi

for required in fuly-helper sudoers-fuly-burn 70-fuly-burn.rules postinst postrm; do
  if [ ! -f "$script_dir/$required" ]; then
    echo "finalize-deb: missing packaging file: $script_dir/$required" >&2
    exit 1
  fi
done
if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "finalize-deb: dpkg-deb is required (install dpkg)" >&2
  exit 1
fi

workdir=$(mktemp -d "${TMPDIR:-/tmp}/fuly-burn-deb.XXXXXX")
trap 'rm -rf "$workdir"' EXIT
trap 'exit 1' HUP INT TERM
root="$workdir/root"

mkdir -p "$root"
dpkg-deb --raw-extract "$deb" "$root"

install -D -m 0755 "$script_dir/fuly-helper" "$root/usr/lib/fuly-burn/fuly-helper"
install -D -m 0440 "$script_dir/sudoers-fuly-burn" "$root/etc/sudoers.d/50-fuly-burn"
install -D -m 0644 "$script_dir/70-fuly-burn.rules" "$root/usr/lib/udev/rules.d/70-fuly-burn.rules"
install -D -m 0755 "$script_dir/postinst" "$root/DEBIAN/postinst"
install -D -m 0755 "$script_dir/postrm" "$root/DEBIAN/postrm"

# 新增了文件，重新计算 md5sums 与 Installed-Size，避免 dpkg 记录过期。
(
  cd "$root"
  find . -path ./DEBIAN -prune -o -type f -printf '%P\0' |
    LC_ALL=C sort -z |
    xargs -0 md5sum > "$root/DEBIAN/md5sums"
)
installed_kib=$(
  cd "$root"
  find . -path ./DEBIAN -prune -o -type f -printf '%s\n' |
    awk '{ total += $1 } END { printf "%d", total / 1024 }'
)
sed -i "s/^Installed-Size: .*/Installed-Size: $installed_kib/" "$root/DEBIAN/control"

out="$workdir/finalized.deb"
dpkg-deb --root-owner-group --build "$root" "$out" >/dev/null
mv -f "$out" "$deb"
echo "finalize-deb: added passwordless helper, udev rule and maintainer scripts to $deb"
