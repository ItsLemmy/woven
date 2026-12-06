---
name: test-woven-app
description: Drive the real woven app headlessly on a private HiDPI stage display. Use it to verify Woven 2.0 UI changes in Dark and Light mode, through the probe's state and element verbs, real clicks and resized captures. Never use the owner's screen.
---

# Test the woven app

Use this to prove a UI change in the running app, not only in GPUI tests. Everything runs on a
private virtual display, so no window ever reaches the owner's screen and the app never activates.

## Preflight

1. Build the bundle: `cd app && ./build.sh` (gives `app/build/Browser.app`).
2. Check that this build isn't already running: `pgrep -fl "$PWD/app/build/Browser.app/"` must print
   nothing. Leave any other woven alone, such as `/Applications/woven.app`, which the owner uses.
3. The stage tool needs the Mac (its private `CGVirtualDisplay`), plus Screen Recording access for
   the shell that runs the script (ScreenCaptureKit captures). On Linux use `tools/headless.sh`.
   The verbs below work there too, but `clickid` there skips the occlusion check. Windows has every
   verb except the `*id` inputs.

## Run the smoke

```sh
tools/ui-smoke.sh            # WOVEN_APP=<Browser.app>, UI_SMOKE_OUT=<dir> to override
```

It starts `tools/stage-display.swift` (1440×900 points, 2880×1800 pixels, @2x) and
`tools/ui-fixtures/server.py` (`/light`, `/dark`, `/occupied`, `/download` on any
`*.localhost:<port>`). It launches woven with `HEADLESS_STAGE_DISPLAY=<id>`, `BROWSER_DRIVE=1` and the
throwaway profile `~/Library/Caches/woven-ui-smoke`, then walks three journeys in Dark and Light:

1. Empty Space at rest → click the bar → escape → the bar is back (`empty_field_hidden` false).
2. Open `light.` and `dark.localhost` pages, wait for two favicons, then Favorite one and Pin the other.
   Both must stay in the rail's elements.
3. One Field in Ask over `/light`, then click **Connect a provider**. Settings → Providers must be the
   key window.

It prints hot-path timings and `passed`, or `FAIL: <why>` with the log's tail. Its trap quits woven, the
stage and the fixtures, and checks that no woven process outlives the run.

## Inspect the output

The script prints the output directory. It holds `<name>.png` (resized with `sips -Z 1000`; read these),
`<name>@2x.png` (full Retina, only for hairlines and corners), `state-<step>.json`,
`elements-<step>.txt` and `browser.log`. Look at every capture in both themes. Check ink on glass,
favicon tinting (`/dark` has a dark-on-transparent icon), the rail, and the scrim edges.

## Drive it yourself

Send these lines on woven's stdin, one per line. Each one ends with `browser: drive N done, …`:

| Verb | Does |
| --- | --- |
| `state` | logs `browser: ui2 state {json}`: appearance, surface, rail_mode, space, selected, favorites, pinned, tabs, favicons_loaded, empty_field_hidden, modal, field_mode, settings_room, key_window |
| `elements` | logs `browser: element <role> <id> <x> <y> <w> <h> <label>` for each probed element painted in a shown window |
| `clickid <id>`, `rightclickid <id>`, `hoverid <id>` | waits up to 2 s for the element to be painted and on top, then posts real mouse events to its window. If it's covered, it fails with `occluded by <Class>` |
| `theme light\|dark\|system` | sets the app's own appearance in-process, never the Mac's |
| `run <Command>` | runs a named command, such as `run Favorite Tab`, `run Pin Tab`, `run New Tab` or `run Toggle Sidebar` |

Roles are `browser`, `rail`, `pill`, `modal` and `settings`. Expect reads to race the frame that
follows an action, so poll `state` or `elements` until the value settles, as the script does.

## Add probe marks

`woven_ui::probe` costs nothing unless `BROWSER_DRIVE` is set. Use `.children(probe::track(id,
label))` on a `relative()` element, or `probe::track_id(&element_id, label)`. `Cell` and `icon_button`
mark themselves already. A new window calls `probe::register(window, role, cx)` where it opens and
puts `.children(probe::frame())` first in its root, so each painted frame replaces the last one's
marks. Give marks stable, readable ids, such as `field-mode-ask`, `composer-connect` or
`settings-room-providers`.

## Safety

- Run only on the stage. Never use `BROWSER_DISPLAY=builtin`, plain `screencapture`, or the owner's
  tart VM. Capture with `tools/window-screenshot.sh <pid> out.png [all]`.
- Never change the Mac's appearance. Use the `theme` verb.
- Use only the throwaway profile. Never touch the owner's real browser profiles.
- Posted clicks can set `NSApp.active` to 1 inside the process, but the system's front app doesn't
  change. If in doubt, check with `lsappinfo front`.
- Clean up by closing stdin or killing the script. Closing the stage tool's stdin removes the display.
