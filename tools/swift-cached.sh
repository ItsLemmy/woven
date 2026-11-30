swift_tool() {
  swift_tool_name=$(basename "$1" .swift)
  swift_tool_dir=${XDG_CACHE_HOME:-$HOME/.cache}/ilo-tools
  swiftc_path=$(xcrun --find swiftc)
  swift_tool_sdk=$(xcrun --sdk macosx --show-sdk-path)
  swift_tool_key=$({
    cat "$1"
    sw_vers -productVersion -buildVersion
    echo "$swiftc_path"
    echo "$swift_tool_sdk"
    stat -f '%m %z' "$swiftc_path"
  } | shasum -a 256)
  swift_tool_path=$swift_tool_dir/$swift_tool_name-${swift_tool_key%% *}
  [ -x "$swift_tool_path" ] && return 0
  mkdir -p "$swift_tool_dir"
  swift_tool_work=$(mktemp -d "$swift_tool_dir/build.XXXXXX")
  if ! "$swiftc_path" -O -sdk "$swift_tool_sdk" -o "$swift_tool_work/tool" "$1"; then
    rm -rf "$swift_tool_work"
    return 1
  fi
  mv -f "$swift_tool_work/tool" "$swift_tool_path"
  rm -rf "$swift_tool_work"
  find "$swift_tool_dir" -maxdepth 1 -name "$swift_tool_name-*" -mtime +7 -exec rm -f {} +
}
