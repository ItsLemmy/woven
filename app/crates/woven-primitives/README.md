# woven-primitives

Headless, themeable GPUI primitives. The crate depends only on `gpui` and `unicode-segmentation`. It never depends on the browser, `woven-ui` or `woven-text-input`. Import it as `use woven_primitives as wp;` and call `wp::init(cx)` once at startup.

`.rs` files under `app/crates/` carry no comments (`tools/check-lints.py`). Design notes and idioms live here, and tests are named as sentences.

## Layout

| Area | Owns |
|---|---|
| `foundation/` | state binding, styling, theme, actions and key contexts, the per-window layer stack, overlays, focus, pure machines (placement, presence, hover intent, corridor, collection navigation, type-ahead, selection, highlight), interaction helpers (press, drag, roving, hover) and the probe |
| `text/` | `TextBuffer`, `TextInput`, `TextElement`, text actions (`woven_text::*`) |
| `controls/`, `overlays/`, `collections/`, `navigation/` | one file per primitive, each area with its own `init` |
| `examples/showcase/` | a story browser: `cargo run --profile fast -p woven-primitives --example showcase` |

Areas depend only on `foundation` and `text`, never on each other. When an area needs something foundation lacks, build it in `src/<area>/support.rs` and list it under "Foundation gaps" in the PR.

## State ownership

1. Every UI primitive is `#[derive(IntoElement)]` plus `RenderOnce`, built as `X::new(id)`. The only `Render` entity is the low-level `text::TextInput` engine (wrapped by `TextField`, `SearchField`, `NumberField`, `Combobox`, and `CommandPalette`).
2. Semantic values (checked, value, open, selected tab, expanded set) use `Controlled<T>`. `.value(v)` makes it controlled; otherwise a keyed `Entity<T>` under the primitive's id holds it. `on_change` fires in both modes.

   ```rust
   let checked = self.checked.bind(&self.id, window, cx);
   checked.get();
   checked.set(next, window, cx);
   ```

   `Bound::set` on an uncontrolled value writes the slot and notifies the owning view. A controlled value is left alone; only `on_change` runs. Setting an equal value does nothing.
3. Interaction state (timers, type-ahead buffer, corridor, drag session, presence, roving handles) lives in `keyed(&id, "slot", window, cx, init)`. It is never controlled and never rebuilt per frame.
4. Primitives the app drives imperatively (`TextInput`, `Toaster`, `TreeState`, `ComboboxState`, `CommandState`) take `.state(&Entity<_>)`. Without it they make the same entity through `keyed`, so there is one code path.
5. Text is never value-controlled. `Entity<TextInput>` is the source of truth, and `set_text` is refused while composing.

Binding rules:

- Never call a user callback inside `entity.update(..)`. Clone the `Rc<dyn Fn>` out, end the update, then call it.
- Render is pure with respect to focus. An open or close edge seen in render updates keyed state without `notify` and runs focus effects in `window.defer(cx, ..)`.
- Timers are one-shot `Task<()>` values kept in state (`cx.spawn` plus `background_executor().timer(d)`). Dropping the task cancels it. No intervals.
- Pure machines take `now: Instant`. Bindings read `cx.background_executor().now()` so tests drive time with `advance_clock`.
- Hover, active and focus-visible looks use GPUI's `.hover`, `.active` and `.focus_visible`, which cost no re-render. Snapshots carry only semantic state.
- Hot-path closures capture `Rc`, `Entity` or `SharedString`. Build no `String` or `Vec` per frame. Large collections use `uniform_list`.

## Styling

A primitive holds a `Styling<Snapshot, Part>` and declares itself with one macro, which implements both `Primitive` and `gpui::Styled` (targeting the root refinement):

```rust
#[derive(Clone, Copy, PartialEq)]
pub enum CheckboxPart { Indicator, Label }

pub struct CheckboxSnapshot { pub checked: Toggled, pub disabled: bool }

impl_primitive!(Checkbox { snapshot: CheckboxSnapshot, part: CheckboxPart });
impl_primitive!(Other { snapshot: OtherSnapshot, part: OtherPart, field: looks });
```

Rendering a part goes through `Styling::part` (or `root`), which applies, in order: the theme recipe (skipped by `.unstyled()`), the caller's part closures in call order, then (root only) the `Styled` refinement.

```rust
let root = self.styling.root(node(self.id.clone(), Role::CheckBox), &snap, themed_root, window, cx);
let tick = self.styling.part(CheckboxPart::Indicator, div().id(part_id(&self.id, "indicator")), &snap, themed_indicator, window, cx);

fn themed_root(el: Stateful<Div>, snap: &CheckboxSnapshot, theme: &Theme) -> Stateful<Div> { .. }
```

- Recipes are private `themed_<part>` functions in the primitive's own file. `Theme` holds tokens only.
- Every part is a `Stateful<Div>` with id `part_id(&root_id, "<part>")`, displayed as `<root>-<part>`.
- `a11y::node(id, role)` is the only way to make a primitive root. It sets `.id`, `.role`, `.relative()` and the probe mark.

Callers get three levels with one type:

