"""Collects the license texts of everything inside the APK: python3 scripts/notices.py

Run it after a change of dependencies. Writes app/src/main/assets/licenses.txt, which is part of the APK.
"""

import collections
import json
import pathlib
import re
import subprocess
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "aarch64-linux-android"


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT / "rust", check=True, capture_output=True, text=True).stdout


def texts(folder, license):
    """The license files of a crate. Where MIT is one of the choices, its text is enough."""
    files = sorted(
        f
        for f in folder.rglob("*")
        if f.is_file()
        and len(f.relative_to(folder).parts) <= 2
        and re.match(r"(licen[sc]e|copying|copyright|notice|unlicense|ofl|ufl)", f.name, re.I)
        and f.suffix.lower() not in {".rs", ".json", ".toml", ".html"}
    )
    mit = [f for f in files if "mit" in f.name.lower()]
    # "A AND B" needs both, so then every file stays.
    return mit if mit and " AND " not in license else files


used = set()
for line in cargo("tree", "-e", "normal", "--target", TARGET, "-p", "tht-jni", "-p", "tht-ui", "--prefix", "none",
                  "-f", "{p}", "--locked").splitlines():
    if not line:
        continue
    name, version = line.split()[:2]
    if not name.startswith("tht-"):
        used.add((name, version.removeprefix("v")))

metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET, "--locked"))
by_text = collections.OrderedDict()
missing = []
apache = None
for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    if (package["name"], package["version"]) not in used:
        continue
    label = f'{package["name"]} {package["version"]} ({package["license"]})'
    found = texts(pathlib.Path(package["manifest_path"]).parent, package["license"] or "")
    if not found:
        missing.append(f'{label}, {package["repository"]}')
    for file in found:
        text = file.read_text(errors="replace").strip()
        key = re.sub(r"\s+", " ", text)
        by_text.setdefault(key, (text, []))[1].append(label)
        if "END OF TERMS AND CONDITIONS" in text and "Apache License" in text:
            apache = apache or text

line = "\n\n" + "=" * 100 + "\n"
out = [(ROOT / "THIRD_PARTY_NOTICES.md").read_text().strip(), f"{line}Apache License 2.0\n\n{apache}"]
out += [f"{line}{chr(10).join(names)}\n\n{text}" for text, names in by_text.values()]
# LiteRT brings the list of everything inside its own library.
litert = next(pathlib.Path.home().glob(".gradle/caches/modules-2/files-2.1/com.google.ai.edge.litert/litert/*/*/*.aar"))
with zipfile.ZipFile(litert) as aar:
    out.append(f"{line}Inside LiteRT\n\n{aar.read('THIRD_PARTY_NOTICE.txt').decode(errors='replace').strip()}")
if missing:
    out.append(f"{line}Without a license text of their own, used under the license named here\n\n" + "\n".join(missing))
(ROOT / "app/src/main/assets/licenses.txt").write_text("".join(out) + "\n")
print(len(used), "crates,", len(by_text), "texts,", len(missing), "without a text")
for m in missing:
    print("  ", m)
