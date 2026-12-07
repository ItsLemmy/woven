# woven-primitives: agent rules

A headless GPUI primitive SDK. Read `README.md` for the idioms and `CATALOG.md` for what already exists before writing anything. The repo root `AGENTS.md` still applies.

## Invariants

1. **Zero domain dependencies.** The crate depends only on `gpui` and `unicode-segmentation`. It never imports `woven-ui`, `woven-text-input`, `woven-core-ffi`, `app/src` or any browser type. If a primitive needs a domain fact, take it as a builder argument or callback.
2. **Areas stay independent.** `controls`, `overlays`, `collections` and `navigation` depend only on `foundation` and `text`, never on each other. A `Select` uses `Popup`, not `Popover`.
3. **No comments in `.rs` files.** `tools/check-lints.py` rejects every `//` and `///` line under `app/crates/`, tests included. Names carry the meaning: tests are sentences, and the reasoning goes in `README.md` or the commit message.
4. **No idle work.** Timers are one-shot `Task<()>` values held in state (`cx.spawn` plus `background_executor().timer`), and dropping the task cancels them. There are no intervals, no polling, and no `request_animation_frame` outside an active transition. An idle window renders zero frames.
5. **Overlays only through `Popup` or `Modal`.** Never call `deferred` or `Popper` directly. Overlay content captures only `Entity`, `FocusHandle` and `Rc` data, because a host may draw it in another window. A cross-window `OverlaySurface` returns its window from `window()` and its `offset()` (`surface_space + offset == owner_space`), sets `frame.bounds` in owner space, and hides on `close`; the owner `adopt`s that window and `release`s it when pooled. `Popup` handles the rest: focus, `focus_out`, blur within the window family, outside presses and unmount cleanup.
6. **One frame to open.** Overlay content paints in the frame of the opening press, with no clock advance.
7. **Closed costs nothing.** Overlay state that only matters while open goes in `keyed_when`, not `keyed`, and a closed cell renders only its trigger. `tests/hot_path.rs` counts creations with `keyed_creations()`.

## Rule of Two

Behaviour used by one primitive lives in that primitive's file. When a second primitive needs it, it moves into `src/<area>/support.rs`. When a second area needs it, it moves into `foundation/` as an additive change: new functions or methods only, with no existing signature changed. List each hoist in `CATALOG.md`.

Foundation helpers that already exist: `Bound::latest` (read an uncontrolled value written earlier in the same frame), `bind::{Callback, keyed_when}`, `focus::{focus_handle, keyed_focus}`, `AnchorHandle::keyed`, `roving::{Rove, rove, rove_on, focus_key, focused_key}`, `motion::{now, Transition, drive, reveal}`, `styling::{item_id, part_item_id}`, `range::{snap_step, decimals, round_to}`, `text::{TextHooks, keyed_input, wire_text, focus_input}` and `window_ui::{defer_update, defer_notify}` (inside `on_focus_in` and `on_focus_out` handlers). Use them instead of writing local copies.

## Styling contract

Every primitive offers three levels with one type. Keep all three working:

1. **Themed** (default): private `themed_<part>` recipes in the primitive's file read only `Theme` tokens and hard-code no colours.
2. **Adjusted:** `Styled` methods refine the root; `.style_root(..)` and `.style_part(Part, ..)` closures run after the recipe and get the snapshot. A closure may add children, such as a glass backdrop layer or a badge. Injected children must not occlude, so presses and hit-testing still reach the part.
3. **Replaced:** `.unstyled()` skips every recipe; `.render(..)` or `.render_item(..)` swaps the visuals. Role, keys, focus and `on_change` must still work.

Roots come only from `a11y::node(id, role)`. Parts are `Stateful<Div>` with id `part_id(&root, "<part>")`. Declare a primitive with `impl_primitive!`.

## Test bar

- **Per primitive** (`src/<area>/tests/` or in-file): one `#[gpui::test]` each for the keyboard path, the pointer path, controlled versus uncontrolled, and disabled plus role.
- **Idle:** a test that settles the primitive (open, focused or after its timers) and then advances the clock one hour with zero extra renders. Copy `idle_for_an_hour` from `tests/hot_path.rs`.
- **Cross-primitive** behaviour (layers, focus return, IME, multi-window, host seam, composition) goes in `tests/*.rs` against the public API only, using `tests/common`.
- Use `test_support` (`tap` for keyboard clicks, `activate` before focus-sensitive steps, `advance` for time). Never sleep.

## Adding a primitive: five steps

1. Check `CATALOG.md` and `foundation/` for the behaviour you need, and reuse it.
2. Write `src/<area>/<name>.rs`: a `RenderOnce` builder `X::new(id)`, semantic values through `Controlled<T>`, interaction state in `keyed(..)`, a snapshot, a part enum and `impl_primitive!`. Register any key bindings in the area's `init`.
3. Write the four tests and the idle test, then add a cross-primitive scenario under `tests/` if the primitive nests in or hosts others.
4. Add a story to `examples/showcase/pages/<area>.rs`.
5. Add the primitive's row to `CATALOG.md`, then run:

```sh
cd app
cargo test --profile fast -p woven-primitives --lib --tests
rustfmt --check <every .rs file you touched>
cd .. && python3 -I tools/check-lints.py
```
