#!/bin/sh
# Builds the program for Linux out of the archives that package.ps1 made on Windows, and puts it beside them.
#
#   ./package-linux.sh downloads
set -eu
ONESONA_DOWNLOADS=$(cd "$1" && pwd)
export ONESONA_DOWNLOADS
cd "$(dirname "$0")"
npm --prefix studio ci

# What the editor needs to play the sounds of avatars. All plugins of GStreamer together would add ten times as much.
plugins=$(mktemp -d)
for name in app audioconvert audiofx audioresample autodetect coreelements debugutilsbad ogg playback pulseaudio typefindfunctions volume vorbis wavparse; do
    cp "/usr/lib/$(uname -m)-linux-gnu/gstreamer-1.0/libgst$name.so" "$plugins"
done
export GSTREAMER_PLUGINS_DIR="$plugins"

cd app/window
../../studio/node_modules/.bin/tauri build -- --locked
mv ../target/release/bundle/appimage/Onesona_*.AppImage "$ONESONA_DOWNLOADS/Onesona.AppImage"
