#!/usr/bin/env python3
"""The guide (docs/guide) as pages of the GitHub wiki, and a check of it.

  scripts/guide-wiki.py --check          what is missing or leads nowhere
  scripts/guide-wiki.py <folder>         writes the wiki's pages there (a
                                         clone of lunaris.wiki.git): pages
                                         and pictures it wrote before and
                                         that are gone are taken away; it
                                         does not commit or push
"""
import json
import re
import shutil
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GUIDE = ROOT / "docs" / "guide"
LANGS = ("en", "vi")
HOME = {"en": "Home", "vi": "Trang-chủ"}
LINK = re.compile(r"(!?)\[([^\]]*)\]\(([^()\s]+)\)")
NOTE = "<!-- Made from docs/guide in the repository by scripts/guide-wiki.py: changes made here are lost. -->"

contents = json.loads((GUIDE / "guide.json").read_text())
pages = {p["slug"]: p for s in contents["sections"] for p in s["pages"]}


def wiki_name(slug, lang):
    # The file's name is the page's title in a wiki.
    title = re.sub(r'[\\/:*?"<>|#%,]', "", pages[slug][lang])
    return unicodedata.normalize("NFC", re.sub(r"\s+", "-", title.strip()))


def anchor(heading):
    text = re.sub(r"[*`]|\[([^\]]*)\]\([^)]*\)", lambda m: m.group(1) or "", heading).strip().lower()
    return "".join("-" if c == " " else c for c in text if c.isalnum() or c in " -_" or unicodedata.category(c).startswith("M"))


def outside_code(text):
    """The text with fenced and inline code blanked, the same length."""
    blank = lambda m: re.sub(r"[^\n]", " ", m.group(0))
    return re.sub(r"`[^`\n]+`", blank, re.sub(r"^ *```.*?^ *```", blank, text, flags=re.S | re.M))


def anchors(text):
    seen, out = {}, set()
    for h in re.findall(r"^#{1,6}\s+(.*)$", re.sub(r"^ *```.*?^ *```", "", text, flags=re.S | re.M), re.M):
        a = anchor(h)
        n = seen.get(a, 0)
        seen[a] = n + 1
        out.add(f"{a}-{n}" if n else a)
    return out


def check():
    bad, texts, used = [], {}, set()
    for slug in pages:
        for lang in LANGS:
            f = GUIDE / lang / f"{slug}.md"
            if f.exists():
                texts[lang, slug] = f.read_text()
            else:
                bad.append(f"{lang}/{slug}.md is missing")
    for lang in LANGS:
        for f in (GUIDE / lang).glob("*.md"):
            if f.stem not in pages:
                bad.append(f"{lang}/{f.name} is not in guide.json")
    for (lang, slug), text in texts.items():
        where = f"{lang}/{slug}.md"
        first = text.split("\n", 1)[0]
        if first != f"# {pages[slug][lang]}":
            bad.append(f"{where}: the first line is {first!r}, not its title in guide.json")
        if re.search(r"<[a-zA-Z/!]", outside_code(text)):
            bad.append(f"{where}: HTML")
        for bang, _, to in LINK.findall(outside_code(text)):
            if re.match(r"https?://", to):
                continue
            page, _, part = to.partition("#")
            if bang:
                picture = (GUIDE / lang / page).resolve()
                used.add(picture.name)
                if picture.parent != GUIDE / "images" or not picture.exists():
                    bad.append(f"{where}: no picture {to}")
                elif not picture.stem.endswith(f"-{lang}"):
                    bad.append(f"{where}: {to} is in another language")
            else:
                target = page.removesuffix(".md") if page else slug
                if (page and not page.endswith(".md")) or target not in pages:
                    bad.append(f"{where}: no page {to}")
                elif part and (lang, target) in texts and part not in anchors(texts[lang, target]):
                    bad.append(f"{where}: no heading {to}")
    for slug in pages:
        both = [texts.get((lang, slug)) for lang in LANGS]
        if all(both):
            shape = [(re.findall(r"^#+(?= )", outside_code(t), re.M), [p[2].rsplit("-", 1)[0] for p in LINK.findall(t) if p[0]]) for t in both]
            if shape[0] != shape[1]:
                bad.append(f"{slug}: the two languages differ in headings or pictures")
    for f in (GUIDE / "images").glob("*"):
        if f.name not in used:
            bad.append(f"images/{f.name} is not used")
    return bad


def page_for_wiki(text, lang, slug):
    text = text.split("\n", 1)[1].lstrip("\n")
    shown = outside_code(text)
    out, at = [], 0
    for m in LINK.finditer(shown):
        to = m.group(3)
        if re.match(r"https?://", to) or to.startswith("#"):
            continue
        page, _, part = to.partition("#")
        new = f"images/{Path(page).name}" if m.group(1) else wiki_name(page.removesuffix(".md"), lang) + (f"#{part}" if part else "")
        out += [text[at:m.start(3)], new]
        at = m.end(3)
    other = "vi" if lang == "en" else "en"
    switch = f"[{'Tiếng Việt' if other == 'vi' else 'English'}]({wiki_name(slug, other)})"
    return f"{NOTE}\n{switch}\n\n" + "".join(out) + text[at:]


def listing(lang):
    lines = []
    for s in contents["sections"]:
        lines += [f"### {s['title'][lang]}", ""] + [f"- [{p[lang]}]({wiki_name(p['slug'], lang)})" for p in s["pages"]] + [""]
    return "\n".join(lines)


def write(to):
    if not (to / ".git").exists():
        sys.exit(f"{to} is not a clone of the wiki (no .git there)")
    for f in to.glob("*.md"):
        if f.read_text().startswith(NOTE):
            f.unlink()
    shutil.rmtree(to / "images", ignore_errors=True)
    shutil.copytree(GUIDE / "images", to / "images")
    for slug in pages:
        for lang in LANGS:
            (to / f"{wiki_name(slug, lang)}.md").write_text(page_for_wiki((GUIDE / lang / f"{slug}.md").read_text(), lang, slug))
    intro = {
        "en": f"[Tiếng Việt]({HOME['vi']})\n\nHow to use Lunaris: control your computers from anywhere, in an app or a web browser. New here? Begin with [{pages['quick-start']['en']}]({wiki_name('quick-start', 'en')}). The same guide is at [lunadesk.net/docs](https://lunadesk.net/docs).",
        "vi": f"[English]({HOME['en']})\n\nCách dùng Lunaris: điều khiển máy tính của bạn từ bất cứ đâu, bằng ứng dụng hoặc trình duyệt. Mới dùng lần đầu? Hãy xem [{pages['quick-start']['vi']}]({wiki_name('quick-start', 'vi')}). Bản hướng dẫn này cũng có tại [lunadesk.net/docs](https://lunadesk.net/docs).",
    }
    for lang in LANGS:
        (to / f"{HOME[lang]}.md").write_text(f"{NOTE}\n{intro[lang]}\n\n{listing(lang)}")
    (to / "_Sidebar.md").write_text(f"{NOTE}\n**[English]({HOME['en']})** · **[Tiếng Việt]({HOME['vi']})**\n\n{listing('en')}\n---\n\n{listing('vi')}")
    print(f"{2 * len(pages) + 2} pages in {to}")


if len(sys.argv) != 2 or sys.argv[1] in ("-h", "--help"):
    sys.exit(__doc__)
problems = check()
print("\n".join(problems) or "The guide is complete.", file=sys.stderr if sys.argv[1] != "--check" else sys.stdout)
if sys.argv[1] == "--check" or problems:
    sys.exit(1 if problems else 0)
write(Path(sys.argv[1]))
