# Bookmarks

Save code points to revisit them across sessions.

![Bookmarked code point](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/bookmark-added.png)

## Bookmark List

![Bookmark list](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/bookmarks.png)

Bookmarks can be sorted by registration time or code point, in ascending or descending order.

Filter the list by the displayed name or code point notation, such as `latin`, `U+2192`, or `2192`. Filtering uses ASCII case-insensitive substring matching, ignores leading and trailing ASCII whitespace, and keeps the current sort order. Displayed fallback names such as `Unassigned` are included.

## Registration Time

Customize the display of registration times with [`ui.bookmark_date_format`](../configurations/config-file-format.md#bookmark_date_format).

## Storage

Bookmarks are saved in `$XDG_DATA_HOME/sauva/bookmarks.toml`, or `~/.local/share/sauva/bookmarks.toml` when `XDG_DATA_HOME` is unset or empty.

Any code point that Sauva can inspect can be bookmarked, including unassigned code points and surrogates.

## Operations

In the Inspector:

| Keys | Action |
| --- | --- |
| <kbd>m</kbd> | Add or remove the current code point's bookmark |
| <kbd>M</kbd> | Open Bookmarks |

| Keys | In Bookmarks | While editing the filter |
| --- | --- | --- |
| <kbd>Up</kbd> / <kbd>Down</kbd> | Select a bookmark | — |
| <kbd>/</kbd> | Edit the filter | — |
| <kbd>Enter</kbd> | Open the selected code point in the Inspector | Apply the filter and return to the list |
| <kbd>m</kbd> | Remove the selected bookmark | Edit the query |
| <kbd>s</kbd> | Switch sort order | Edit the query |
| <kbd>Esc</kbd> | Clear an active filter; otherwise close Bookmarks | Clear the filter |

<kbd>Backspace</kbd> in the Inspector returns to the bookmark list.

See [Keybindings](../keybindings/index.md#bookmarks) for all Bookmarks controls.
