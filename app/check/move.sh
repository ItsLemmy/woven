# check.sh runs this at 865, only when named.
# A profile ilo 0.3.0 last opened moves to this build in place (#4510): the released 0.3.0 takes a
# login cookie and leaves its Space, as if it had set up Codex, which this build finds connected
# under ilo's name. This build opens the same profile, brings the Space back and plays the move's
# card instead of the update's notes: the new name (m1), Your assistants where the build has
# threads (2), and Other apps for Codex (m3), whose rows connect nothing by themselves, and its
# Start Browsing leaves the card for the user's own tabs with no command bar. The cookie is still
# sent, so the update signed nobody out. A launch after plays nothing, and 0.3.0 opens the profile
# again with its cookie, as the two run the same Chromium.
#
# The released app uses the real Keychain, which a check never touches, so both are given Chromium's
# mock one: the cookie's key is then the same, as the real one is between the two because each
# names its Keychain item, and its profile's folder, after the app's name, which the update keeps.
# Only in a check VM, with a profile of the run's own, never the owner's.

if [ "$(uname)" != Darwin ] || [ "$(sysctl -n kern.hv_vmm_present)" != 1 ]; then
  echo "skip: move. It runs the released 0.3.0, so only in a Mac check VM."
else
  serve
  dir="$PWD/$out/move"
  rm -rf "$dir"
  mkdir -p "$dir"
  released=v0.3.0
  curl -fsSL -o "$dir/old.dmg" \
    "https://github.com/MartinPTielemans/ilo/releases/download/$released/ilo-mac-arm64.dmg" ||
    fail "couldn't download $released's DMG"
  hdiutil attach -nobrowse -readonly -mountpoint "$dir/mount" "$dir/old.dmg" > /dev/null ||
    fail "couldn't mount $released's DMG"
  ditto "$dir/mount/ilo.app" "$dir/old.app" || fail "$released's DMG has no ilo.app"
  hdiutil detach "$dir/mount" > /dev/null || fail "couldn't eject $released's DMG"
  old_plist="$dir/old.app/Contents/Info.plist"
  old_id=$(plutil -extract CFBundleIdentifier raw "$old_plist")
  # The cookie key's Keychain item is named by the app's name, and the prod profile's folder by
  # CrProductDirName, which 0.3.0 predates: it named the folder by branding/name, its app's name.
  new_plist="$app/Contents/Info.plist"
  was=$(plutil -extract CFBundleName raw "$old_plist")
  now=$(plutil -extract CFBundleName raw "$new_plist")
  [ "$was" = "$now" ] ||
    fail "CFBundleName is '$now', not $released's '$was', so the update would find no cookie key"
  folder=$(plutil -extract CrProductDirName raw "$old_plist" 2> /dev/null) || folder=$was
  now=$(plutil -extract CrProductDirName raw "$new_plist")
  [ "$folder" = "$now" ] ||
    fail "CrProductDirName is '$now', not $released's folder '$folder', so the update would find no profile"
  [ "$(cat branding/id)" = "$old_id" ] ||
    fail "branding/id is '$(cat branding/id)', not $released's '$old_id', so the update wouldn't replace it"
  profile="$dir/profile"
  # The server's lines from now on: since sets where they begin, sent waits for the request $1
  # with the cookies $2.
  since() { since=$(($(wc -l < "$out/site.log") + 1)); }
  sent() {
    local request="^GET chromium 127.0.0.1:$port/$1 cookie $2\$"
    for _ in $(seq 300); do
      tail -n "+$since" "$out/site.log" | grep -q "$request" && return 0
      kill -0 "$pid" 2> /dev/null || return 1
      sleep 0.1
    done
    return 1
  }
  # The released copy on page $2 with the log $1.
  old() {
    log="$out/move-$1.log"
    step=0
    since
    BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_URL="$site$2" \
      "$dir/old.app/Contents/MacOS/Browser" --use-mock-keychain < "$out/drive" > "$log" 2>&1 &
    pid=$!
    exec 3> "$out/drive"
  }

  # 0.3.0 signs in: the page's server sets h, HttpOnly as a login's is, and the page sets n.
  old old session?set
  sent "session?set" none || fail "$released didn't open the page that signs in"
  await_load
  # Set apart from the call, as /bin/sh keeps an assignment before a function after it.
  app_id=$old_id
  quit 30
  app_id=$checked_app_id
  [ -s "$profile/Spaces.json" ] || fail "$released kept no Spaces"
  # As 0.3.0 kept Codex once Settings › Other apps set it up: its file names no app.
  printf '%s' '{"agents":[{"client":"codex","token":"move-check"}]}' > "$profile/Agents"
  chmod 600 "$profile/Agents"

  # This build: the Space back, and the move's card on it.
  log="$out/move-new.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_ONBOARDING=light "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: restored in ' || fail "this build didn't bring back $released's Space"
  await '^browser: onboarding started$' || fail "a profile $released last opened didn't start the move's card"
  steps=$(onboarding_steps)
  echo "$steps" | grep -Eq '^m1 (2 )?m3$' ||
    fail "the move's steps were '$steps', not the new name, Your assistants where it comes, and Other apps for the Codex $released set up"
  for each in $steps; do
    step_settled "$each" "the move's step $each didn't come"
    ../tools/window-screenshot.sh "$pid" "$out/move-$each.png" || fail "no window to capture"
    pass_step "$each" "the move: "
  done
  expect '^browser: onboarding done$' "the move's card didn't end after Other apps"
  expect '^browser: window on screen after first run$' "the browser's window didn't come on screen as the move ended"
  ! grep -q '^browser: command new-tab via onboarding$' "$log" ||
    fail "the move ended with the command bar, over the user's own tabs"
  grep -q '"move-check"' "$profile/Agents" ||
    fail "the move's card connected Codex, which only a press does"
  [ "$(cat "$profile/first-run" 2> /dev/null)" = moved ] ||
    fail "the move's card didn't mark the profile moved, so it would play again"
  ../tools/window-screenshot.sh "$pid" "$out/move-in.png" || fail "no window to capture"
  quit 30

  # Once: a launch after brings the Space back and plays nothing.
  log="$out/move-again.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_ONBOARDING=light "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: restored in ' || fail "the launch after the move didn't bring the Space back"
  await '^browser: UI shown at ' || fail "the launch after the move didn't show its UI"
  ! grep -q '^browser: onboarding' "$log" || fail "the move's card played again"
  quit 30

  # The cookie 0.3.0 took is sent by this build.
  log="$out/move-signed-in.log"
  step=0
  since
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_URL="${site}session" "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  sent session "h=$port; n=$port" ||
    fail "this build didn't send the cookies $released took, so the update signed the user out: $(tail -n "+$since" "$out/site.log" | grep '/session cookie' | tail -1)"
  await_load
  quit 30

  # And back: 0.3.0 opens the moved profile with its Space and its cookie.
  old back session
  await '^browser: restored in ' || fail "$released didn't bring the Space back after the move"
  sent session "h=$port; n=$port" ||
    fail "$released didn't send its cookies after the move: $(tail -n "+$since" "$out/site.log" | grep '/session cookie' | tail -1)"
  await_load
  app_id=$old_id
  quit 30
  app_id=$checked_app_id
  echo "ok: move: a profile $released last opened plays the move's card once, $steps, ends in its own tabs with no command bar, keeps its sign-in, connects nothing by itself, and opens in $released again. Captures: $out/move-*.png"
fi
