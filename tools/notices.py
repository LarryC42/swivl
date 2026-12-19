"""Regenerate embedded notices after Cargo.lock changes."""
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
metadata = subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "x86_64-pc-windows-msvc"
], cwd=root)
entries = []
texts = {}
fallback = {}
for pkg in json.loads(metadata)["packages"]:
    if not pkg["source"]:
        continue
    folder = Path(pkg["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and
                   f.name.lower().startswith(("license", "licence", "notice", "copying", "copyright")))
    if pkg["name"] == "epaint_default_fonts":
        files.extend(sorted((folder / "fonts").glob("*.txt")))
    ids = []
    for f in files:
        body = f.read_text(encoding="utf-8-sig").strip()
        if body:
            ids.append(texts.setdefault(body, len(texts)))
    if not ids or pkg["name"] == "epaint_default_fonts":
        # Packages without bundled notices get the standard license terms.
        from urllib.request import urlopen
        code = "Apache-2.0" if "Apache-2.0" in pkg["license"] else pkg["license"]
        url = f"https://raw.githubusercontent.com/spdx/license-list-data/v3.26.0/text/{code}.txt"
        if code not in fallback:
            with urlopen(url, timeout=15) as response:
                fallback[code] = response.read().decode().strip()
        ids.append(texts.setdefault(fallback[code], len(texts)))
    entries.append([pkg["name"], pkg["version"], pkg["license"] or "See notice", ids])
(root / "src/ui/notices.json").write_text(
    json.dumps([entries, list(texts)], ensure_ascii=False, indent=1), encoding="utf8")
