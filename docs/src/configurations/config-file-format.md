# Config File Format

All configuration settings are optional. Specify only the values you want to change, for example:

```toml
[color]
accent = "magenta"
```

The sections below list the settings and their defaults. Use `sauva --print-default-config` to print the full configuration, including every default keybinding.

The configuration structure is also described by [config.schema.json](https://github.com/lusingander/sauva/blob/master/config.schema.json). Sauva validates the configuration when starting the TUI, including terminal cell widths and keybinding conflicts.

## `color`

These settings control the TUI's colors:

| Setting | Default | Description |
| --- | --- | --- |
| `fg` | `"reset"` | Main text |
| `bg` | `"reset"` | Main background |
| `muted` | `"darkgray"` | Secondary text and labels |
| `accent` | `"cyan"` | Accented text and grapheme markers |
| `heading` | `"blue"` | Section headings |
| `border` | `"darkgray"` | Borders and scrollbars |
| `match` | `"yellow"` | Search and block filter matches |
| `key` | `"yellow"` | Key labels in help and the footer |
| `link` | `"blue"` | Link text |
| `selection.fg` | `"black"` | Active selection text |
| `selection.bg` | `"cyan"` | Active selection background |
| `inactive_selection.fg` | `"white"` | Inactive selection text |
| `inactive_selection.bg` | `"darkgray"` | Inactive selection background |
| `difference.fg` | `"black"` | Text in changed normalization spans |
| `difference.bg` | `"yellow"` | Background of changed normalization spans |
| `status.info` | `"green"` | Informational status messages |
| `status.warning` | `"yellow"` | Warning status messages |

Inactive selection colors apply to selections behind dialogs and the Original reference in normalization results.

Changed normalization spans are also underlined. Their colors are configured separately from the selection colors.

UI color values are strings in one of these formats:

- ANSI names: `reset`, `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `gray`, `darkgray`, `light-red`, `light-green`, `light-yellow`, `light-blue`, `light-magenta`, `light-cyan`, or `white`.
- RGB hexadecimal: `"#RRGGBB"`.
- Indexed color: a quoted number from `"0"` to `"255"`.

`reset` uses the terminal's default color. UI colors do not accept an alpha channel.

For example:

```toml
[color]
heading = "#89b4fa"
muted = "245"

[color.selection]
fg = "black"
bg = "light-blue"
```

## `glyph_preview`

| Setting | Default | Description |
| --- | --- | --- |
| `font_families` | `[]` | Preferred text font families, in order |
| `emoji_font_families` | `[]` | Preferred emoji font families, in order |
| `fg` | `"#f5f7fa"` | Glyph foreground color |
| `bg` | `"#00000000"` | Image background color |

Font family settings are arrays of family names. Empty or whitespace-only names are rejected. Image colors are strings in `#RRGGBB` or `#RRGGBBAA` format, including an optional alpha channel.

See [Glyph Preview](./glyph-preview.md) for examples and the complete font selection order.

## `ui`

| Setting | Default | Description |
| --- | --- | --- |
| `input_cursor` | `"native"` | Text input cursor |
| `bookmark_date_format` | `"%Y-%m-%d %H:%M %Z"` | Format for bookmark registration times |

### `input_cursor`

Use `"native"` for the terminal's native cursor or `{ text = "..." }` for a text cursor. Custom cursor text must occupy exactly one terminal cell, without control characters.

```toml
[ui]
input_cursor = { text = "|" }
```

### `bookmark_date_format`

Use a [strftime format](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html) for bookmark registration times. Times use the local time zone, for example `2026-10-16 14:32 JST` with the default format.

The format must produce nonempty text without control characters. Invalid formats are rejected at startup.

```toml
[ui]
bookmark_date_format = "%Y-%m-%d %H:%M:%S %:z"
```

See [Bookmarks](../features/bookmarks.md) for the list controls and storage location.

## `keybindings`

Use `[keybindings.<context>]` sections to customize controls. See [Custom Keybindings](../keybindings/custom-keybindings.md) for syntax, examples, and validation rules.
