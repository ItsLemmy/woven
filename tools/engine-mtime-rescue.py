#!/usr/bin/env python3
"""Manifests, tree diffs and mtime rescue for tools/engine-mac-tree.sh.

A manifest is JSON lines, one per file or symlink:
  {"p": relpath, "t": "f"|"l", "s": size, "m": mtime_ns, "x": mode, "h": sha256}
(for a symlink, "h" is the sha256 of its target text). Paths are relative to the root the
command is given; a manifest of absolute paths is one made with root "/".

  manifest ROOT TOP OUT [--exclude P]... [--list FILE]
      Record every file under ROOT/TOP, skipping the paths under --exclude.
  diff ROOT TOP BASE OUT_MANIFEST OUT_LIST OUT_DELETED [--exclude P]... [--always P]...
      What differs from BASE: files added or changed (by mode, size, or content), and everything
      under --always. OUT_LIST is NUL-separated paths to pack, OUT_MANIFEST describes them, and
      OUT_DELETED lists base files that are gone (not under --always or --exclude).
  merge BASE OVERLAY DELETED OUT
      The state BASE plus OVERLAY less DELETED should leave: the overlay's entry wins.
  rescue MANIFEST --root ROOT
      Files whose content matches the manifest but whose mtime doesn't get the recorded mtime
      back, so ninja doesn't see a change that isn't one. Hashes only files whose mtime differs.
  verify MANIFEST --root ROOT
      Fail if a recorded file is missing or has another size.
  sha256 FILE...
"""

import hashlib
import json
import os
import stat
import sys

CHUNK = 1 << 20


def digest(path, link):
    h = hashlib.sha256()
    if link:
        h.update(os.readlink(path).encode("utf-8", "surrogateescape"))
        return h.hexdigest()
    with open(path, "rb") as f:
        while True:
            block = f.read(CHUNK)
            if not block:
                break
            h.update(block)
    return h.hexdigest()


def entry(path, rel, st, h=None):
    link = stat.S_ISLNK(st.st_mode)
    return {"p": rel, "t": "l" if link else "f", "s": st.st_size, "m": st.st_mtime_ns,
            "x": stat.S_IMODE(st.st_mode), "h": h if h is not None else digest(path, link)}


def under(rel, prefixes):
    return any(rel == p or rel.startswith(p + "/") for p in prefixes)


def walk(root, top, skip):
    """Relative paths of files and symlinks under root/top, in a stable order."""
    base = os.path.join(root, top)
    if not os.path.lexists(base):
        return
    stack = [top]
    while stack:
        rel = stack.pop()
        if under(rel, skip):
            continue
        full = os.path.join(root, rel)
        if os.path.isdir(full) and not os.path.islink(full):
            with os.scandir(full) as it:
                names = sorted(e.name for e in it)
            stack.extend(rel + "/" + n for n in reversed(names))
        else:
            yield rel


def load(path):
    out = {}
    with open(path, encoding="utf-8", errors="surrogateescape") as f:
        for line in f:
            if line.strip():
                e = json.loads(line)
                out[e["p"]] = e
    return out


def dump(path, entries):
    with open(path, "w", encoding="utf-8", errors="surrogateescape") as f:
        for e in entries:
            f.write(json.dumps(e, ensure_ascii=False, separators=(",", ":")) + "\n")


def options(args, names):
    found = {n: [] for n in names}
    rest = []
    i = 0
    while i < len(args):
        a = args[i]
        if a in ("--" + n for n in names):
            found[a[2:]].append(args[i + 1])
            i += 2
        else:
            rest.append(a)
            i += 1
    return found, rest


def cmd_manifest(args):
    opt, (root, top, out) = options(args, ["exclude", "list"])
    entries = []
    for rel in walk(root, top, opt["exclude"]):
        path = os.path.join(root, rel)
        entries.append(entry(path, rel, os.lstat(path)))
    dump(out, entries)
    if opt["list"]:
        with open(opt["list"][0], "wb") as f:
            for e in entries:
                f.write(os.fsencode(e["p"]) + b"\0")
    print(f"{len(entries)} files recorded")


