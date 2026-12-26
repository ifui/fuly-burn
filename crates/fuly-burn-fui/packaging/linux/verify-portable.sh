#!/bin/sh
# 在临时目录里解压 Linux 便携包并检查桌面集成：带空格的解压路径、Exec 绝对路径、
# 图标安装、重复安装与卸载清理。仅用于本地/CI 自检，不随发布包分发。
set -eu

if [ "$#" -ne 1 ]; then
  echo "用法：$0 <fuly-burn-linux-*.tar.gz>" >&2
  exit 2
fi
archive=$1
[ -f "$archive" ] || { echo "找不到压缩包：$archive" >&2; exit 1; }
case "$archive" in
  /*) ;;
  *) archive=$(pwd)/$archive ;;
esac

work=$(mktemp -d)
cleanup() {
  rm -rf -- "$work"
}
trap cleanup 0 HUP INT TERM

app="$work/解压 目录"
mkdir -p -- "$app"
tar -xzf "$archive" -C "$app"

for file in \
  fuly-burn \
  install-desktop.sh \
  uninstall-desktop.sh \
  share/icons/hicolor/16x16/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/24x24/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/32x32/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/48x48/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/64x64/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/128x128/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/256x256/apps/com.fu.fuly-burn.png \
  share/icons/hicolor/512x512/apps/com.fu.fuly-burn.png; do
  [ -f "$app/$file" ] || { echo "发布包缺少文件：$file" >&2; exit 1; }
done
for file in fuly-burn install-desktop.sh uninstall-desktop.sh; do
  [ -x "$app/$file" ] || { echo "发布包缺少可执行位：$file" >&2; exit 1; }
done

data="$work/data"
entry="$data/applications/com.fu.fuly-burn.desktop"
export XDG_DATA_HOME="$data"
export HOME="$work/home"

"$app/install-desktop.sh" >/dev/null
[ -f "$entry" ] || { echo "没有生成应用入口" >&2; exit 1; }
grep -Fqx 'Name=fuly刻录' "$entry"
grep -Fqx 'Icon=com.fu.fuly-burn' "$entry"
grep -Fqx 'StartupWMClass=com.fu.fuly-burn' "$entry"
grep -Fqx 'X-Fuly-Burn-Portable=true' "$entry"
env_cmd=$(command -v env) || { echo "找不到 env 命令，无法核对 Exec" >&2; exit 1; }
grep -Fqx "Exec=\"$env_cmd\" \"$app/fuly-burn\"" "$entry"
for size in 16 24 32 48 64 128 256 512; do
  installed="$data/icons/hicolor/${size}x${size}/apps/com.fu.fuly-burn.png"
  [ -f "$installed" ] || { echo "没有安装 $size 图标" >&2; exit 1; }
  cmp -s "$installed" "$app/share/icons/hicolor/${size}x${size}/apps/com.fu.fuly-burn.png" \
    || { echo "$size 图标内容不一致" >&2; exit 1; }
done

# 同一路径重复运行应覆盖入口且不留下 mktemp 临时文件。
"$app/install-desktop.sh" >/dev/null
[ -z "$(find "$data/applications" -maxdepth 1 -name '.com.fu.fuly-burn.*' -print)" ] \
  || { echo "重复安装后留下了临时文件" >&2; exit 1; }

"$app/uninstall-desktop.sh" >/dev/null
[ ! -e "$entry" ] || { echo "卸载后入口仍在" >&2; exit 1; }
if find "$data/icons" -type f -name 'com.fu.fuly-burn.png' -print | grep -q .; then
  echo "卸载后仍有图标残留" >&2
  exit 1
fi
[ -x "$app/fuly-burn" ] || { echo "卸载不应删除可执行文件" >&2; exit 1; }

# 用一个只记录启动路径的假程序，检查特殊字符路径经生成的 Exec 启动后仍准确。
dummy="$work/dummy \$HOME 100% \`tick\` \"q\" \\z"
mkdir -p -- "$dummy"
cp "$app/install-desktop.sh" "$dummy/"
cp -R "$app/share" "$dummy/"
cat > "$dummy/fuly-burn" <<'EOF'
#!/bin/sh
printf '%s' "$0" > "$(dirname -- "$0")/launched"
EOF
# GitHub Artifact 的外层 zip 不保留可执行位；模拟 zip 解压后仅用 sh 运行安装脚本。
chmod 0644 "$dummy/fuly-burn" "$dummy/install-desktop.sh"
[ ! -x "$dummy/fuly-burn" ] || { echo "无法模拟 zip 丢失可执行位" >&2; exit 1; }
special_data="$work/special-data"
special_home="$work/special-home"
XDG_DATA_HOME="$special_data" HOME="$special_home" sh "$dummy/install-desktop.sh" >/dev/null
[ -x "$dummy/fuly-burn" ] || { echo "安装脚本没有补上程序执行权限" >&2; exit 1; }
special_entry="$special_data/applications/com.fu.fuly-burn.desktop"
[ -f "$special_entry" ] || { echo "特殊字符路径没有生成应用入口" >&2; exit 1; }
if command -v gio >/dev/null 2>&1; then
  XDG_DATA_HOME="$special_data" HOME="$special_home" gio launch "$special_entry" >/dev/null 2>&1 \
    || { echo "gio 无法按生成的 Exec 启动特殊字符路径" >&2; exit 1; }
  tries=0
  while [ ! -f "$dummy/launched" ] && [ "$tries" -lt 50 ]; do
    tries=$((tries + 1))
    sleep 0.1
  done
  [ -f "$dummy/launched" ] || { echo "特殊字符路径的 Exec 启动没有到达目标程序" >&2; exit 1; }
  [ "$(cat "$dummy/launched")" = "$dummy/fuly-burn" ] \
    || { echo "特殊字符路径的 Exec 参数还原不一致" >&2; exit 1; }
else
  echo "提示：系统没有 gio，跳过特殊字符路径的 Exec 启动检查。" >&2
fi

echo "便携包桌面集成自检通过：$archive"
