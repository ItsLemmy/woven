# Design sync

Syncs `app/design/tokens.toml` (code source of truth, `crate::tokens`) with the pen.dev design file `~/.cache/browser-explore/ilo-chrome.pen` (kept outside repo, #325) via the `pencil` MCP server (`execute` tool; `tools/design-tokens.py` converts formats, excluding `motion` tables). Run after merges touching `app/design/tokens.toml` or files named in a component's `context`.

## Code to pen

1. `tools/design-tokens.py to-pen > ~/.cache/browser-app-work/design-sync/variables.json`
2. Call `SetVariables(<payload>)` with `replace: false` (preserves design-only variables).
3. List components with `Get(n => n.reusable && n.context && Print(n.id, "|", n.name, "|", n.context))`, diff each file since pen's `sync-commit` (`git log --oneline <sync-commit>..origin/main -- <file>`), update drifted components, and report stale `context` paths.
4. Update hidden reference screenshot layers from `app/build/check/*.png`.
5. Record `SetVariables({"sync-commit": {type: "string", value: "<origin/main SHA>"}})`.

## Pen to code

1. Save `Print(GetVariables())` to `~/.cache/browser-app-work/design-sync/pen.json`.
2. Run `tools/design-tokens.py from-pen ~/.cache/browser-app-work/design-sync/pen.json` (aliases, themed values, and alpha on `rgb` colours need code edits first; new pen-only variables are added to `tokens.toml` with their drawing code).
3. Verify with `cargo test --release --lib` and include before/after captures in the PR.