def cmd_diff(args):
    opt, (root, top, base_path, out_manifest, out_list, out_deleted) = options(
        args, ["exclude", "always"])
    base = load(base_path)
    always = opt["always"]
    seen = set()
    changed = []
    for rel in walk(root, top, opt["exclude"]):
        path = os.path.join(root, rel)
        st = os.lstat(path)
        seen.add(rel)
        old = base.get(rel)
        if under(rel, always) or old is None:
            changed.append(entry(path, rel, st))
            continue
        if old["s"] == st.st_size and old["x"] == stat.S_IMODE(st.st_mode) and \
                old["t"] == ("l" if stat.S_ISLNK(st.st_mode) else "f"):
            if old["m"] == st.st_mtime_ns:
                continue
            e = entry(path, rel, st)
            if e["h"] == old["h"]:
                continue  # touched, not changed: restore puts the base's mtime back
            changed.append(e)
        else:
            changed.append(entry(path, rel, st))
    deleted = sorted(r for r in base if r not in seen and not under(r, always)
                     and not under(r, opt["exclude"]))
    dump(out_manifest, changed)
    with open(out_list, "wb") as f:
        for e in changed:
            f.write(os.fsencode(e["p"]) + b"\0")
    with open(out_deleted, "wb") as f:
        for r in deleted:
            f.write(os.fsencode(r) + b"\0")
    print(f"{len(changed)} files to pack, {len(deleted)} deleted, {len(base)} in the base")


def cmd_merge(args):
    base_path, overlay_path, deleted_path, out = args
    state = load(base_path)
    with open(deleted_path, "rb") as f:
        for name in f.read().split(b"\0"):
            if name:
                state.pop(os.fsdecode(name), None)
    state.update(load(overlay_path))
    dump(out, [state[k] for k in sorted(state)])


def parse_target(args):
    opt, rest = options(args, ["root"])
    if not opt["root"]:
        sys.exit("engine-mtime-rescue: --root is needed")
    return opt["root"][0], rest


def cmd_rescue(args):
    root, (manifest,) = parse_target(args)
    fixed = same = missing = denied = 0
    for e in load(manifest).values():
        path = os.path.join(root, e["p"])
        try:
            st = os.lstat(path)
        except OSError:
            missing += 1
            continue
        if st.st_mtime_ns == e["m"]:
            same += 1
            continue
        if st.st_size != e["s"]:
            continue
        if digest(path, stat.S_ISLNK(st.st_mode)) != e["h"]:
            continue
        try:
            os.utime(path, ns=(e["m"], e["m"]), follow_symlinks=False)
            fixed += 1
        except OSError:
            denied += 1
    print(f"mtime rescue: {fixed} restored, {same} already right, {missing} missing, "
          f"{denied} not permitted")
    if denied:
        print("::warning::mtime rescue couldn't touch some files", file=sys.stderr)


def cmd_verify(args):
    root, (manifest,) = parse_target(args)
    bad = []
    entries = load(manifest)
    for e in entries.values():
        path = os.path.join(root, e["p"])
        try:
            st = os.lstat(path)
        except OSError:
            bad.append(f"missing {e['p']}")
            continue
        if st.st_size != e["s"]:
            bad.append(f"size {e['p']}: {st.st_size}, not {e['s']}")
    for line in bad[:20]:
        print("engine-mtime-rescue: " + line, file=sys.stderr)
    if bad:
        print(f"engine-mtime-rescue: {len(bad)} of {len(entries)} files are wrong", file=sys.stderr)
        sys.exit(1)
    print(f"verified {len(entries)} files")


def cmd_sha256(args):
    for path in args:
        print(f"{digest(path, False)}  {os.path.basename(path)}")


COMMANDS = {"manifest": cmd_manifest, "diff": cmd_diff, "merge": cmd_merge, "rescue": cmd_rescue,
            "verify": cmd_verify, "sha256": cmd_sha256}

if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in COMMANDS:
        sys.exit(__doc__)
    COMMANDS[sys.argv[1]](sys.argv[2:])
