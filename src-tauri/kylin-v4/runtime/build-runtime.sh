#!/usr/bin/env bash
# 生成「自带运行库」：Ubuntu 18.04(bionic) 的 GTK 3.22 + WebKitGTK 4.0(2.28) + glibc 2.27
# 必须在 arm64 的 ubuntu:18.04 容器里执行；产物：/out/v4-runtime.tar.gz、/out/loaders.cache
set -euxo pipefail
export DEBIAN_FRONTEND=noninteractive

# bionic 已 EOL，切到 old-releases
sed -i 's/archive.ubuntu.com/old-releases.ubuntu.com/g; s/security.ubuntu.com/old-releases.ubuntu.com/g' /etc/apt/sources.list

apt-get update
apt-get install -y --no-install-recommends \
  libgtk-3-0 libwebkit2gtk-4.0-37 libgdk-pixbuf2.0-bin adwaita-icon-theme

RT=/opt/fuly-burn/runtime

# 生成指向「最终安装路径」的 pixbuf loader 缓存，否则离开 bionic 后图片加载器找不到
# 2.36 的包安装时（postinst 触发器）已经生成过 loaders.cache，这里只改路径，避免依赖 query 工具
mkdir -p /out
CACHE=/usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache
if [ -f "$CACHE" ]; then
  sed "s#/usr/#${RT}/usr/#g" "$CACHE" > /out/loaders.cache
else
  /usr/bin/gdk-pixbuf-query-loaders \
    /usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders/*.so \
    | sed "s#/usr/#${RT}/usr/#g" > /out/loaders.cache
fi
test -s /out/loaders.cache

# 瘦身
rm -rf /var/lib/apt/lists/* /usr/share/doc /usr/share/man /usr/share/locale/* /usr/share/fonts

tar -C / \
  --exclude=./proc --exclude=./sys --exclude=./dev --exclude=./run --exclude=./tmp \
  --exclude=./out --exclude=./src --exclude=./var --exclude=./usr/bin --exclude=./usr/sbin \
  --exclude=./bin --exclude=./sbin \
  -czf /out/v4-runtime.tar.gz .

ls -lh /out
