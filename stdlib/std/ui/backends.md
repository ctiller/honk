# Window backends

[Widgets](../ui.honk) use [ui::Window](window.honk). Keep the application
inside a function with `excl ui::Window` in its row. Begin and close can
shrink retained buffers. Lend the Chrome state and its transport state
exclusively for their handler regions. Select a handler at
the process boundary. One handler owns one window on the calling thread.

```honk
var state = ui::WindowsState {};
with win32::Native {
    with ui::Windows(state) {
        run()
    }
}
```

Layer 0 exposes [Win32](../os/win32.honk). Only its
[native handler](../os/win32/native.honk) binds the system DLLs.
Layer 1's [Windows handler](windows.honk) consumes Win32. The
[Chrome handler](chrome.honk) consumes a Browser transport that serves
the [canvas client](chrome.html), receives one 36-byte event and replies
with one frame. The transport decides where to listen. A browser window
uses its viewport size. A Windows window starts at the requested outer size.

Windows can return a Tick on idle. Set `WindowsState.tick_ms` to 1..120
for the queue wait in milliseconds (larger values clamp to 120). Zero
disables ticks. Measure elapsed time through Clock across all events,
since input may keep the queue busy.

After open, defer close. A Tick allows skipping paint. Each other event
except Close or Error needs one complete begin/present pair.
Use input and run the layout to get actions,
update the model, then call paint (which begins the frame), run the layout
again and present. Use stable positive IDs for controls. Tab follows the
previous frame's enabled controls. A decimal field edits ASCII input at
the end of its buffer and replaces its contents on the first keystroke
after focus. Validate the number in the application.

Use UTF-8 labels, 0xRRGGBB colors and opaque RGBX images in top-down row
order. Image axes are 1..16384. Text clipping, fonts and scaling can vary
by backend. There is no IME, screen reader integration or general text
editor. The widgets use client pixels without application DPI scaling.

## Linux implementation plan

1. Introduce a layer 0 X11 capability with a native libX11 handler.
   Keep Display, Window, GC, XImage, event union layout and the
   WM_DELETE_WINDOW atom inside the backend. Start with little-endian
   x86-64 TrueColor. Check visual masks, stride and bits per pixel.
   Report unsupported visuals and missing displays through open.
2. Implement a layer 1 X11 handler for Window. Normalize Expose,
   ConfigureNotify, focus, close, pointer capture, wheel buttons and key
   events to Event. Paint into a backing pixmap, convert RGBX into
   the negotiated visual, use Xft for UTF-8 labels and XCopyArea on
   present. Release native objects on resize, partial failure and close.
   Package the imports separately so a Linux process loads no Windows DLLs.
3. Replay the widget and editor traces against a fake X11 handler, then
   exercise the native backend under Xvfb and XWayland. Compare selected
   nodes, changes, exported data and solid-color pixels. Account for font
   differences. Test an absent display, resize, lost capture and cleanup.
   Running the full scene editor there also needs Linux Vulkan, memory,
   resource and argument handlers.
4. Add a separate Wayland capability and Window handler. Plan for xdg-shell
   configure acknowledgements, seat and keymap changes, scaled shared-memory
   buffers, frame callbacks and buffer release. Run the same traces under
   a headless compositor before testing a desktop session.
