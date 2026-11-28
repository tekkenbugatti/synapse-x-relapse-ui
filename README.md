# Relapse / Synapse X-style GTK UI

A compact GTK4 + GtkSourceView 5 recreation of the supplied Synapse X screenshot.
It includes the custom title bar, Script tab strip, large dark editor, right-side
scripts area, and bottom action row.

This is a **UI-only front-end** apart from one explicit action:

- no Roblox interaction
- no Lua interpreter or local script execution
- no injection
- the **Launch** button runs `/home/emir/Downloads/relapse-launch-gui.sh` with the AppImage's library environment stripped, so the launcher uses system libraries

The **Execute** button serializes the active editor buffer into a Relapse
channel frame and writes it to the backend's local Unix socket. The status
label in the bottom-right shows the channel state.

The **Script Hub** button opens a separate window backed by the rscripts.net
public API. It can browse trending scripts, search, and load a script into a
new editor tab. Loading a script never executes it - you still press Execute.

## CachyOS / Arch Linux

```bash
sudo pacman -S --needed rust gtk4 gtksourceview5
cargo run
```

Release build:

```bash
cargo build --release
```

AppImage:

```bash
./build-appimage.sh
```

The script produces `Relapse-Synapse-UI.AppImage` next to the source
tree. It bundles the Rust binary and its shared libraries; GTK data is read
from the bundled `usr/share` first and the host as a fallback.
`APPIMAGETOOL` and `OUTPUT` environment variables can override the tool and
output path.

To ship an AppImage that already has a working Script Hub key, build with:

```bash
EMBED_RSCRIPTS_KEY=1 ./build-appimage.sh
```

That copies the key from `RSCRIPTS_API_KEY`, or from your local config, into
`usr/share/relapse-ui-synapse-style/config.json` inside the AppImage. The app
uses it only when the recipient has no user config of their own.

**Warning:** anyone who receives that AppImage can extract the key. Use a
dedicated key, not your primary one.

The KDE launcher entry runs that AppImage directly; a ready-to-install copy is
included under `packaging/`.

The app resolves the active launcher profile socket automatically, e.g.
`/tmp/relapse-Default.sock` for the `Default` profile in
`~/.config/relapse/config.json`. Legacy `/tmp/relapse.sock` is used as a
fallback. For isolated testing:

```bash
RELAPSE_SOCKET=/tmp/test.sock cargo run
```

## Scripts folder

The sidebar and the Open/Save dialogs use `~/relapse-scripts-tmpdir` as the
primary scripts folder. Override it with `RELAPSE_SCRIPTS_DIR` (or
`RELAPSE_WORKSPACE`), or set `scripts_dir` in
`~/.config/relapse-ui-synapse-style/config.json`. Click a script in the
sidebar to load it into a new tab. Press the ↻ button beside the `Scripts:`
header to rescan the folder and refresh the list and folder path.

## Script Hub API key

The hub resolves the rscripts.net API key in this order:

1. `RSCRIPTS_API_KEY`
2. `~/.config/relapse-ui-synapse-style/config.json`
3. the optional key bundled inside the AppImage

The config file looks like:

```json
{
  "rscripts_api_key": "YOUR_KEY_HERE"
}
```

Keep that file private (`chmod 600`). The key is not compiled into the binary.

## App launcher

A `.desktop` entry and SVG icon are included in `packaging/`. To install them:

```bash
install -Dm644 packaging/relapse-ui-synapse-style.desktop \
  ~/.local/share/applications/relapse-ui-synapse-style.desktop
install -Dm644 packaging/relapse-ui-synapse-style.svg \
  ~/.local/share/icons/hicolor/scalable/apps/relapse-ui-synapse-style.svg
```

The entry launches `Relapse-Synapse-UI.AppImage` directly.
Search for **Relapse Synapse UI** in KDE Plasma's application launcher.

Remember to update the `Exec=` line in the `.desktop` file to the absolute path
where you placed the AppImage.
