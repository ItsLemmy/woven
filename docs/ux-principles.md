# UX principles

Guides unrecorded Arc details and woven-only surfaces (like agents). Measured Arc/Dia values live in [ux-spec.md](ux-spec.md); rewrite a principle if a measurement contradicts it.

1. **Spatial anchoring**: give every new surface a place; it enters from and leaves to that place. Click-opened surfaces anchor to the clicked control; key-opened ones sit where ⌘T opens. Pickers reserve their target slot while open. Cross-Space background activity (media, agent tasks) sits at the sidebar's foot and leaves once seen finished.
2. **Gestures use springs; keys/clicks use fixed curves**: release gestures onto a velocity-carrying spring; keys/clicks use short fixed curves. One swipe moves one thing (one Space, never carrying into Library, or one list).
3. **One change at a time**: let the acted-on surface finish leaving before applying the downstream switch/list change; stagger parts in visual order.
4. **Readable at once**: content is legible and accepts input within ~130 ms; trailing motion must never block input.
5. **Confirm local changes in place**: animate a glyph changing on the same control (reload/stop, copy check); swap instantly when switching tabs/Spaces. One shape per action: ✕ closes, − unloads, trash removes.
6. **Wait for intent**: edge hovers, pulls, and drags need a threshold and ready state; preview drop targets in place and commit on release.
7. **Quiet controls, loud thresholds**: reserve haptics, glows, and overshoot for threshold crossings. Everyday buttons show quiet hover feedback (plate/fill/tint) unless measured still; hover fills switch in 1 frame (only selected row eases back). Hide contextual controls when there is nothing to act on; dim permanent fixtures.
8. **Forgive rather than forbid**: destructive actions undo on the window's single ⌘Z stack without prompting (private windows keep undo in memory only). Confirm only unrecoverable actions: Clear History, deleting a profile, removing an extension, deleting kept agent conversations.
9. **Teach keys in context**: buttons with shortcuts show them (`ESC`, `↩`); undo toasts name `⌘Z`.
10. **Modifiers change destination, not action**: add destinations via modifiers (`⌥` = split beside page, `⌘` = background tab, `⇧⌘` = foreground) consistently across command bar, sidebar, and page.
11. **Delight on rare paths only**: hot paths stay plain, instant, and fire on mouse-down when drag can carry the action; command bar opens/closes in 1 frame.
12. **Pay when looked at**: load page-opened background links immediately; defer restored and `⌘↩` tabs until viewed.

## Open (unrecorded Arc details; PR calls hold until measured)

- Dialog/form theme tinting; outside-click dialog cancel; Reduce Motion behavior; non-reload glyph animations (`−` → `✕`); pinned extension hover visibility; permission prompt anchor (ours: under URL field); URL-field command bar position from revealed sidebar (ours: centred); favorite overflow past 40% sidebar height (ours: scrolls with list).
