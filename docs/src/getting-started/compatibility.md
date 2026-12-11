# Compatibility

See [Requirements](./requirements.md) for supported operating systems and the minimum terminal size.

## Terminal Graphics

Sauva uses the [Kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/) with [Unicode placeholders](https://sw.kovidgoyal.net/kitty/graphics-protocol/#unicode-placeholders) for glyph images.

| Terminal | Graphics mode | Support |
| --- | --- | --- |
| [kitty](https://sw.kovidgoyal.net/kitty/) | `auto` | Supported |
| [Ghostty](https://ghostty.org) | `auto` | Supported |
| Other terminals supporting Kitty graphics and Unicode placeholders | `force` | Can be tried; compatibility is not guaranteed |
| Terminals supporting the iTerm2 inline image protocol | `iterm2` | Explicit opt-in; compatibility and future support are not guaranteed |
| Other terminals | `off` or `auto` | Text information remains available without glyph images |

Automatic detection recognizes `TERM=xterm-kitty` and `TERM=xterm-ghostty`.

If a compatible terminal is not detected, try:

```sh
sauva --graphics force
```

This skips detection; it does not add graphics support to the terminal. A terminal multiplexer or a changed `TERM` value may affect detection and image display.

The [iTerm2 inline image protocol](https://iterm2.com/documentation-images.html) is available only when selected explicitly:

```sh
sauva --graphics iterm2
```

Sixel is not implemented. To disable images, use:

```sh
sauva --graphics off
```

## Fonts

Optional fonts for additional character coverage include:

| Fonts | Useful for |
| --- | --- |
| [Noto Sans Symbols and Noto Sans Symbols 2](https://notofonts.github.io/noto-docs/website/use/#noto-families) | Symbols, arrows, and dingbats |
| [Noto Sans CJK](https://github.com/notofonts/noto-cjk) | Chinese, Japanese, and Korean characters |
| [Noto Color Emoji](https://github.com/googlefonts/noto-emoji) | Color emoji on Linux |

Coverage varies by font and version.

- macOS uses Core Text to find system fonts.
- Linux uses Fontconfig when available. If Fontconfig cannot be loaded, Sauva uses a best-effort font database lookup.

See [Glyph Preview](../configurations/glyph-preview.md) for preferred fonts and the selection order.
