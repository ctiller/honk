# Build projects and tools

Run the [Honk CLI](build.honk) from the repository root on Windows x64.
The following setup uses WSL, a Linux [honkc](../../honkc/README.md) seed
at `build/honkc`, and the WSL package `gcc-mingw-w64-x86-64`. Rebuild
the compiler once to pick up the Windows target.

```powershell
wsl.exe -e ./build/honkc build --backend x64 -O1 --trust=unverified --no-debug honkc/main.honk -o build/honkc-pe
wsl.exe -e ./build/honkc-pe build --backend x64 --cc x86_64-w64-mingw32-gcc -O0 --trust=unverified --no-debug ports/godot/build.honk -o build/godot.exe
build/godot.exe tools
build/godot.exe build ports/godot/fixtures build/Harbor.exe --scene res://harbor.tscn --size 240 144
build/Harbor.exe
```

`tools` compiles the [player](scene_player.honk), [inspector and editor](inspector.md)
and [UI tests](ui_test.honk), then runs the tests. Set `HONKC` to override
`./build/honkc-pe` and `HONK_WIN_CC` for the MinGW GCC path. A compiler
ending in `.exe` runs directly on Windows. Other compiler paths run
under WSL. Both use `--backend x64 -O0`. Run `tools` after engine changes
or if the cached template is invalid.
`build` reuses `build/honk-player-x64.exe` and compiles it if missing.

## Project builds

```powershell
build/godot.exe build my-project build/Demo.exe
build/godot.exe build ports/godot/fixtures build/Stage.exe --scene res://primitive/stage.tscn --size 192 128 --3d
build/Stage.exe --snapshot build/Stage.html
```

Set `run/main_scene` in the project's `project.godot` or pass `--scene`.
Use a `res://` path to a supported text scene. Projects using a `uid://`
main scene need the path override. The default viewport is 1152 × 648.
The builder joins section and key names. For the main scene, viewport
size and project theme it recognizes the Windows x64 platform tags
`windows`, `pc`, `x86_64` and `64`. Other feature tags are ignored.
`--size` overrides both dimensions (1 through 4096). For example,

```ini
[application]
run/main_scene="res://harbor.tscn"
[display]
window/size/viewport_width=240
window/size/viewport_height=144
```

Choose canvas rendering by default or pass `--3d` for a spatial scene.
Supply an existing output directory and a new `.exe` name or a previous
scene build. The [exporter](scene_export.honk) checks the scene with the
resource loader, records the bytes read through `tscn::Resources`, and
atomically writes a player with an [embedded archive](scene_bundle.honk).
It checks CRC-32 on the cached player and scene data to detect accidental
damage. Use a trusted compiler and cache. The archive carries the
project theme path and viewport settings. It does not copy
the whole project. Rendering and instantiation happen at launch.

Copy the executable alone to a Windows machine with a compatible Vulkan
driver. The resizable player runs canvas [AnimatedSprite2D](animation.honk)
autoplay. Space pauses or resumes, Right steps once while paused and
Escape exits. Only the sprite playheads advance. Other scene state and
3D views stay static. There is no script execution or physics loop.

```powershell
build/godot.exe build ports/godot/fixtures build/Beacon.exe --scene res://beacon.tscn --size 240 144
build/Beacon.exe --snapshot build/Beacon.html --frame 35
build/Beacon.exe
```

`--snapshot OUTPUT.html` saves the inspector view without opening a window.
Add `--frame N` to advance N process ticks before capture (0 through 3600,
default 0). Each tick is 1/60 second. Interactive playback measures elapsed
time through Clock and catches up at most 250 ms per event. Append
`--device N` to either invocation to select a Vulkan adapter (default 0).

## Comparisons

Use the [reference and Vulkan prerequisites](README.md#checks), Python 3.10+
with the `py` launcher, Node.js and Chrome. Set `GODOT` to override
`build/parity-references/godot-bin/Godot_v4.7.2-stable_win64_console.exe`.

```powershell
npm install --prefix build/inspect-browser playwright-core
$env:NODE_PATH = "$PWD/build/inspect-browser/node_modules"
build/godot.exe compare 0
```

After `tools`, `compare [ADAPTER]` runs the desktop isolation test, the
[standalone build comparison](build_fingerprint.py), then the offline, live
and editor [fingerprinters](inspector.md#checks). It stops on a failed
command. The project check moves the source directory before launch and
compares trees and RGBA bytes with Godot on the same GPU. For animation
it sends Godot the specified number of internal process notifications
at 60 Hz. On a private desktop the native tests compare individual
steps against a 17-color Godot sequence and check for sustained playback
before and after pausing. Chrome runs headless.
