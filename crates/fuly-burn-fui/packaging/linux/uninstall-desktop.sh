#!/bin/sh
# 移除 install-desktop.sh 为当前用户注册的应用入口与图标。
# 不删除可执行文件，也不改动应用配置。
set -eu

APP_ID=com.fu.fuly-burn
data_home=${XDG_DATA_HOME:-${HOME:?}/.local/share}
apps=$data_home/applications
icons=$data_home/icons/hicolor
entry=$apps/$APP_ID.desktop

removed=0
if [ -f "$entry" ] && grep -q '^X-Fuly-Burn-Portable=true$' "$entry"; then
  rm -f -- "$entry"
  removed=1
fi

for icon in "$icons"/*/apps/"$APP_ID.png"; do
  [ -f "$icon" ] || continue
  rm -f -- "$icon"
  removed=1
done

if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$apps" ]; then
  update-desktop-database -q "$apps" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$icons" >/dev/null 2>&1 || true
fi

if [ "$removed" -eq 1 ]; then
  echo "已移除当前用户的 fuly刻录 应用入口与图标；可执行文件与用户配置未改动。"
else
  echo "当前用户没有由便携包注册的 fuly刻录 应用入口或图标。"
fi
