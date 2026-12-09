# Introduction

Sauva is a terminal application for searching and browsing Unicode code points. It shows Unicode properties and a glyph preview in a responsive TUI.

![Sauva demo](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/demo.gif)

![Sequence and normalization demo](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/demo-sequence.gif)

## Key Features

- Inspect Unicode names, properties, encodings, and decomposition mappings.
- Search by character, code point, Unicode name, or formal name alias.
- Browse Unicode planes, ranges, blocks, and code points.
- Analyze text as code points and grapheme clusters in Sequence mode.
- Compare NFC, NFD, NFKC, and NFKD normalization forms.
- Preview glyphs using installed fonts and a terminal graphics protocol.
- Customize colors, fonts, and keybindings.

For example, use Sauva to identify an invisible character, find a symbol by name, or examine how an emoji or accented letter is represented in a string.

Sauva also provides [non-interactive reports and string literals](./getting-started/non-interactive-usage.md) for terminal output and scripts.

## Unicode Data

Sauva bundles Unicode 18.0.0 data and uses the same version for normalization and grapheme segmentation. Browsing and property lookup work offline, and the bundled data version is shown in the Inspector.

Glyphs depend on the fonts installed on your system. A character can have Unicode data even when no installed font can display it.

----

Built with Rust and [Ratatui](https://github.com/ratatui/ratatui).
Sauva is available on [GitHub](https://github.com/lusingander/sauva) under the [MIT License](https://github.com/lusingander/sauva/blob/master/LICENSE).

The generated Unicode data is distributed under the [Unicode License v3](https://github.com/lusingander/sauva/blob/master/UNICODE-LICENSE.txt). See the [third-party notices](https://github.com/lusingander/sauva/blob/master/THIRD_PARTY_NOTICES.md) for details.
