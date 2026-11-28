#!/usr/bin/env bash
# Build Relapse Synapse UI as a single AppImage.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
APPDIR="$HERE/AppDir"
TOOL="${APPIMAGETOOL:-/tmp/opencode/appimagetool-x86_64.AppImage}"
OUT="${OUTPUT:-$HERE/Relapse-Synapse-UI-x86_64.AppImage}"
BIN="$HERE/target/release/relapse-ui"
ICON="$HERE/packaging/relapse-ui-synapse-style.svg"
if [[ ! -f "$ICON" ]]; then
  ICON="$HOME/.local/share/icons/hicolor/scalable/apps/relapse-ui-synapse-style.svg"
fi

[[ -x "$BIN" ]] || { echo "missing release binary: $BIN" >&2; exit 1; }
[[ -x "$TOOL" ]] || { echo "missing appimagetool: $TOOL" >&2; exit 1; }

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/lib" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
         "$APPDIR/usr/share/glib-2.0" \
         "$APPDIR/usr/share/ca-certificates"

install -Dm755 "$BIN" "$APPDIR/usr/bin/relapse-ui"
if [[ -f "$ICON" ]]; then
  install -Dm644 "$ICON" "$APPDIR/usr/share/icons/hicolor/scalable/apps/relapse-ui-synapse-style.svg"
fi

cp -a /usr/share/glib-2.0/schemas "$APPDIR/usr/share/glib-2.0/" 2>/dev/null || true
if [[ -d /usr/share/gtksourceview-5 ]]; then
  cp -a /usr/share/gtksourceview-5 "$APPDIR/usr/share/"
fi
if [[ -f /etc/ssl/certs/ca-certificates.crt ]]; then
  cp /etc/ssl/certs/ca-certificates.crt "$APPDIR/usr/share/ca-certificates/ca-certificates.crt"
fi

# Optional: include an rscripts key in the AppImage for recipients who do not
# have their own. Once bundled, the key is public: AppImages are squashfs
# images and can be extracted by anyone. Use a dedicated/low-privilege key.
EMBED_DIR="$APPDIR/usr/share/relapse-ui-synapse-style"
if [[ "${EMBED_RSCRIPTS_KEY:-0}" == "1" ]]; then
  key="${RSCRIPTS_API_KEY:-}"
  if [[ -z "$key" ]]; then
    local_config="$HOME/.config/relapse-ui-synapse-style/config.json"
    if [[ -f "$local_config" ]]; then
      key="$(python3 - "$local_config" <<'PY'
import json, sys
try:
    with open(sys.argv[1]) as handle:
        data = json.load(handle)
except Exception:
    sys.exit(0)
for name in ("rscripts_api_key", "api_key"):
    value = data.get(name)
    if isinstance(value, str) and value.strip():
        print(value.strip())
        break
PY
)"
    fi
  fi
  [[ -n "$key" ]] || {
    echo "EMBED_RSCRIPTS_KEY=1 but no key found in RSCRIPTS_API_KEY or $HOME/.config/relapse-ui-synapse-style/config.json" >&2
    exit 1
  }
  mkdir -p "$EMBED_DIR"
  EMBED_KEY="$key" python3 -c \
    'import json,os; print(json.dumps({"rscripts_api_key": os.environ["EMBED_KEY"]}))' \
    > "$EMBED_DIR/config.json"
  chmod 600 "$EMBED_DIR/config.json"
  echo "embedded rscripts API key into AppImage - treat that key as public"
else
  echo "no rscripts API key embedded (set EMBED_RSCRIPTS_KEY=1 to include one)"
fi

cat > "$APPDIR/usr/share/applications/relapse-ui-synapse-style.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Version=1.0
Name=Relapse Synapse UI
GenericName=Relapse Script Editor
Comment=Synapse X-style UI-only front-end for Relapse
Exec=relapse-ui
Icon=relapse-ui-synapse-style
Terminal=false
StartupNotify=true
StartupWMClass=com.example.relapse_ui
Categories=Development;
EOF
cp "$APPDIR/usr/share/applications/relapse-ui-synapse-style.desktop" \
   "$APPDIR/relapse-ui-synapse-style.desktop"
if [[ -f "$APPDIR/usr/share/icons/hicolor/scalable/apps/relapse-ui-synapse-style.svg" ]]; then
  cp "$APPDIR/usr/share/icons/hicolor/scalable/apps/relapse-ui-synapse-style.svg" \
     "$APPDIR/relapse-ui-synapse-style.svg"
fi

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(cd "$(dirname "$0")" && pwd)"
export APPDIR="$HERE"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export GSETTINGS_SCHEMA_DIR="$HERE/usr/share/glib-2.0/schemas"
export GTK_DATA_PREFIX="$HERE/usr"
if [ -f "$HERE/usr/share/ca-certificates/ca-certificates.crt" ]; then
  export SSL_CERT_FILE="$HERE/usr/share/ca-certificates/ca-certificates.crt"
  export CURL_CA_BUNDLE="$SSL_CERT_FILE"
fi
exec "$HERE/usr/bin/relapse-ui" "$@"
EOF
chmod +x "$APPDIR/AppRun"

declare -A SEEN=()
skip_lib() {
  case "$1" in
    *linux-vdso*|*ld-linux*|*/libc.so*|*libgcc_s.so*|*/libm.so*|*libpthread.so*|*libdl.so*|*librt.so*) return 0 ;;
    *) return 1 ;;
  esac
}

copy_one() {
  local path="$1" canonical base canonical_base
  [[ -n "${SEEN[$path]:-}" ]] && return
  SEEN[$path]=1
  skip_lib "$path" && return

  canonical="$(readlink -f "$path")" || return
  [[ -f "$canonical" ]] || return
  skip_lib "$canonical" && return

  base="$(basename "$path")"
  canonical_base="$(basename "$canonical")"
  install -Dm755 "$canonical" "$APPDIR/usr/lib/$canonical_base"
  if [[ "$base" != "$canonical_base" ]]; then
    ln -sfn "$canonical_base" "$APPDIR/usr/lib/$base"
  fi

  local dep dep_path
  while IFS= read -r line; do
    dep_path="$(awk '{print $3}' <<<"$line")"
    case "$dep_path" in /*) copy_one "$dep_path" ;; esac
  done < <(ldd "$canonical" 2>/dev/null || true)
}

while IFS= read -r line; do
  dep_path="$(awk '{print $3}' <<<"$line")"
  case "$dep_path" in /*) copy_one "$dep_path" ;; esac
done < <(ldd "$BIN")

echo "bundled $(find "$APPDIR/usr/lib" -maxdepth 1 -type f | wc -l) libraries"

rm -f "$OUT"
ARCH=x86_64 "$TOOL" "$APPDIR" "$OUT" >/dev/null
chmod +x "$OUT"
echo "created $OUT ($(du -h "$OUT" | cut -f1))"
