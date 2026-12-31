"""The licences of everything that is in the app, as text: ours, and those of the Rust packages it is built from."""
import collections, json, pathlib, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"], cwd=root, capture_output=True, check=True).stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
todo, used = [i for i in meta["workspace_members"]], set()
while todo:
    i = todo.pop()
    if i not in used:
        used.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

print("Mixed Search\n")
print((root / "LICENSE").read_text(), (root / "NOTICE.md").read_text(), sep="\n")
print("=" * 78, "The Rust packages in it. The source of each is at https://crates.io/crates/<name>/<version>.", "=" * 78, sep="\n")
texts, bare = collections.defaultdict(list), []
for p in sorted((packages[i] for i in used - set(meta["workspace_members"])), key=lambda p: (p["name"], p["version"])):
    said = f"{p['name']} {p['version']} ({p['license']})"
    folder = pathlib.Path(p["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"))]
    for f in files:
        texts[f.read_text(errors="replace").strip()].append(said)
    if not files:
        bare.append(f"{said} by {', '.join(p['authors']) or 'its authors'}: {p['repository'] or 'no licence text in the package'}")
print("\nWithout a licence text of their own:\n", *bare, sep="\n")
for text, who in texts.items():
    print("\n" + "-" * 78, *who, "", text, sep="\n")
