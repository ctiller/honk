# Scene inspector

Build the [Honk tool](inspect.honk) on Windows x64 with [honkc](../../honkc/README.md).
From the repository root, render the [sample](fixtures/harbor.tscn) on a Vulkan adapter.

```powershell
build/honkc-graphics-pipe.exe build -O1 --trust=unverified --no-debug ports/godot/inspect.honk -o build/inspect.exe
build/inspect.exe ports/godot/fixtures res://harbor.tscn build/harbor.html 240 144
build/inspect.exe ports/godot/fixtures res://primitive/stage.tscn build/stage.html 240 144 --3d
```

Open `build/harbor.html` in a browser. Filter nodes by name or class.
Select a node to see its path, child count and local CanvasItem or Node3D properties.
Hover over the canvas for the original RGBA bytes. Zoom changes the display
scale. Fit returns to the available area.

```text
inspect PROJECT res://SCENE.tscn OUTPUT.html WIDTH HEIGHT [ADAPTER] [--3d] [--live]
```

Use a trusted project directory. Width and height are pixels from 1 to 4096.
Godot clamps SubViewport dimensions to at least 2. The inspector honors 1.
The adapter is a Vulkan index starting at zero. A successful run replaces the
output file. Rerun and refresh after an edit. The [offline viewer](inspector.html)
contains the scene data and uncompressed image, so large views cost memory.

The default view shows the [canvas](../../docs/status/godot.md).
Use `--3d` for the [mesh renderer](../../docs/status/godot_mesh.md) through
the current Camera3D. Without a camera the 3D view is empty. First use
can take several minutes while the driver compiles the shaders.

Each page shows one pass with a transparent background and default
viewport settings. The offline file is a read-only snapshot at instantiation.
Only the custom theme is read from `project.godot`, which may be absent.
There is no script execution, animation playback or 2D and 3D compositing.

## Live preview

Append `--live` to serve the loaded scene on IPv4 loopback. Open the
printed URL in Chrome. Leave the command running and use Ctrl+C to stop it.

```powershell
build/inspect.exe ports/godot/fixtures res://harbor.tscn build/harbor.html 240 144 --live
build/inspect.exe ports/godot/fixtures res://primitive/stage.tscn build/stage.html 240 144 --3d --live
```

For example, select Sailboat, change X to 146 and choose Set. Hide or show
a CanvasItem or Node3D, move a Node2D or Node3D in local coordinates,
set a CanvasItem's Z index, or make a Camera3D current. A Control's
position belongs to its layout. Position components accept values from
−1,000,000 to 1,000,000 and Z indices accept integers from −4096 to 4096.

Each tab replays up to 1024 edits against the scene loaded at startup.
Undo and Redo step through them. Reset returns to the initial view.
Editing after undo replaces the redo history. Download snapshot saves the
last successful preview as a standalone HTML file. Reloading the tab drops
the edits. Restart the command to load changed project files. The original
output file stays at its initial view and the inspector does not save
changes to Godot resources.

The [command handler](inspect_edits.honk) receives browser requests over
the [loopback effect](inspect_loopback.honk) and [HTTP adapter](inspect_http.honk).
Only run this on a trusted machine. Other local processes with the URL
can read the snapshot and request renders.

## Checks

Run the [comparison](inspect_fingerprint.py) against the [Godot script](inspect_oracle.gd)
with the [canvas check prerequisites](README.md#checks) and Python 3.10+.

```powershell
py ports/godot/inspect_fingerprint.py --honkc build/honkc-graphics-pipe.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe --device 0
```

Omit `--device` to check both indices 0 and 1. The default optimization is `--opt 1`.

The optional [browser check](inspect_browser.cjs) uses Node.js and Chrome.

```powershell
npm install --prefix build/inspect-browser playwright-core
$env:NODE_PATH = "$PWD/build/inspect-browser/node_modules"
node ports/godot/inspect_browser.cjs build/inspect.exe
```

Run the [live comparison](inspect_live_fingerprint.py) and
[Chrome checks](inspect_live_browser.cjs) with the built executable.

```powershell
py ports/godot/inspect_live_fingerprint.py --exe build/inspect.exe --godot build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe --device 0
node ports/godot/inspect_live_browser.cjs build/inspect.exe
```
