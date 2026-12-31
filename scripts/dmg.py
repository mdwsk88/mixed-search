"""python3 -I scripts/dmg.py <app> <out.dmg>: puts the app into the disk image people download,
a window in which it is dragged into Applications. Needs macOS.

Finder takes the look of that window from a .DS_Store. It is written here and not by Finder,
which would need a desktop and would leave the names and paths of this computer in it."""
import os, pathlib, plistlib, struct, subprocess, sys, tempfile

NAME, LINK, PICTURE = "混合搜索", "应用程序", ".background/window.tiff"
SIZE = (640, 484)  # of the whole window: 32 of it are the title bar, the rest shows app/dmg/window.svg
AT = {f"{NAME}.app": (170, 168), LINK: (470, 168)}  # the middle of each icon, on that picture
HIDDEN = [".background", ".fseventsd", ".Trashes"]  # some people have Finder show these too: far below the rest


def run(*args):
    return subprocess.run(args, check=True, capture_output=True).stdout


def alias(root, file):
    """Where the picture is, as an old alias record. macOS 26 shows no picture when a newer bookmark is there as well."""
    since = lambda path: int(os.stat(path).st_birthtime) + 2082844800  # Finder counts from 1904
    name, where = file.name.encode(), "/" + str(file.relative_to(root))
    wide = lambda text: struct.pack(">H", len(text)) + text.encode("utf-16-be")
    out = struct.pack(
        ">h28pI2sh I64pI I4s4shh I2s10x",
        0, NAME.encode(), since(root), b"H+", 5,
        os.stat(file.parent).st_ino, name, os.stat(file).st_ino,
        since(file), b"\0" * 4, b"\0" * 4, -1, -1, 0, b"\0\0",
    )
    parts = {
        0: file.parent.name.encode(),
        1: struct.pack(">I", os.stat(file.parent).st_ino),
        2: f"{NAME}{where}".replace("/", ":").encode(),
        14: wide(file.name),
        15: wide(NAME),
        18: where.encode(),
        19: f"/Volumes/{NAME}".encode(),
    }
    for tag, data in parts.items():
        out += struct.pack(">hH", tag, len(data)) + data + b"\0" * (len(data) % 2)
    out += struct.pack(">hH", -1, 0)
    return struct.pack(">4xHH", len(out) + 8, 2) + out


def store(records):
    """Records of (file, field, type, value) as a .DS_Store: one page of a tree, in a file of blocks."""
    page = struct.pack(">II", 0, len(records))
    for file, field, kind, value in sorted(records, key=lambda r: (r[0].encode("utf-16-be"), r[1])):
        page += struct.pack(">I", len(file)) + file.encode("utf-16-be") + field + kind
        page += struct.pack(">I", len(value)) + value if kind == b"blob" else value
    assert len(page) <= 4096
    tree = struct.pack(">5I", 2, 0, len(records), 1, 4096)
    # blocks are named by where they start and how long they are, as a power of two: the list, the tree, the page
    blocks = [2048 | 11, 32 | 5, 4096 | 12]
    used = {32, 2048, 4096}
    table = struct.pack(">II", len(blocks), 0) + struct.pack(">256I", *blocks, *[0] * (256 - len(blocks)))
    table += struct.pack(">I", 1) + b"\x04DSDB" + struct.pack(">I", 1)
    for power in range(32):
        free = [1 << power] if 5 <= power < 31 and 1 << power not in used else []
        table += struct.pack(f">I{len(free)}I", len(free), *free)
    file = bytearray(4 + 8192)
    head = b"\0\0\0\1Bud1" + struct.pack(">7I", 2048, 2048, 2048, 0x100C, 0x87, 0x200B, 0)
    for at, data in ((-4, head), (32, tree), (2048, table), (4096, page)):
        file[4 + at : 4 + at + len(data)] = data
    return bytes(file)


def window(root):
    blob = lambda values: plistlib.dumps(values, fmt=plistlib.FMT_BINARY)
    place = lambda x, y: struct.pack(">4I", x, y, 0xFFFFFFFF, 0xFFFF0000)
    frame = {
        "WindowBounds": "{{%d, %d}, {%d, %d}}" % (400, 200, *SIZE),
        **dict.fromkeys(("ContainerShowSidebar", "ShowSidebar", "ShowToolbar", "ShowTabView", "ShowPathbar", "ShowStatusBar", "PreviewPaneVisibility"), False),
    }
    icons = {
        "viewOptionsVersion": 1, "arrangeBy": "none", "iconSize": 128.0, "textSize": 13.0, "labelOnBottom": True,
        "showIconPreview": True, "showItemInfo": False, "gridSpacing": 100.0, "gridOffsetX": 0.0, "gridOffsetY": 0.0,
        "scrollPositionX": 0.0, "scrollPositionY": 0.0, "backgroundType": 2, "backgroundImageAlias": alias(root, root / PICTURE),
        "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
    }
    return store([
        (".", b"bwsp", b"blob", blob(frame)),
        (".", b"icvp", b"blob", blob(icons)),
        (".", b"vSrn", b"long", struct.pack(">I", 1)),
        (".", b"vstl", b"type", b"icnv"),
        *((file, b"Iloc", b"blob", place(*at)) for file, at in AT.items()),
        *((file, b"Iloc", b"blob", place(120 + 200 * n, 1200)) for n, file in enumerate(HIDDEN)),
    ])


def main(app, out):
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder).resolve()
        files, root, image = folder / "files", folder / "mount", folder / "image.dmg"
        (files / PICTURE).parent.mkdir(parents=True)
        run("ditto", "--norsrc", "--noextattr", app, files / f"{NAME}.app")
        run("ditto", "--norsrc", "--noextattr", pathlib.Path(__file__).parent.parent / "app/dmg/window.tiff", files / PICTURE)
        (files / LINK).symlink_to("/Applications")
        run("hdiutil", "create", "-volname", NAME, "-srcfolder", files, "-fs", "HFS+", "-format", "UDRW", image)
        root.mkdir()
        run("hdiutil", "attach", image, "-nobrowse", "-noautoopen", "-mountpoint", root)
        try:
            (root / ".DS_Store").write_bytes(window(root))
        finally:
            run("hdiutil", "detach", root)
        run("hdiutil", "convert", image, "-format", "ULMO", "-ov", "-o", out)


main(*sys.argv[1:])
