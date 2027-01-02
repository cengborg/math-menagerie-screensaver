#!/usr/bin/env python3
"""Safe, marker-guarded Omarchy integration helper for math-menagerie-screensaver.

Replaces the stock screensaver cleanly without hijacking Omarchy's
`screensaver-off` toggle:
- Migrates away from legacy `math-menagerie-owned-screensaver-off`.
- Saves `idle.screensaver` from shell.json and sets it to 0 (restored on
  disable/removal) so Omarchy's built-in idle service never launches ttfx while
  `omarchy toggle screensaver` continues controlling this plugin natively.
- Optionally inserts `system.screensaver` into omarchy-menu.jsonc (only when
  not already customized) and removes only its own entry on disable/removal.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import stat
import sys
import tempfile

LEGACY_TOGGLE_MARKER = "math-menagerie-owned-screensaver-off"
IDLE_MARKER = "math-menagerie-owned-idle-screensaver"
MENU_MARKER = "math-menagerie-owned-menu-screensaver"
UNSET_SENTINEL = "__unset__"

MENU_ACTION_NEEDLE = "omarchy-shell creatures show"
MENU_LINE = (
    '  "system.screensaver": '
    '{"icon":"\U000f1104","label":"Screensaver",'
    '"action":"omarchy-shell creatures show || omarchy-launch-screensaver force"},'
)
MENU_KEY_RE = re.compile(r'"system\.screensaver"\s*:')


def is_regular_or_missing(path: str) -> bool:
    if os.path.islink(path):
        return False
    if not os.path.exists(path):
        return True
    st = os.lstat(path)
    return stat.S_ISREG(st.st_mode)


def atomic_write(path: str, content: str, default_mode: int = 0o600) -> bool:
    if os.path.islink(path):
        return False
    parent = os.path.dirname(path) or "."
    os.makedirs(parent, exist_ok=True)
    mode = default_mode
    if os.path.exists(path):
        st = os.lstat(path)
        if not stat.S_ISREG(st.st_mode):
            return False
        mode = stat.S_IMODE(st.st_mode)
    fd, tmp = tempfile.mkstemp(prefix=f".{os.path.basename(path)}.tmp.", dir=parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            fh.write(content)
            fh.flush()
        os.chmod(tmp, mode)
        os.replace(tmp, path)
        return True
    except Exception:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise


def read_regular(path: str) -> str | None:
    if os.path.islink(path) or not os.path.exists(path):
        return None
    st = os.lstat(path)
    if not stat.S_ISREG(st.st_mode):
        return None
    with open(path, "r", encoding="utf-8") as fh:
        return fh.read()


def remove_file(path: str) -> None:
    try:
        if os.path.islink(path) or os.path.isfile(path):
            os.unlink(path)
    except OSError:
        pass


def release_legacy_screensaver_off(state_dir: str) -> None:
    marker = os.path.join(state_dir, LEGACY_TOGGLE_MARKER)
    toggle = os.path.join(state_dir, "toggles", "screensaver-off")
    if os.path.isfile(marker) and not os.path.islink(marker):
        remove_file(toggle)
        remove_file(marker)


def claim_idle(config_path: str, state_dir: str) -> int:
    # Always clean up the pre-v1.0.6 toggle ownership so Omarchy's native
    # Screensaver On/Off toggle becomes accurate again.
    release_legacy_screensaver_off(state_dir)

    raw = read_regular(config_path)
    if raw is None:
        return 0
    try:
        cfg = json.loads(raw)
    except (ValueError, TypeError):
        return 0
    if not isinstance(cfg, dict):
        return 0

    idle = cfg.get("idle")
    if idle is not None and not isinstance(idle, dict):
        return 0

    had_key = isinstance(idle, dict) and "screensaver" in idle
    current = idle.get("screensaver") if had_key else None
    if current == 0:
        return 0

    marker = os.path.join(state_dir, IDLE_MARKER)
    if not os.path.exists(marker):
        saved = str(int(current)) if isinstance(current, (int, float)) and not isinstance(current, bool) else UNSET_SENTINEL
        if had_key and saved == UNSET_SENTINEL:
            return 0
        atomic_write(marker, f"{saved}\n", default_mode=0o600)

    if not isinstance(idle, dict):
        idle = {}
        cfg["idle"] = idle
    idle["screensaver"] = 0
    atomic_write(config_path, json.dumps(cfg, indent=2) + "\n", default_mode=0o600)
    return 0


def release_idle(config_path: str, state_dir: str) -> int:
    release_legacy_screensaver_off(state_dir)

    marker = os.path.join(state_dir, IDLE_MARKER)
    saved_raw = read_regular(marker)
    if saved_raw is None:
        return 0
    saved = saved_raw.strip()

    raw = read_regular(config_path)
    if raw is not None:
        try:
            cfg = json.loads(raw)
        except (ValueError, TypeError):
            cfg = None
        if isinstance(cfg, dict):
            idle = cfg.get("idle")
            if isinstance(idle, dict) and idle.get("screensaver") == 0:
                if saved == UNSET_SENTINEL:
                    idle.pop("screensaver", None)
                else:
                    try:
                        idle["screensaver"] = int(saved)
                    except ValueError:
                        return 0
                atomic_write(config_path, json.dumps(cfg, indent=2) + "\n", default_mode=0o600)

    remove_file(marker)
    return 0


def scan_jsonc(text: str) -> tuple[list[tuple[str, int, int]], int | None, int | None]:
    """Return per-line (code_only, code_end_col, line_start) info plus the last closing brace.

    Respects JSON string literals, `//` line comments, and `/* */` block comments.
    """
    lines = text.splitlines(keepends=True)
    result: list[tuple[str, int, int]] = []
    in_block = False
    last_brace_line: int | None = None
    last_brace_col: int | None = None
    offset = 0

    for li, line in enumerate(lines):
        n = len(line)
        i = 0
        in_str = False
        esc = False
        code_chars: list[str] = []
        last_code_end = 0

        while i < n:
            ch = line[i]
            if in_block:
                if ch == "*" and i + 1 < n and line[i + 1] == "/":
                    in_block = False
                    i += 2
                    continue
                i += 1
                continue
            if in_str:
                code_chars.append(ch)
                last_code_end = i + 1
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
                i += 1
                continue
            if ch == "/" and i + 1 < n and line[i + 1] == "/":
                break
            if ch == "/" and i + 1 < n and line[i + 1] == "*":
                in_block = True
                i += 2
                continue
            if ch == '"':
                in_str = True
            if ch == "}":
                last_brace_line = li
                last_brace_col = i
            code_chars.append(ch)
            if not ch.isspace():
                last_code_end = i + 1
            i += 1

        result.append(("".join(code_chars), last_code_end, offset))
        offset += n

    return result, last_brace_line, last_brace_col


def claim_menu(menu_path: str, state_dir: str) -> int:
    if not is_regular_or_missing(menu_path):
        return 0
    marker = os.path.join(state_dir, MENU_MARKER)
    raw = read_regular(menu_path)

    if raw is None:
        content = "{\n" + MENU_LINE + "\n}\n"
        if atomic_write(menu_path, content, default_mode=0o644):
            atomic_write(marker, "created\n", default_mode=0o600)
        return 0

    line_info, last_brace_line, last_brace_col = scan_jsonc(raw)
    for code, _, _ in line_info:
        if MENU_KEY_RE.search(code):
            # Already configured (either by the user or an earlier claim).
            return 0

    if last_brace_line is None or last_brace_col is None:
        return 0

    lines = raw.splitlines(keepends=True)
    # Check if the previous non-empty code before the closing `}` needs a comma.
    brace_prefix_code = line_info[last_brace_line][0][:last_brace_col].rstrip()
    if brace_prefix_code:
        if not brace_prefix_code.endswith((",", "{")):
            return 0
        # Split inline `{ ... }` onto multiple lines cleanly.
        target = lines[last_brace_line]
        before = target[:last_brace_col]
        after = target[last_brace_col:]
        lines[last_brace_line] = before.rstrip(" \t") + "\n" + MENU_LINE + "\n" + after
    else:
        for prev_li in range(last_brace_line - 1, -1, -1):
            code, code_end, _ = line_info[prev_li]
            stripped = code.strip()
            if not stripped:
                continue
            if not stripped.endswith((",", "{")):
                pline = lines[prev_li]
                lines[prev_li] = pline[:code_end] + "," + pline[code_end:]
            break
        lines.insert(last_brace_line, MENU_LINE + "\n")

    new_content = "".join(lines)
    if atomic_write(menu_path, new_content, default_mode=0o644):
        atomic_write(marker, "inserted\n", default_mode=0o600)
    return 0


def release_menu(menu_path: str, state_dir: str) -> int:
    marker = os.path.join(state_dir, MENU_MARKER)
    marker_raw = read_regular(marker)
    if marker_raw is None:
        return 0
    origin = marker_raw.strip()

    raw = read_regular(menu_path)
    if raw is not None:
        line_info, _, _ = scan_jsonc(raw)
        lines = raw.splitlines(keepends=True)
        new_lines: list[str] = []
        changed = False
        for li, line in enumerate(lines):
            code = line_info[li][0]
            if MENU_KEY_RE.search(code) and MENU_ACTION_NEEDLE in code:
                changed = True
                continue
            new_lines.append(line)

        if changed:
            updated = "".join(new_lines)
            rem_info, _, _ = scan_jsonc(updated)
            rem_code = "".join(code for code, _, _ in rem_info).strip()
            if origin == "created" and re.fullmatch(r"\{\s*\}", rem_code):
                remove_file(menu_path)
            else:
                atomic_write(menu_path, updated, default_mode=0o644)

    remove_file(marker)
    return 0


def is_plugin_disabled(config_path: str, plugin_id: str) -> bool:
    raw = read_regular(config_path)
    if raw is None:
        return False
    try:
        cfg = json.loads(raw)
    except (ValueError, TypeError):
        return False
    if not isinstance(cfg, dict):
        return False
    disabled = cfg.get("disabledPlugins")
    if isinstance(disabled, list) and plugin_id in disabled:
        return True
    plugins = cfg.get("plugins")
    if isinstance(plugins, list):
        for entry in plugins:
            if isinstance(entry, dict) and entry.get("id") == plugin_id and entry.get("enabled") is not False:
                return False
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="Omarchy integration helper for math-menagerie-screensaver")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_ci = sub.add_parser("claim-idle")
    p_ci.add_argument("--config", required=True)
    p_ci.add_argument("--state-dir", required=True)

    p_ri = sub.add_parser("release-idle")
    p_ri.add_argument("--config", required=True)
    p_ri.add_argument("--state-dir", required=True)

    p_cm = sub.add_parser("claim-menu")
    p_cm.add_argument("--menu", required=True)
    p_cm.add_argument("--state-dir", required=True)

    p_rm = sub.add_parser("release-menu")
    p_rm.add_argument("--menu", required=True)
    p_rm.add_argument("--state-dir", required=True)

    p_rd = sub.add_parser("release-if-disabled")
    p_rd.add_argument("--plugin-id", required=True)
    p_rd.add_argument("--config", required=True)
    p_rd.add_argument("--menu", required=True)
    p_rd.add_argument("--state-dir", required=True)

    args = parser.parse_args()
    if args.cmd == "claim-idle":
        return claim_idle(args.config, args.state_dir)
    if args.cmd == "release-idle":
        return release_idle(args.config, args.state_dir)
    if args.cmd == "claim-menu":
        return claim_menu(args.menu, args.state_dir)
    if args.cmd == "release-menu":
        return release_menu(args.menu, args.state_dir)
    if args.cmd == "release-if-disabled":
        if is_plugin_disabled(args.config, args.plugin_id):
            release_idle(args.config, args.state_dir)
            release_menu(args.menu, args.state_dir)
        return 0
    return 1


if __name__ == "__main__":
    sys.exit(main())
