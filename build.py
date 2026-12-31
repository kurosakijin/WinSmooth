"""Build the Pages artifact from main's README and screenshots, plus this branch's design."""
import argparse
import hashlib
import html
import json
import re
import shutil
from pathlib import Path

SITE = Path(__file__).resolve().parent
HIGHLIGHTS = ["explorer", "tray-quick", "gaming-performance", "notepad", "gaming", "clean-redesign"]
SECTIONS = {"Desktop and windows": "Desktop", "Files and search": "Files",
            "Capture and performance": "Capture", "Apps and settings": "Apps"}
SYSTEM = {"defaults", "shortcuts", "clean-redesign", "defender", "reg", "devices",
          "device-details", "disk-management", "events", "task-manager", "setup", "recovery"}


def plain(text):
    return " ".join(html.unescape(re.sub(r"<[^>]+>", "", text)).split())


def cards(readme):
    section = "Desktop"
    # Standard table cards and standalone Markdown images with a tooltip.
    tokens = re.compile(r'^### (?P<section>[^\n]+)|<td\b[^>]*>(?P<card>.*?)</td>'
                        r'|!\[(?P<name>[^]\n]+)\]\(docs/images/(?P<image>[^)\s]+)\s+"(?P<desc>[^"]+)"\)',
                        re.M | re.S)
    for token in tokens.finditer(readme):
        if token["section"]:
            section = SECTIONS.get(token["section"], token["section"])
        elif token["card"] is not None:
            card = token["card"]
            if "docs/images/" not in card:
                continue
            image = re.search(r'<img\b[^>]*\bsrc=["\']docs/images/([^"\']+)["\']', card)
            info = re.search(r'<strong>(.*?)</strong>\s*<br\s*/?>(.*?)</p>', card, re.S)
            if not image or not info:
                raise ValueError(f"Incomplete gallery card at README offset {token.start()}")
            yield image[1], plain(info[1]), plain(info[2]), section
        else:
            yield token["image"], plain(token["name"]), plain(token["desc"]), section


def digest(data):
    return hashlib.sha256(data).hexdigest()[:16]


def build(source, output):
    readme = (source / "README.md").read_text(encoding="utf-8")
    page = (SITE / "index.html").read_text(encoding="utf-8")
    entries = {}
    images = {}
    for filename, name, description, section in cards(readme):
        if not re.fullmatch(r"[\w-]+\.(png|webp|jpe?g)", filename, re.ASCII) or not name or not description:
            raise ValueError(f"Invalid README screenshot or caption: {filename}")
        key = Path(filename).stem
        if key in entries:
            raise ValueError(f"Duplicate gallery ID: {key}")
        path = source / "docs" / "images" / filename
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"Missing or linked screenshot: {filename}")
        data = path.read_bytes()
        if not data.startswith((b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff", b"RIFF")):
            raise ValueError(f"Invalid screenshot: {filename}")
        src = f"screens/{key}-{digest(data)}{path.suffix}"
        entries[key] = dict(id=key, name=name, description=description,
                            category="System" if key in SYSTEM else section, src=src)
        images[filename] = src
        page = page.replace(f'"screens/{filename}"', f'"{src}"')

    referenced = set(re.findall(r'docs/images/([\w.-]+\.(?:png|webp|jpe?g))', readme))
    if missing := referenced - images.keys():
        raise ValueError(f"Add a gallery card or Markdown image title for: {sorted(missing)}")
    if missing := set(re.findall(r'data-open="([^"]+)"', page)) - entries.keys():
        raise ValueError(f"Missing taskbar or preview targets: {sorted(missing)}")

    order = dict.fromkeys(HIGHLIGHTS + list(entries))
    catalog = [entries[key] for key in order if key in entries]
    script = "const items = " + json.dumps(catalog, ensure_ascii=False) + ";\n"
    script += (SITE / "site.js").read_text(encoding="utf-8")
    (output / "screens").mkdir(parents=True)
    for filename, src in images.items():
        shutil.copyfile(source / "docs" / "images" / filename, output / src)
    shutil.copytree(SITE / "assets", output / "assets")
    for filename, data in [("site.js", script.encode()), ("style.css", (SITE / "style.css").read_bytes())]:
        target = f"{digest(data)}-{filename}"
        (output / target).write_bytes(data)
        page = page.replace(f'"{filename}"', f'"{target}"')
    (output / "index.html").write_text(page, encoding="utf-8")
    print(f"Built {len(catalog)} gallery entries from {len(images)} screenshots")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("source", type=Path, help="WinSmooth main checkout")
    args.add_argument("output", type=Path, help="New output directory")
    options = args.parse_args()
    build(options.source, options.output)
