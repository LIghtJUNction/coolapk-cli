#!/usr/bin/env python3
"""Collect the logged-in account's history into a private, non-Git directory."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

FIELDS = (
    "id", "uid", "dateline", "title", "message", "message_length", "issummary",
    "feedType", "entityType", "original_type", "is_html_article", "pic", "picArr",
)


def private_json(path, value):
    temporary = path.with_suffix(path.suffix + ".tmp")
    with temporary.open("w", encoding="utf-8") as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
    temporary.chmod(0o600)
    temporary.replace(path)


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default=shutil.which("coolapk"))
    parser.add_argument("--config-dir", type=Path)
    args = parser.parse_args()
    if not args.cli:
        parser.error("install coolapk-cli or supply --cli /path/to/coolapk")
    binary = shutil.which(args.cli) or str(Path(args.cli).expanduser().resolve())
    config = args.config_dir
    if config is None:
        configured = os.environ.get("COOLAPK_CONFIG_DIR")
        config = Path(configured) if configured else Path(
            os.environ.get("XDG_CONFIG_HOME", str(Path.home() / ".config"))
        ) / "coolapk-cli"
    config = config.expanduser().resolve()
    command = [binary, "--config-dir", str(config)]

    def call(*arguments):
        result = subprocess.run(
            [*command, *arguments], capture_output=True, text=True, timeout=45,
        )
        if result.returncode:
            # Do not echo arbitrary API responses that might contain credentials.
            raise RuntimeError(f"coolapk {arguments[0]} failed (exit {result.returncode})")
        return json.loads(result.stdout)

    identity = call("whoami", "--online")
    uid = str(identity.get("uid", ""))
    if not identity.get("logged_in") or not uid.isdecimal():
        parser.error("online identity did not confirm a logged-in numeric UID")
    root = config / "writing-style" / uid
    ancestor = root
    while not ancestor.exists():
        ancestor = ancestor.parent
    git = subprocess.run(
        ["git", "-C", str(ancestor), "rev-parse", "--show-toplevel"],
        capture_output=True, text=True,
    )
    if git.returncode == 0:
        parser.error("private output is inside a Git repository; choose --config-dir outside it")
    root.mkdir(parents=True, exist_ok=True, mode=0o700)
    root.chmod(0o700)
    snapshot = root / "snapshots" / dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
    details = snapshot / "details"
    details.mkdir(parents=True, mode=0o700)
    report = {
        "uid": uid, "collected_at": dt.datetime.now(dt.timezone.utc).isoformat(),
        "pagination_complete": False, "all_details_complete": False,
        "pages": 0, "posts": 0, "detail_success": 0, "errors": [],
    }
    posts = {}
    try:
        page = 1
        while True:
            data = call("user", uid, "--feeds", "--page", str(page))
            if not isinstance(data, list):
                raise RuntimeError("history endpoint returned a non-list")
            report["pages"] = page
            added = 0
            for item in data:
                if not isinstance(item, dict) or str(item.get("uid")) != uid:
                    continue
                identifier = str(item.get("id", ""))
                if identifier.isdecimal() and identifier not in posts:
                    posts[identifier] = {key: item[key] for key in FIELDS if key in item}
                    added += 1
            report["posts"] = len(posts)
            private_json(snapshot / "list.json", list(posts.values()))
            private_json(snapshot / "coverage.json", report)
            if not data:
                report["pagination_complete"] = True
                break
            if not added:
                raise RuntimeError("pagination repeated or returned no new own posts")
            page += 1
            time.sleep(0.5)
        for number, (identifier, item) in enumerate(posts.items(), 1):
            try:
                data = call("feed", identifier, "--no-replies")
                if isinstance(data, list):
                    data = data[0] if data else {}
                if not isinstance(data, dict) or str(data.get("id")) != identifier or str(data.get("uid")) != uid:
                    raise RuntimeError("detail identity does not match the listed post")
                if data.get("issummary") not in (None, False, 0, "0", ""):
                    raise RuntimeError("detail endpoint still returned a summary")
                private_json(details / f"{identifier}.json", {
                    key: data[key] for key in FIELDS if key in data
                })
                report["detail_success"] += 1
            except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
                report["errors"].append({"id": identifier, "reason": type(error).__name__})
            if number % 20 == 0:
                print(f"Read {number}/{len(posts)} details", flush=True)
            private_json(snapshot / "coverage.json", report)
            time.sleep(0.5)
        report["all_details_complete"] = report["detail_success"] == len(posts)
    except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
        report["errors"].append({"stage": "pagination", "reason": str(error)})
    finally:
        private_json(snapshot / "coverage.json", report)
    print(json.dumps({"snapshot": str(snapshot), **report}, ensure_ascii=False))
    return 0 if report["pagination_complete"] and report["all_details_complete"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
