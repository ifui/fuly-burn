#!/usr/bin/env bash
# 在 ubuntu-22.04-arm 宿主机上，把容器产出的 AppDir 打成 deb 与 AppImage。
# 容器（CentOS 7）里没有 dpkg，下载 appimagetool 也不方便，所以打包放在宿主机。
set -euo pipefail

cd "$(dirname "$0")/../.."

APP=pkg/FulyBurn.AppDir
ROOT=pkg/deb-root
VERSION=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -1)

# ---------- deb ----------
rm -rf "$ROOT"
mkdir -p "$ROOT/opt/fuly-burn/bin" "$ROOT/usr/bin" \
         "$ROOT/usr/share/applications" \
         "$ROOT/usr/share/icons/hicolor/128x128/apps" \
         "$ROOT/usr/lib/udev/rules.d" "$ROOT/etc/sudoers.d" "$ROOT/DEBIAN"

cp "$APP/usr/bin/fuly-burn" "$ROOT/opt/fuly-burn/bin/"
cp -r "$APP/usr/lib" "$ROOT/opt/fuly-burn/lib"
cp -r "$APP/usr/share/glib-2.0" "$ROOT/opt/fuly-burn/share"
cp "$APP/usr/share/applications/fuly-burn.desktop" "$ROOT/usr/share/applications/"
cp "$APP/usr/share/icons/hicolor/128x128/apps/fuly-burn.png" \
   "$ROOT/usr/share/icons/hicolor/128x128/apps/"
cp src-tauri/linux/70-fuly-burn.rules "$ROOT/usr/lib/udev/rules.d/70-fuly-burn.rules"
cp src-tauri/linux/sudoers-fuly-burn "$ROOT/etc/sudoers.d/50-fuly-burn"
chmod 0644 "$ROOT/usr/lib/udev/rules.d/70-fuly-burn.rules"
chmod 0440 "$ROOT/etc/sudoers.d/50-fuly-burn"

# 启动器：让系统 GTK 3.18 让位给自带的 3.22；X11、字体、webkit 仍用系统
cat > "$ROOT/usr/bin/fuly-burn" <<'EOF'
#!/bin/sh
PREFIX=/opt/fuly-burn
export LD_LIBRARY_PATH="$PREFIX/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export GSETTINGS_SCHEMA_DIR="$PREFIX/share/glib-2.0/schemas"
export GDK_BACKEND=x11
export GIO_USE_VFS=local
export NO_AT_BRIDGE=1
exec "$PREFIX/bin/fuly-burn" "$@"
EOF
chmod 0755 "$ROOT/usr/bin/fuly-burn"

cat > "$ROOT/DEBIAN/control" <<EOF
Package: fuly-burn
Version: ${VERSION}
Architecture: arm64
Maintainer: xiaofu
Section: utils
Priority: optional
Depends: libwebkit2gtk-4.0-37
Recommends: dvd+rw-tools, xorriso, genisoimage
Description: fuly刻录 - CD/DVD/蓝光数据光盘刻录工具
 自带上游 GTK 3.22 运行库，可在只有 glibc 2.23 / GTK 3.18 的麒麟 V4 上运行。
EOF
chmod 0644 "$ROOT/DEBIAN/control"

mkdir -p dist-artifacts
dpkg-deb --build --root-owner-group "$ROOT" \
  "dist-artifacts/FulyBurn_${VERSION}_linux-arm64-kylin-v4.deb"

# ---------- AppImage ----------
cp "$APP/usr/share/applications/fuly-burn.desktop" "$APP/fuly-burn.desktop"
cp "$APP/usr/share/icons/hicolor/128x128/apps/fuly-burn.png" "$APP/fuly-burn.png"
ln -sf fuly-burn.png "$APP/.DirIcon"

cat > "$APP/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export GSETTINGS_SCHEMA_DIR="$HERE/usr/share/glib-2.0/schemas"
export GDK_BACKEND=x11
export GIO_USE_VFS=local
export NO_AT_BRIDGE=1
exec "$HERE/usr/bin/fuly-burn" "$@"
EOF
chmod 0755 "$APP/AppRun"

# appimagetool 自己也是 AppImage，这里在 22.04 宿主机上跑（glibc 满足），
# 产物的 runtime 为老 glibc 兼容版本，麒麟 V4 可直接执行。
# appimagetool 的发布仓库换过一次地址，两个都试
TOOL_URLS="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-aarch64.AppImage
https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-aarch64.AppImage"
TOOL=""
for url in $TOOL_URLS; do
  if curl -fsSL --retry 3 -o /tmp/appimagetool "$url"; then TOOL=/tmp/appimagetool; break; fi
done

if [ -n "$TOOL" ]; then
  chmod +x "$TOOL"
  if ARCH=aarch64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "$APP" \
      "dist-artifacts/FulyBurn_${VERSION}_linux-arm64-kylin-v4.AppImage"; then
    echo "AppImage 打包完成"
  else
    echo "AppImage 打包失败（deb 仍可用）" >&2
  fi
else
  echo "下载 appimagetool 失败，跳过 AppImage（deb 仍可用）" >&2
fi

ls -lh dist-artifacts
