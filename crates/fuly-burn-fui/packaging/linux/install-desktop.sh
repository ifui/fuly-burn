#!/bin/sh
# fuly刻录：为当前用户注册应用菜单入口与图标（可选，不需要 root）。
# 只写入 $XDG_DATA_HOME（默认 ~/.local/share），不复制可执行文件；
# 解压后仍然可以直接运行 ./fuly-burn；从 GitHub Artifact 的 zip 解压时若丢了执行位，
# 脚本会为程序补上当前用户的执行权限。
set -eu

APP_ID=com.fu.fuly-burn

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exe="$here/fuly-burn"
icons_src="$here/share/icons/hicolor"

if [ ! -f "$exe" ]; then
  echo "fuly刻录：找不到程序文件 $exe；请保持解压后的目录结构并重试。" >&2
  exit 1
fi
if [ ! -x "$exe" ]; then
  chmod u+x -- "$exe" 2>/dev/null || {
    echo "fuly刻录：无法为程序补上执行权限 $exe；请在解压目录执行 chmod u+x -- \"$exe\" 后重试。" >&2
    exit 1
  }
fi
if [ ! -d "$icons_src" ]; then
  echo "fuly刻录：找不到图标目录 $icons_src；请保持解压后的目录结构并重试。" >&2
  exit 1
fi
case "$exe" in
  *'
'*)
    echo "fuly刻录：可执行文件路径包含换行，无法生成桌面入口。" >&2
    exit 1
    ;;
esac

data_home=${XDG_DATA_HOME:-${HOME:?}/.local/share}
apps=$data_home/applications
icons=$data_home/icons/hicolor
mkdir -p -- "$apps" "$icons"

env_cmd=$(command -v env) || {
  echo "fuly刻录：找不到 env 命令，无法生成桌面入口。" >&2
  exit 1
}
case "$env_cmd" in
  /*) ;;
  *)
    echo "fuly刻录：找不到 env 命令的绝对路径，无法生成桌面入口。" >&2
    exit 1
    ;;
esac

# Desktop Entry 的 Exec 参数先按引号规则转义 \ " ` $，并把 % 写成 %%；
# 文件里的值还要再按字符串规则把每个反斜杠写两遍。经 env 启动可避免 GIO
# 把可执行文件路径里的 % 当成字段代码（参数中的 %% 则能正确还原为 %）。
quote_exec_arg() {
  printf '%s' "$1" | sed \
    -e 's/\\/\\\\/g' \
    -e 's/"/\\"/g' \
    -e 's/`/\\`/g' \
    -e 's/\$/\\$/g' \
    -e 's/%/%%/g' \
    | sed 's/\\/\\\\/g'
}
env_arg=$(quote_exec_arg "$env_cmd")
exec_arg=$(quote_exec_arg "$exe")

desktop_tmp=$(mktemp "$apps/.$APP_ID.XXXXXX")
cleanup() {
  rm -f -- "$desktop_tmp"
}
trap cleanup 0 HUP INT TERM
cat > "$desktop_tmp" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=fuly刻录
GenericName=光盘刻录
Comment=轻量跨平台 CD/DVD/蓝光数据光盘刻录工具
Exec="$env_arg" "$exec_arg"
Icon=$APP_ID
Terminal=false
Categories=Utility;DiscBurning;
StartupWMClass=$APP_ID
X-Fuly-Burn-Portable=true
EOF
chmod 0644 -- "$desktop_tmp"
mv -f -- "$desktop_tmp" "$apps/$APP_ID.desktop"
trap - 0 HUP INT TERM

copied=0
for src in "$icons_src"/*/apps/"$APP_ID.png"; do
  [ -f "$src" ] || continue
  rel=${src#"$icons_src"/}
  mkdir -p -- "$(dirname -- "$icons/$rel")"
  cp -f -- "$src" "$icons/$rel"
  copied=$((copied + 1))
done
if [ "$copied" -eq 0 ]; then
  echo "fuly刻录：发布包里没有 $APP_ID.png 图标，无法完成桌面集成。" >&2
  exit 1
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q "$apps" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$icons" >/dev/null 2>&1 || true
fi

echo "已为当前用户注册 fuly刻录 的应用入口与 $copied 个图标："
echo "  $apps/$APP_ID.desktop"
echo "现在可以从应用菜单搜索「fuly刻录」启动；如果移动了解压目录，请在新位置重新运行本脚本。"
