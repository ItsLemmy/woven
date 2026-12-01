# check.sh runs this at 848.

[ "$(uname)" = Darwin ] || {
  echo "skip all: thread-tab-clicks. Only the Mac shows a thread's page in a tile, and its stand-in claude is the Mac's, as thread-media's is."
  exit 0
}
serve
clicks_out="$out/thread-tab-clicks"
rm -rf "$clicks_out"
mkdir -p "$clicks_out"
cat > "$out/site/thread-banner.html" << 'HTML'
<!doctype html><title>banner up</title>
<div style="height:4000px"></div>
<button id=accept style="position:fixed;inset:0;width:100%;height:100%;font:24px system-ui">Accept cookies</button>
<script>
let n = 0;
accept.addEventListener("click", () => document.title = "accepted " + ++n);
</script>
HTML

home="$PWD/$clicks_out/home"
mkdir -p "$home/bin"
printf '%s' "$site/thread-banner.html" > "$home/page"
python=$(python3 -I -c 'import sys; print(sys.executable)')
cat > "$home/login-shell" << EOF
#!/bin/sh
printf '%s' '$home/bin:/usr/bin:/bin:/usr/sbin:/sbin'
EOF
cat > "$home/claude.py" << 'PY'
import json, os, subprocess, sys, time
args = sys.argv[1:]
home = os.path.dirname(os.path.abspath(__file__))
def say(message):
    print(json.dumps(message), flush=True)
def until(name):
    while not os.path.exists(os.path.join(home, name)):
        time.sleep(0.05)
if args[:2] == ["auth", "status"]:
    say({"loggedIn": True, "authMethod": "check"})
elif "-p" in args and "--mcp-config" in args:
    with open(args[args.index("--mcp-config") + 1], encoding="utf-8") as file:
        name, server = next(iter(json.load(file)["mcpServers"].items()))
    sys.stdin.readline()
    bridge = subprocess.Popen([server["command"], *server.get("args", [])],
                              env={**os.environ, **server.get("env", {})},
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    calls = iter(range(1, 1000))
    def call(method, params=None):
        number = next(calls)
        message = {"jsonrpc": "2.0", "id": number, "method": method, "params": params or {}}
        bridge.stdin.write((json.dumps(message) + "\n").encode())
        bridge.stdin.flush()
        for line in bridge.stdout:
            answer = json.loads(line)
            if answer.get("id") == number:
                return answer
    def tool(tool, arguments):
        say({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": tool,
             "name": "mcp__" + name + "__" + tool, "input": arguments}]}})
        return call("tools/call", {"name": tool, "arguments": arguments})
    call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "check", "version": "1"}})
    bridge.stdin.write(b'{"jsonrpc": "2.0", "method": "notifications/initialized"}\n')
    bridge.stdin.flush()
    with open(os.path.join(home, "page"), encoding="utf-8") as file:
        page = file.read()
    tool("open_tab", {"url": page})
    until("go-finish")
    tool("finish", {"result": "The banner is up."})
    say({"type": "result", "subtype": "success", "result": "The banner is up."})
    bridge.terminate()
PY
printf '#!/bin/sh\nexec "%s" -I "%s" "$@"\n' "$python" "$home/claude.py" > "$home/bin/claude"
chmod +x "$home/login-shell" "$home/bin/claude"
printf '{"threads":true,"other_apps":false,"agents":[],"tasks":{"default":"claude"}}' \
  > "$profile_dir/Agents"

log="$clicks_out/app.log"
step=0
env HOME="$home" ZDOTDIR="$home" SHELL="$home/login-shell" \
  PATH="$home/bin:/usr/bin:/bin:/usr/sbin:/sbin" BROWSER_PROFILE_DIR="$profile_dir" \
  BROWSER_DRIVE=1 BROWSER_URL="$site/" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await '^browser: title [0-9]* ' || fail "the first page didn't load"

send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type "Accept the cookies"
send key tab
expect '^browser: command bar asks an agent$' "⇥ didn't make what was typed a thread"
await "^browser: task agent claude is SignedIn at $home/bin/claude\$" ||
  fail "the ask didn't find the stand-in signed in: $(grep '^browser: task agent claude ' "$log")"
expect '^browser: command bar agents: Claude$' "the bar didn't list the stand-in it found"
send key return
expect '^browser: command bar runs a task on claude$' "↩ didn't run the thread on the stand-in"
expect_late '^browser: task task-[0-9]* on claude asked from space ' "the thread didn't start"
thread=$(sed -n 's/^browser: task \(task-[0-9]*\) on claude asked from space .*/\1/p' "$log" |
  tail -1)
expect_late '^browser: title [0-9]* banner up$' "the thread's page didn't load"
tab=$(sed -n 's/^browser: title \([0-9]*\) banner up$/\1/p' "$log" | tail -1)

open_and_click() {
  await "^browser: task picture $tab at " || fail "$1: the conversation didn't picture the thread's page"
  send layout
  at=$(grep "^browser: task picture $tab at " "$log" | tail -1 | cut -d' ' -f6-)
  read -r px py pw ph << PICTURE
$at
PICTURE
  send click $((px + pw / 2)) $((py + ph / 2))
  expect "^browser: task $thread page $tab\$" "$1: a click on the thread's picture didn't open its page"
  expect "^browser: task page $tab out of its tile\$" "$1: the page opened stayed in its tile, which takes no click"
  expect "^browser: task page $tab in place\$" "$1: the page opened didn't come to rest"
  at=$(grep "^browser: task page $tab at " "$log" | tail -1 | cut -d' ' -f6-)
  read -r gx gy gw gh << PLACE
$at
PLACE
  send click $((gx + gw / 2)) $((gy + gh / 2))
  if [ "$active" != 1 ]; then
    exec 3>&-
    quit
    echo "skip: thread-tab-clicks. Browser wasn't the active app, so the page ignored the click."
    exit 0
  fi
  expect "^browser: title $tab accepted $2\$" "$1: the first click on the thread's page didn't reach its cookie banner"
}

open_and_click "running" 1

touch "$home/go-finish"
expect_late "^browser: task card $thread Done" \
  "the thread didn't finish: $(grep "^browser: task card $thread " "$log" | tail -1)"
send key w cmd
expect "^browser: task page $tab back\$" "⌘W didn't take the page back to the conversation"
expect_late '^browser: task page in its thumbnail$' "the page didn't go back into its picture"
open_and_click "finished" 2

quit
rm -rf "$profile_dir/Kept tasks" "$profile_dir/Kept threads" "$profile_dir/Agents"
