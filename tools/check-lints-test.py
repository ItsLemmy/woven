#!/usr/bin/env python3

import datetime
import importlib.util
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("check_lints", HERE / "check-lints.py")
LINTS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(LINTS)


def make_repo(files):
    tmp = tempfile.TemporaryDirectory()
    root = pathlib.Path(tmp.name)
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    subprocess.run(["git", "add", "-A"], cwd=root, check=True)
    return tmp, root


def run_with_root(root, fn):
    old = LINTS.ROOT
    LINTS.ROOT = root
    try:
        return fn()
    finally:
        LINTS.ROOT = old


def assert_catches(name, files, fn, expected_fragment):
    tmp, root = make_repo(files)
    try:
        found = run_with_root(root, fn)
        assert found, f"{name}: expected violation, got none"
        assert any(expected_fragment in msg for _, _, msg in found), (
            f"{name}: expected {expected_fragment!r} in {found!r}"
        )
    finally:
        tmp.cleanup()


def assert_clean(name, files, fn):
    tmp, root = make_repo(files)
    try:
        found = run_with_root(root, fn)
        assert not found, f"{name}: expected clean, got {found!r}"
    finally:
        tmp.cleanup()


def main():
    assert_catches(
        "c_header_syntax catches C++ class",
        {"core/public/browser_core.h": "class Bad {};\n"},
        LINTS.c_header_syntax,
        "C++ syntax",
    )
    assert_clean(
        "c_header_syntax allows plain C with __cplusplus guard",
        {"core/public/browser_core.h": "#ifdef __cplusplus\nextern \"C\" {\n#endif\nint ok(void);\n#ifdef __cplusplus\n}\n#endif\n"},
        LINTS.c_header_syntax,
    )

    assert_catches(
        "spikes_isolation catches code referencing spikes/",
        {"app/src/foo.rs": 'const P: &str = "spikes/adblock-rust/src/main.rs";\n'},
        LINTS.spikes_isolation,
        "spikes/",
    )
    assert_clean(
        "spikes_isolation ignores markdown",
        {"docs/note.md": "See spikes/adblock-rust/README.md\n"},
        LINTS.spikes_isolation,
    )

    assert_catches(
        "mobile_glass_boundaries catches glassEffect outside Glass.swift",
        {"mobile/ios/App/Views/Bar.swift": "struct Bar { var body: some View { Text(\"x\").glassEffect(.regular) } }\n"},
        LINTS.mobile_glass_boundaries,
        "Glass.swift",
    )
    assert_catches(
        "mobile_glass_boundaries catches glassEffectID",
        {"mobile/ios/App/Look/Glass.swift": "Text(\"x\").glassEffectID(\"a\", in: ns)\n"},
        LINTS.mobile_glass_boundaries,
        "Morphed",
    )
    assert_catches(
        "mobile_glass_boundaries catches interactive glass",
        {"mobile/ios/App/Look/Glass.swift": "Glass.regular.interactive()\n"},
        LINTS.mobile_glass_boundaries,
        "interactive",
    )
    assert_clean(
        "mobile_glass_boundaries allows Glass.swift non-interactive glassEffect",
        {"mobile/ios/App/Look/Glass.swift": "content.glassEffect(.regular, in: .capsule)\n"},
        LINTS.mobile_glass_boundaries,
    )

    ci_changes_src = (HERE.parent / ".github/scripts/ci-changes.cjs").read_text()
    assert_catches(
        "mobile_desktop_triggers catches untracked desktop ref",
        {
            ".github/scripts/ci-changes.cjs": ci_changes_src,
            "core/unlisted.cc": "// desktop\n",
            "mobile/ios/Tests/T.swift": 'let f = root.appending(path: "core/unlisted.cc")\n',
        },
        LINTS.mobile_desktop_triggers,
        "JOBS.mobile_ios",
    )
    assert_clean(
        "mobile_desktop_triggers passes listed desktop ref",
        {
            ".github/scripts/ci-changes.cjs": ci_changes_src,
            "core/site_searches.cc": "// desktop\n",
            "mobile/ios/Tests/T.swift": 'let f = root.appending(path: "core/site_searches.cc")\n',
        },
        LINTS.mobile_desktop_triggers,
    )

    assert_catches(
        "site_static_rules catches React useState",
        {"site/src/components/x.tsx": "export function X() { const [a] = useState(0); return a; }\n"},
        LINTS.site_static_rules,
        "useState",
    )
    assert_catches(
        "site_static_rules catches JSX onClick",
        {"site/src/components/x.tsx": "export const X = () => <button onClick={() => {}} />;\n"},
        LINTS.site_static_rules,
        "onClick=",
    )
    assert_catches(
        "site_static_rules catches internal hash link",
        {"site/src/routes/help.tsx": 'import { pageHead } from "../seo"; pageHead({}); const a = <a href="/help#part" />;\n'},
        LINTS.site_static_rules,
        "/help#part",
    )
    assert_catches(
        "site_static_rules catches unmuted video",
        {"site/src/components/x.tsx": '<video src="/a.mp4" playsInline />\n'},
        LINTS.site_static_rules,
        "muted",
    )
    assert_catches(
        "site_static_rules catches external script",
        {"site/src/components/x.tsx": '<script src="https://analytics.example/a.js" />\n'},
        LINTS.site_static_rules,
        "external <script>",
    )
    assert_catches(
        "site_static_rules catches route missing pageHead",
        {"site/src/routes/new.tsx": 'export const Route = createFileRoute("/new")({ component: () => <div /> });\n'},
        LINTS.site_static_rules,
        "pageHead",
    )
    assert_clean(
        "site_static_rules passes valid static route",
        {"site/src/routes/new.tsx": 'export const Route = createFileRoute("/new")({ head: () => pageHead({}), component: () => <video muted /> });\n'},
        LINTS.site_static_rules,
    )

    assert_catches(
        "engine_patch_rules catches missing series entry",
        {"engine/series": "ours/chromium-foo-bar.patch\n"},
        LINTS.engine_patch_rules,
        "missing patch",
    )
    assert_catches(
        "engine_patch_rules catches bad patch name",
        {
            "engine/series": "ours/bad-name.patch\n",
            "engine/patches/ours/bad-name.patch": "--- a/x\n+++ b/x\n",
        },
        LINTS.engine_patch_rules,
        "chromium-<area>-<what>.patch",
    )
    assert_catches(
        "engine_patch_rules catches upstream patch without attribution",
        {
            "engine/series": "upstream/fix.patch\n",
            "engine/patches/upstream/fix.patch": "fix thing\n--- a/x\n+++ b/x\n",
        },
        LINTS.engine_patch_rules,
        "source and commit",
    )

    assert_catches(
        "non_release_latest_false catches missing --latest=false",
        {"tools/pub.sh": '#!/bin/sh\ngh release create engine-mac-abc --title "x"\n'},
        LINTS.non_release_latest_false,
        "--latest=false",
    )
    assert_clean(
        "non_release_latest_false allows stable v$version release",
        {"tools/pub.sh": '#!/bin/sh\ngh release create "v$version" file.dmg\n'},
        LINTS.non_release_latest_false,
    )

    assert_catches(
        "workflow_security_rules catches self-hosted on pull_request",
        {".github/workflows/bad.yml": "on:\n  pull_request:\njobs:\n  j:\n    runs-on: [self-hosted, linux]\n"},
        LINTS.workflow_security_rules,
        "self-hosted",
    )
    assert_catches(
        "workflow_security_rules catches inline secret in run block",
        {".github/workflows/bad.yml": "jobs:\n  j:\n    steps:\n      - run: |\n          curl -H \"Auth: ${{ secrets.TOK }}\"\n"},
        LINTS.workflow_security_rules,
        "env:",
    )
    assert_clean(
        "workflow_security_rules allows env-passed secrets",
        {".github/workflows/ok.yml": "jobs:\n  j:\n    steps:\n      - env:\n          TOK: ${{ secrets.TOK }}\n        run: echo ok\n"},
        LINTS.workflow_security_rules,
    )

    assert_catches(
        "no_prose_comments catches // prose comment in app/src",
        {"app/src/example.rs": "fn f() {\n    // explain obvious code\n}\n"},
        LINTS.no_prose_comments,
        "prose comment",
    )
    assert_catches(
        "no_prose_comments catches /// doc comment in app/src",
        {"app/src/example.rs": "/// helper doc\nfn f() {}\n"},
        LINTS.no_prose_comments,
        "prose comment",
    )
    assert_clean(
        "no_prose_comments allows top license header and SAFETY blocks",
        {
            "app/src/example.rs": (
                "// Adapted from Upstream.\n"
                "// Copyright 2026 Author. Licensed under Apache-2.0.\n"
                "fn f() {\n"
                "    // SAFETY: pointer is valid for this call,\n"
                "    // and never outlives the stack frame.\n"
                "    unsafe {}\n"
                "}\n"
            )
        },
        LINTS.no_prose_comments,
    )

    tmp, root = make_repo({})
    try:
        untracked = root / "site/src/routes/new.tsx"
        untracked.parent.mkdir(parents=True, exist_ok=True)
        untracked.write_text('export const Route = createFileRoute("/new")({ head: () => pageHead({}), component: () => <a href="/privacy#x" /> });\n')
        found = run_with_root(root, LINTS.site_static_rules)
        assert any("/privacy#x" in msg for _, _, msg in found), f"untracked file not linted: {found!r}"
    finally:
        tmp.cleanup()

    assert_catches(
        "primitives_boundaries catches forbidden browser domain dep",
        {
            "app/crates/woven-primitives/Cargo.toml": (
                "[dependencies]\n"
                'gpui = { path = "../../.deps/zed/crates/gpui" }\n'
                'woven-state = { path = "../woven-state" }\n'
            ),
        },
        LINTS.primitives_boundaries,
        "domain-free",
    )
    assert_catches(
        "primitives_boundaries catches primitive missing from CATALOG.md",
        {
            "app/crates/woven-primitives/CATALOG.md": "| `Button` | `controls::button` |\n",
            "app/crates/woven-primitives/src/controls/button.rs": "pub struct Button;\n",
            "app/crates/woven-primitives/src/controls/color_picker.rs": "pub struct ColorPicker;\n",
        },
        LINTS.primitives_boundaries,
        "controls::color_picker",
    )
    assert_clean(
        "primitives_boundaries allows clean manifest and synced catalog",
        {
            "app/crates/woven-primitives/Cargo.toml": (
                "[dependencies]\n"
                'gpui = { path = "../../.deps/zed/crates/gpui" }\n'
                'unicode-segmentation = "1.10"\n'
            ),
            "app/crates/woven-primitives/CATALOG.md": "| `Button` | `controls::button` |\n",
            "app/crates/woven-primitives/src/controls/mod.rs": "pub mod button;\n",
            "app/crates/woven-primitives/src/controls/support.rs": "pub fn h() {}\n",
            "app/crates/woven-primitives/src/controls/button.rs": "pub struct Button;\n",
        },
        LINTS.primitives_boundaries,
    )

    today = datetime.date(2026, 12, 9)
    expired = lambda: LINTS.expired_quarantine(today)
    assert_catches(
        "expired_quarantine catches a past until=",
        {"app/check/quarantine.linux": "perf #1 2026-11-25 until=2026-12-08 slow\n"},
        expired,
        "quarantined until 2026-12-08",
    )
    assert_catches(
        "expired_quarantine catches an unreadable until=",
        {"app/check/quarantine.mac": "perf #1 2026-11-25 until=2026-13-45 slow\n"},
        expired,
        "until= takes a day",
    )
    assert_clean(
        "expired_quarantine allows today, future, absent, comments and no step",
        {
            "app/check/quarantine.linux": (
                "# perf #1 2026-11-25 until=2020-01-01 slow\n"
                "perf #1 2026-11-25 until=2026-12-09 slow\n"
                "perf #1 2026-11-25 until=2027-01-01\n"
                "perf #1 2026-11-25 slow until=2020-01-01\n"
                "perf #1 2026-11-25\n"
            )
        },
        expired,
    )

    print("check-lints-test: all 33 cases passed.")


if __name__ == "__main__":
    sys.exit(main())
