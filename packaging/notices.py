"""Collect license text for the Windows runtime dependencies and generate the MSI license."""
import os
import re
import sys
import subprocess
from pathlib import Path

payload, go_root = map(Path, sys.argv[1:])
root = Path(__file__).resolve().parents[1]
licenses = {}


def output(args, cwd=root):
    return subprocess.check_output(args, cwd=cwd, encoding="utf-8").splitlines()


def collect(label, directory):
    files = sorted(p for p in directory.iterdir() if p.is_file() and
                   re.match("LICENSE|LICENCE|COPYING|NOTICE", p.name, re.I))
    if not files:
        raise ValueError("Missing license for " + label)
    for path in files:
        text = path.read_text(encoding="utf-8-sig").strip()
        licenses.setdefault(text, []).append(label)


registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
tree = output(["cargo", "tree", "--workspace", "--locked", "--prefix", "none", "-e", "normal"])
for name, version in sorted(set(re.findall(r"^([\w-]+) v([\w.+-]+)", "\n".join(tree), re.M))):
    if name not in ("ferry-native","ferry-explorer"):
        candidates = list(registry.glob(f"*/{name}-{version}"))
        if not candidates:
            raise ValueError("Missing crate source " + name)
        collect(f"{name} {version}", candidates[0])

modules = output(["go", "list", "-mod=readonly", "-deps", "-f",
                  "{{with .Module}}{{.Path}}|{{.Version}}|{{.Dir}}{{end}}", "./cmd/pasteferryd"],
                 go_root / "client-core")
for entry in sorted(set(modules)):
    if entry and not entry.startswith("github.com/baiyuze/pasteferry/"):
        name, version, directory = entry.split("|")
        collect(f"{name} {version}", Path(directory))

source = "FerryNative 0.2.3 source archive accompanying the installer (https://github.com/llleixx/FerryNative)"
notice = ("FerryNative | AGPL-3.0-only\nSource: " + source +
          "\nModified PasteFerry v2.17.0, copyright 2026 baiyuze. AGPL-3.0.\n"
          "https://github.com/baiyuze/pasteferry/tree/v2.17.0\n"
          "Windows integration, startup, update handling and first-run defaults modified by FerryNative.\n")
for text, names in licenses.items():
    notice += "\n" + "-" * 60 + "\n" + ", ".join(names) + "\n\n" + text + "\n"
(payload / "THIRD-PARTY.txt").write_text(notice, encoding="utf-8-sig")
license_text = (root / "LICENSE").read_text(encoding="utf-8")
(payload / "LICENSE.txt").write_text(license_text, encoding="utf-8")
escaped = license_text.replace("\\", "\\\\").replace("{", "\\{").replace("}", "\\}")
rtf = r"{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\f0\fs19 " + escaped.replace("\n", "\\par\n") + "}"
(payload / "License.rtf").write_text(rtf, encoding="ascii", errors="replace")
