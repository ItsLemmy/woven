# woven for iPhone (`mobile/ios`)

Native Swift on WebKit (`WKWebView`), replacing Safari on iOS 26+. Adds to root `AGENTS.md` (Chromium/core/GPUI/agent rules do not apply here).

## Sync contract (unverified across compilers)

- `IloSync` (`Sync/`) hand-codes the Spaces wire format `app/crates/woven-session/src/sync_spaces/entity.rs` reads and writes, and `Sync/Sources/IloSync/PasswordWrite.swift` hand-builds the record name `core/sync_guard.cc` expects. Changing either side requires updating both in one PR with tests on each.
- Local UI state (hiding a tile) never mutates synced account data; account writes must remain readable by desktop.

## Safety

- Sign in only to a local `ilo-server` with throwaway `check-...@example.org` accounts (or launch debug builds with `-fixture`); never press Sign in against the default production server.
- Never print or log secrets, tokens, passwords, recovery words, or decrypted account data. Saved passwords fill only on user tap after Face ID on exact origin match.
- Drive simulators only via T3 Code device tools (`device_open` + returned `agent-device`), never Simulator.app or Xcode UI. Never claim "smooth" from a simulator ("looks right in frames" only).
- Stop and ask before Apple Developer Portal / App Store Connect / entitlement / export actions (`DEFAULT_BROWSER_ENTITLEMENT=NO` for third-party teams).

## Design & UI traps

- All tappable controls sit at the foot within thumb reach; design for phone, not a shrunk desktop sidebar; mock at scale first.
- All sizes, colours, and motion live in `App/Look/Look.swift` (mirroring `app/design/tokens.toml`).
- Glass that changes shape uses `Morphed` (`App/Look/Morphed.swift`), which is a separate SwiftUI environment: forward any new app environment values there and pass dynamic updates through `Held`.
- Compare bottom-bar page foot rendering against Safari on the same iOS simulator before filing a layout bug (WebKit's band behavior differs between iOS 26 and 27).

## Verify & release

```sh
cd mobile/ios && Blocking/build.sh && xcodegen generate
xcodebuild -project ilo.xcodeproj -scheme ilo -configuration Debug -destination 'platform=iOS Simulator,name=<iPhone iOS 26+>' test
(cd Sync && swift test)
xcodebuild -project ilo.xcodeproj -scheme ilo -configuration Release -destination 'generic/platform=iOS' build CODE_SIGNING_ALLOWED=NO
```
- Done = both suites green, Release build green, light + dark check via device tools. Report skipped `IloSync` tests if local `ilo-server` is absent.
- Test on iOS 26 locally (CI runs iOS 27 only); keep `Sync` compatible with Swift 6.0. Add new build prerequisites to `ci_scripts/ci_post_clone.sh`.
- Releases: bump `MARKETING_VERSION` and `CURRENT_PROJECT_VERSION` in `project.yml`, tag `ios-v<version>` (no GitHub Release, so desktop Latest stays untouched); upload manually.