```rust
Checkbox::new("wifi").label("Wi-Fi")
Checkbox::new("wifi").rounded_full().style_part(CheckboxPart::Indicator, |el, s, _, _| el.when(s.checked == Toggled::True, |el| el.bg(red())))
Checkbox::new("wifi").unstyled().render(|s, _, _| my_tick(s))
```

## Theme

`Theme { mode, color, radius, space, text, shadow, motion, size }`, built by `Theme::light()`, `Theme::dark()`, `Theme::for_mode` or `Theme::matching(appearance)`.

- `Theme::of(window, cx) -> Rc<Theme>` returns the window override, else the app theme, else light.
- `Theme::set(theme, cx)` replaces the app theme and refreshes every window.
- `Theme::set_for_window(Some(theme) | None, window, cx)` overrides one window.
- Focus ring: `.focus_visible(theme.focus_ring())` or `focus_ring_inset()` draws a 2 px spread `BoxShadow` of the accent at alpha 0.45, the same technique as the browser's `keyboard_ring.rs`.
- Defaults: neutral surfaces, 1 px hairlines, 6 px radius, 13 px UI text, controls 24/28/34 px.
- Motion: small 110 ms, large 270 ms, settle 500 ms, hover open 500 ms, hover grace 400 ms, corridor 400 ms (`theme::CORRIDOR`), overlay slide at most 8 px.

## Keys

Discrete keys are actions in `foundation::actions` (`woven_primitives::*`), bound by `init` inside key contexts so hosts can rebind them. There are no global Tab bindings.

| Context | Keys |
|---|---|
| `WpFocusScope` | `tab` `FocusNext`, `shift-tab` `FocusPrev` |
| `WpList` | arrows `Move*`, `home`/`end` `MoveFirst`/`MoveLast`, page keys, `shift-up/down/home/end` `Extend*`, `enter`/`space` `Activate`, `cmd-a` (`ctrl-a` off macOS) `SelectAll` |
| `WpTree` (with `WpList`) | `right` `Expand`, `left` `Collapse` |
| `WpRoving` | arrows `Move*`, `home`/`end` |
| `WpRange` | `up`/`right` `Increment`, `down`/`left` `Decrement`, page keys and `shift-`arrows `*Large`, `home`/`end` |
| `WpRange dir=rtl` | horizontal arrows mirrored |
| `WpTextInput` | text actions in `text::keys` (`woven_text::*`) |

Set several contexts with one string, e.g. `.key_context("WpList WpTree")` or `"WpRange dir=rtl"`. Use raw `on_key_down` only for type-ahead characters (`key_char` with no cmd, ctrl or alt).

## Layers and dismissal

`WindowUi::of(window, cx)` is the per-window service, created on demand and dropped when the window closes. It owns the `DismissStack`, the `OverlayHost`, the tooltip `HoverGroup`, the IME composing flag, the window theme and per-type service slots (`ui.slot::<Toaster>(cx, init)`). `WindowUi::adopt(child, &owner_ui, cx)` makes a native child window share its owner's stack.

- Escape: `init` installs one keystroke interceptor. Plain `escape` closes the topmost layer whose policy is not `Escape::No`, unless an input is composing. `Escape::Consume` stops the key; `Escape::Observe` lets it continue.
- Outside press: a layer's surface asks `press_closes(layer, point)`, which is true outside the layer, its anchors and every layer above it, with no modal above.
- `LayerToken` keeps its layer alive; dropping it removes the layer.
- Primitives open overlays only through `Popup` or `Modal`, never `deferred` or `Popper` directly. Overlay content captures only `Entity`, `FocusHandle` and `Rc` data, so a host may render it in another window.

Focus models are fixed per primitive: roving focus (Tabs, Toolbar, RadioGroup, ToggleGroup, Menubar, Accordion headers, TagGroup, Breadcrumbs) or active descendant (ListBox, Select, Combobox, CommandPalette, Menu, Tree).

## Testing

Enable `test-support` (or run in-crate tests) for `woven_primitives::test_support`:

```rust
#[gpui::test]
fn space_checks_the_box(cx: &mut TestAppContext) {
    let cx = harness(cx, |_, _| Checkbox::new("wifi").label("Wi-Fi"));
    press(cx, "wifi");
    keys(cx, "space");
    advance(cx, 500);
}
```

- `harness(cx, render)` calls `init`, enables the probe and mounts `render` in a fresh window. `mount` also returns the `Entity<Harness>`, whose `renders()` counter proves idle windows stay idle.
- `press(cx, id)` clicks the centre of the probe mark for `id`; `hover`, `keys`, `type_text`, `advance(ms)`, `redraw` and `focused_in` cover the rest.
- `RenderCounter` counts renders in any view.

Before each commit run `cargo test --profile fast -p woven-primitives` and `python3 -I tools/check-lints.py`.

## Showcase

Each page in `examples/showcase/pages/<area>.rs` returns `Vec<Story>`; a story is `Story::new(id, title, Category::X, |window, cx| element).state(|window, cx| vec![(key, value)])`. Workers add stories only in their own page file. Capture mode: `--list-stories <file>` writes ids; `--story <id> --theme <light|dark> --capture <dir>` writes `<dir>/<id>.<theme>.marks.tsv` after two frames.
