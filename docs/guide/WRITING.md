# Writing the guide

The guide is written once, here, and shown in two places: the pages under
`lunadesk.net/docs` and the wiki on GitHub. `guide.json` is its table of
contents. Each page is `en/<slug>.md` and `vi/<slug>.md`, with the same
sections and pictures in both.

## Who reads it

People who are not technicians. They want to do one thing now.

- Say what the reader does and what they then see. Plain, short sentences.
- Use the exact words on the screen, in **bold**, in the page's language: take
  them from the English text in the code and its Vietnamese translation
  (`client-qml/qml/I18n.qml`, `web/src/i18n.ts`). Never invent a label.
- Everything stated must be true of the code as it is now: look it up. Leave
  out what cannot be confirmed. Do not describe plans.
- Say where something is only in the app, only on the web page, only for
  administrators, or only on one system.
- Vietnamese is written as a Vietnamese person would say it, not word for word.
- Technical detail (ports, files, commands) goes at the end of the page under
  its own heading, or to `docs/server.md` and `docs/agent.md` with a link.

## The shape of a page

1. `# Title` (as in guide.json), then one or two sentences: what this is for.
2. The most common task first, as numbered steps, with a picture.
3. `##` for each further task or part; `###` only when really needed.
4. A table when there are several options to explain: option, what it does,
   when to change it.
5. `## If it does not work` with the usual problems, when there are some.

## Markdown that both places understand

Headings `#` to `###`, paragraphs, **bold**, *italic*, `code`, fenced code,
`-` and `1.` lists (a nested list, a paragraph or a picture inside an item is
indented by three spaces), tables, links, pictures, and notes:

> **Note:** a quote that starts with a bold word (Note, Tip, Warning; Lưu ý,
> Mẹo, Cảnh báo).

No HTML. Links to other pages: `[Connect by ID](connect-by-id.md)` or
`[...](connect-by-id.md#some-heading)`. Files of the repository: full GitHub
address. Pictures: on a line of their own,
`![What the picture shows](../images/<slug>-<name>-en.webp)`.

## Pictures

`scripts/pictures/chapters/<slug>.qml` (the app) and `<slug>.cjs` (the web
page) make `images/<slug>-<name>-<en|vi>.webp`; run
`scripts/pictures/make.sh <slug>`. Read `scripts/pictures/kit/` first: it has
the sample computers, a real session (`live`), numbered marks and crops.

- Made-up data only: no real name, address, ID, password, key or QR code.
- Show the part that matters: a small window or a crop, not a large empty one.
- Use numbered marks when the text explains several parts, and a numbered
  list or table with the same numbers beside it.
- Look at every picture before using it, in both languages: nothing cut off,
  no error message by accident, no empty page.
