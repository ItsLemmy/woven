const assert = require("node:assert/strict");
const test = require("node:test");
const { decide } = require("./ci-changes.cjs");

function started(...paths) {
  return Object.entries(decide(paths))
    .filter(([, needed]) => needed)
    .map(([job]) => job)
    .sort();
}

test("the split keys' table runs the core's jobs, the UI's tests on each OS and the browser checks", () => {
  assert.deepEqual(started("core/split_keys_layouts.txt"), [
    "app_linux",
    "app_mac",
    "app_windows",
    "browser",
    "check_scripts",
    "core_linux",
    "engine_windows",
  ]);
});

test("another core file runs the core's jobs and the browser checks", () => {
  assert.deepEqual(started("core/tab.cc"), ["browser", "check_scripts", "core_linux", "engine_windows"]);
});

test("a check script runs the check scripts' lints, the Linux UI and the browser checks, not the Mac's UI tests", () => {
  assert.deepEqual(started("app/check/tabs.sh"), ["app_linux", "browser", "check_scripts"]);
});

test("the engine's series runs the browser checks", () => {
  assert.ok(started("engine/series").includes("browser"));
});

test("a workflow runs the check scripts alone, but ci.yml still runs everything", () => {
  assert.deepEqual(started(".github/workflows/labels.yml"), ["check_scripts"]);
  assert.equal(started(".github/workflows/ci.yml").length, Object.keys(decide([])).length);
});

test("docs run nothing", () => {
  assert.deepEqual(started("docs/roadmap.md", "docs/x.txt"), []);
});
