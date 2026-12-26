FROM debian:trixie
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
 kwin-x11 kglobalacceld kwrite openbox metacity xfwm4 i3-wm sway xwayland xvfb xauth x11-utils x11-xserver-utils x11-xkb-utils xdotool \
 imagemagick ffmpeg dbus-x11 python3-xlib python3-pil python3-yaml procps fonts-dejavu-core fonts-liberation fonts-inter ibus fcitx5 fcitx5-frontend-gtk3 fcitx5-chinese-addons breeze-icon-theme \
 libx11-6 libxcomposite1 libxdamage1 libxext6 libxfixes3 libxrandr2 libasound2t64 libatk1.0-0t64 libatk-bridge2.0-0t64 \
 libatspi2.0-0t64 libcairo2 libcups2t64 libdbus-1-3 libexpat1 libgbm1 libnspr4 libnss3 libpango-1.0-0 libudev1 libxcb1 \
 libxkbcommon-x11-0 libxkbcommon0 libgtk-3-0t64 libsecret-1-0 xdg-utils libegl1 libgl1 libgl1-mesa-dri libvulkan1 mesa-vulkan-drivers curl openssl
RUN useradd -m -u 1000 t
USER t
WORKDIR /home/t
