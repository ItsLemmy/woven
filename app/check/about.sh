# check.sh runs this at 420.

engine_version= engine_version_said= minimized= app_menu_said= build_said=
[ "$(uname)" != Darwin ] || engine_version=yes
for file in "$app"/VERSION "$app"/[0-9]*.[0-9]*.manifest; do
  [ ! -e "$file" ] || engine_version=yes
done

log="$out/about.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL='data:text/html,<title>about</title>' "$browser" \
  < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
if windows; then
  send click $page_point
  in_browser RenderWidgetHostViewCocoa "a click on the page didn't give it the keyboard"
  send minimize
  send minimize
  send click $page_point
  in_browser RenderWidgetHostViewCocoa \
    "a click on the page once the window was back from minimized didn't give it the keyboard"
  page_shortcut , settings
  settings_on_general "⌘, from the page didn't show Settings"
  settings_drew General
  send key w cmd
  expect '^browser: settings hidden$' "⌘W didn't hide Settings"
  minimized=" A click on the page once its window was back from minimized gave it the keyboard, and ⌘, from it showed Settings."
fi
if [ "$(uname)" != Darwin ]; then
  check_layout
  control="$(($(token shell.library library-back-inset) + $(token shell library-button) + $(token shell nav-size) / 2)) $((${content#*x} - 25))"
  app_menu=$(cased "Settings…, Import from Other Browsers…, Privacy Policy, About $product, Quit $product")
  post click $control
  expect "^browser: menu shown $app_menu\$" "a click on the footer's menu control didn't show ilo's menu: \
$(grep '^browser: menu shown' "$log" | tail -1)"
  expect '^browser: menu drawn ' "the menu control's menu didn't come on screen"
  ../tools/window-screenshot.sh "$pid" "$out/app-menu.png" || fail "no window to capture"
  expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
  send key escape
  expect '^browser: menu closed' "escape didn't close the menu control's menu"
  post click $control
  expect "^browser: menu shown $app_menu\$" "a second click on the menu control didn't show its menu"
  expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
  send key down
  send key return
  expect '^browser: command settings via footer$' "down and return in the menu control's menu didn't run Settings…"
  expect '^browser: settings shown General$' "Settings… from the menu control didn't show Settings on its General tab"
  settings_drew General
  send key w cmd
  expect '^browser: settings hidden$' "⌘W didn't hide Settings shown from the menu control"
  app_menu_said=" The footer's menu control showed ilo's menu, which escape closed, and down and return in it showed Settings: $out/app-menu.png."
fi
if [ "$(uname)" = Darwin ]; then
  await '^browser: reveal window shown$' || fail "the Woven 2.0 shell didn't finish opening"
fi
send menu "About $product"
expect '^browser: ui2 settings opened$' "About $product didn't open Settings' About room"
if [ -n "$engine_version" ]; then
  await '^browser: ui2 settings about Version .* · Chromium [0-9]*\.[0-9.]*$' ||
    fail "About didn't name the engine's Chromium version"
  said=$(sed -n 's/^browser: ui2 settings about .* · Chromium //p' "$log" | tail -1)
  engine_version_said=" on Chromium $said"
fi
if [ "$(uname)" = Darwin ]; then
  shown=$(sed -n 's/^browser: ui2 settings about Version [^ (]* (\([0-9]*\)).*/\1/p' "$log" | tail -1)
  numbered=$(plutil -extract CFBundleVersion raw -o - "$app/Contents/Info.plist")
  if [ "$checked_app_id" = dev.browser.app ]; then
    [ -z "$shown" ] || fail "a dev build's About showed build $shown, which only a prod build has"
    build_said=" A dev build's About showed no build number."
  else
    [ "$shown" = "$numbered" ] ||
      fail "About showed build ${shown:-none}, not the $numbered its CFBundleVersion has"
    build_said=" About showed build $shown, its CFBundleVersion."
  fi
fi
../tools/window-screenshot.sh "$pid" "$out/about.png" all ||
  fail "no window to capture"
send clickid settings-room-syncaccount
send state
expect '"settings_room":"Sync & Account"' "clicking Sync & Account didn't switch Settings' room"
send key w cmd
expect '^browser: ui2 settings closed$' "⌘W didn't close Settings"
exec 3>&-
quit
[ -n "$engine_version" ] || echo "skip: about's engine version. This engine was packaged before" \
  "it carried one (engine/linux/package.sh)."
echo "ok: About $product showed About$engine_version_said and switched to Sync & Account.$build_said$minimized$app_menu_said Windows: $out/about.png"
