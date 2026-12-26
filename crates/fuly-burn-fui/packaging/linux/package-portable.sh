#!/bin/sh
# 打包 Linux 便携发布包：可执行文件、用户级桌面集成脚本与 hicolor 图标。
# 用法：package-portable.sh <fuly-burn 可执行文件路径> <输出 .tar.gz>
set -eu

if [ "$#" -ne 2 ]; then
  echo "用法：$0 <fuly-burn> <输出 .tar.gz>" >&2
  exit 2
fi
binary=$1
output=$2
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

if [ ! -f "$binary" ]; then
  echo "找不到可执行文件：$binary" >&2
  exit 1
fi
if [ ! -d "$script_dir/icons/hicolor" ]; then
  echo "找不到图标目录：$script_dir/icons/hicolor" >&2
  exit 1
fi
case "$output" in
  /*) ;;
  *) output=$(pwd)/$output ;;
esac
mkdir -p -- "$(dirname -- "$output")"

stage=$(mktemp -d)
cleanup() {
  rm -rf -- "$stage"
}
trap cleanup 0 HUP INT TERM

mkdir -p -- "$stage/share"
cp -- "$binary" "$stage/fuly-burn"
cp -- "$script_dir/install-desktop.sh" "$stage/install-desktop.sh"
cp -- "$script_dir/uninstall-desktop.sh" "$stage/uninstall-desktop.sh"
cp -R -- "$script_dir/icons" "$stage/share/icons"
chmod 0755 -- "$stage/fuly-burn" "$stage/install-desktop.sh" "$stage/uninstall-desktop.sh"

rm -f -- "$output"
tar -czf "$output" -C "$stage" fuly-burn install-desktop.sh uninstall-desktop.sh share
trap - 0 HUP INT TERM
rm -rf -- "$stage"
echo "已生成 $output"
