# Keybindings

Press <kbd>F1</kbd> to open or close contextual help. Help and the footer show the active bindings, including your custom settings.

The tables below list the built-in bindings and the command names used in [Custom Keybindings](./custom-keybindings.md).

## Global

Context: `global`. These bindings apply in every screen, including help.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>Ctrl-C</kbd> | Quit Sauva |
| `help` | <kbd>F1</kbd> | Open or close help |

## Inspector

Context: `inspector`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd>, <kbd>Esc</kbd> | Quit |
| `previous_code_point` | <kbd>h</kbd>, <kbd>Left</kbd> | Inspect the previous code point |
| `next_code_point` | <kbd>l</kbd>, <kbd>Right</kbd> | Inspect the next code point |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous property |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next property |
| `previous_group` | <kbd>[</kbd> | Select the first property of the previous section |
| `next_group` | <kbd>]</kbd> | Select the first property of the next section |
| `page_up` | <kbd>Ctrl-U</kbd> | Move properties up one page |
| `page_down` | <kbd>Ctrl-D</kbd> | Move properties down one page |
| `first` | <kbd>g</kbd> | Select the first property |
| `last` | <kbd>G</kbd> | Select the last property |
| `activate` | <kbd>Enter</kbd> | Perform the selected property's action |
| `explain_property` | <kbd>e</kbd> | Explain the selected property |
| `copy_value` | <kbd>y</kbd> | Copy the selected property value |
| `open_copy_dialog` | <kbd>Y</kbd> | Choose a representation of the current code point |
| `toggle_properties` | <kbd>a</kbd> | Toggle Relevant / All properties |
| `search` | <kbd>/</kbd> | Open search |
| `toggle_bookmark` | <kbd>m</kbd> | Add or remove the current code point's bookmark |
| `bookmarks` | <kbd>M</kbd> | Open Bookmarks |
| `browse_planes` | <kbd>p</kbd> | Browse planes |
| `browse_ranges` | <kbd>r</kbd> | Browse ranges in the current plane |
| `browse_blocks` | <kbd>b</kbd> | Browse blocks |
| `browse_code_points` | <kbd>c</kbd> | Browse code points in the current range |
| `back` | <kbd>Backspace</kbd> | Return to the previous Inspector, bookmark list, or sequence |

## Property

Context: `property`. Open a property's explanation with <kbd>e</kbd> in the Inspector. The Inspector's bindings are inactive until you return.

| Command | Keys | Action |
| --- | --- | --- |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Scroll up one line |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Scroll down one line |
| `page_up` | <kbd>Ctrl-U</kbd> | Scroll up one page |
| `page_down` | <kbd>Ctrl-D</kbd> | Scroll down one page |
| `first` | <kbd>g</kbd> | Go to the beginning |
| `last` | <kbd>G</kbd> | Go to the end |
| `open_reference` | <kbd>o</kbd> | Open the specification in the default browser |
| `copy_reference_url` | <kbd>y</kbd> | Copy the specification URL |
| `close` | <kbd>Esc</kbd> | Return to the Inspector |

## Mapping Dialog

Context: `mapping_dialog`. This dialog opens when following a property with multiple mapped code points. The Inspector's bindings are inactive while the dialog is open.

| Command | Keys | Action |
| --- | --- | --- |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous mapped code point |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next mapped code point |
| `first` | <kbd>g</kbd> | Select the first mapped code point |
| `last` | <kbd>G</kbd> | Select the last mapped code point |
| `activate` | <kbd>Enter</kbd> | Close the dialog and inspect the selected code point |
| `close` | <kbd>Esc</kbd> | Cancel and return to the Inspector |

## Search

Context: `search`.

| Command | Keys | Action |
| --- | --- | --- |
| `previous_result` | <kbd>Up</kbd>, <kbd>Ctrl-P</kbd> | Select the previous result |
| `next_result` | <kbd>Down</kbd>, <kbd>Ctrl-N</kbd> | Select the next result |
| `inspect_result` | <kbd>Enter</kbd> | Open the selected result in the Inspector |
| `close` | <kbd>Esc</kbd> | Close search |

Character keys edit the query, including <kbd>j</kbd>, <kbd>k</kbd>, and <kbd>q</kbd>. Use the arrow keys or <kbd>Ctrl-P</kbd> / <kbd>Ctrl-N</kbd> to select results. Search input editing keys are reserved and cannot be assigned to commands.

## Bookmarks

Context: `bookmarks`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd> | Quit |
| `close` | <kbd>Esc</kbd> | Clear an active filter; otherwise close Bookmarks and return to the Inspector |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous bookmark |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next bookmark |
| `page_up` | <kbd>Ctrl-U</kbd> | Move up one page |
| `page_down` | <kbd>Ctrl-D</kbd> | Move down one page |
| `first` | <kbd>g</kbd> | Select the first bookmark |
| `last` | <kbd>G</kbd> | Select the last bookmark |
| `activate` | <kbd>Enter</kbd> | Inspect the selected code point |
| `toggle_bookmark` | <kbd>m</kbd> | Remove the selected bookmark |
| `switch_sort` | <kbd>s</kbd> | Switch sort order |
| `filter` | <kbd>/</kbd> | Edit the bookmark filter |

Use <kbd>Backspace</kbd> in the Inspector to return to the list. See [Bookmarks](../features/bookmarks.md) for registration times and storage.

## Bookmarks Filter

Context: `bookmarks_filter`. List navigation, sorting, and removal are inactive while editing the query.

| Command | Keys | Action |
| --- | --- | --- |
| `apply` | <kbd>Enter</kbd> | Apply the filter and return to the bookmark list |
| `close` | <kbd>Esc</kbd> | Clear the filter |

Character keys edit the filter query, as in [Search](#search). Applying an empty query or one containing only ASCII whitespace clears the filter.

## Sequence

Context: `sequence`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd>, <kbd>Esc</kbd> | Quit |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous code point |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next code point |
| `previous_group` | <kbd>[</kbd> | Select the first code point of the previous grapheme cluster |
| `next_group` | <kbd>]</kbd> | Select the first code point of the next grapheme cluster |
| `first` | <kbd>g</kbd> | Select the first code point |
| `last` | <kbd>G</kbd> | Select the last code point |
| `activate` | <kbd>Enter</kbd> | Inspect the selected code point |
| `normalize` | <kbd>n</kbd> | Compare normalization forms |
| `open_copy_dialog` | <kbd>Y</kbd> | Open copy candidates |

## Normalization

Context: `normalization`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd> | Quit |
| `close` | <kbd>Esc</kbd> | Return to the original sequence |
| `back` | <kbd>Backspace</kbd> | Return to the original sequence |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous normalization form |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next normalization form |
| `first` | <kbd>g</kbd> | Select NFC |
| `last` | <kbd>G</kbd> | Select NFKD |
| `activate` | <kbd>Enter</kbd> | Inspect the selected normalization result |
| `copy_value` | <kbd>y</kbd> | Copy the exact normalized text |
| `open_copy_dialog` | <kbd>Y</kbd> | Choose a representation of the whole normalized result |

## Normalization Result

Context: `normalization_result`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd> | Quit |
| `close` | <kbd>Esc</kbd> | Return to normalization comparison |
| `back` | <kbd>Backspace</kbd> | Return to normalization comparison |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous code point |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next code point |
| `previous_group` | <kbd>[</kbd> | Select the first code point of the previous grapheme cluster |
| `next_group` | <kbd>]</kbd> | Select the first code point of the next grapheme cluster |
| `first` | <kbd>g</kbd> | Select the first code point |
| `last` | <kbd>G</kbd> | Select the last code point |
| `activate` | <kbd>Enter</kbd> | Inspect the selected code point |
| `open_copy_dialog` | <kbd>Y</kbd> | Open copy candidates for the normalized text |

Use <kbd>Backspace</kbd> in the Inspector to return to this result.

## Copy Dialog

Context: `copy_dialog`. These bindings apply to the dialog opened from Inspector, Sequence, or either Normalization screen. The source screen's bindings are inactive while the dialog is open. See [Copying](../features/copying.md) for available targets and formats.

| Command | Keys | Action |
| --- | --- | --- |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous target |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next target |
| `move_left` | <kbd>h</kbd>, <kbd>Left</kbd> | Select the previous format |
| `move_right` | <kbd>l</kbd>, <kbd>Right</kbd> | Select the next format |
| `first` | <kbd>g</kbd> | Select the first target |
| `last` | <kbd>G</kbd> | Select the last target |
| `activate` | <kbd>Enter</kbd> | Copy the selected target and format |
| `close` | <kbd>Esc</kbd> | Cancel and return to the source screen |

Global <kbd>F1</kbd> opens the shared Copy Dialog help. Global <kbd>Ctrl-C</kbd> still quits.

## Browse Lists

Contexts: `browse_plane`, `browse_range`, and `browse_block`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd> | Quit |
| `close` | <kbd>Esc</kbd> | Cancel browsing and return to the Inspector |
| `back` | <kbd>Backspace</kbd> | Return to the previous browse level, or to the Inspector at the top |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Select the previous item |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Select the next item |
| `first` | <kbd>g</kbd> | Select the first item |
| `last` | <kbd>G</kbd> | Select the last item |
| `activate` | <kbd>Enter</kbd> | Open ranges in a plane, or code points in a range or block |

`browse_range` and `browse_block` additionally support:

| Command | Keys | Action |
| --- | --- | --- |
| `page_up` | <kbd>Ctrl-U</kbd> | Move backward by a large step |
| `page_down` | <kbd>Ctrl-D</kbd> | Move forward by a large step |

`browse_block` also supports:

| Command | Keys | Action |
| --- | --- | --- |
| `filter` | <kbd>/</kbd> | Edit the block name filter |

With an active filter, `browse_block.close` clears it and keeps the Block list open.

## Browse Block Filter

Context: `browse_block_filter`. List navigation is inactive while editing the query.

| Command | Keys | Action |
| --- | --- | --- |
| `apply` | <kbd>Enter</kbd> | Apply the filter and return to the Block list |
| `close` | <kbd>Esc</kbd> | Clear the filter |

Character keys edit the filter query, as in [Search](#search).

## Browse Code Points

Context: `browse_code_points`.

| Command | Keys | Action |
| --- | --- | --- |
| `quit` | <kbd>q</kbd> | Quit |
| `close` | <kbd>Esc</kbd> | Cancel browsing and return to the Inspector |
| `back` | <kbd>Backspace</kbd> | Return to the previous browse level |
| `move_left` | <kbd>h</kbd>, <kbd>Left</kbd> | Move left |
| `move_right` | <kbd>l</kbd>, <kbd>Right</kbd> | Move right |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Move up one row |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Move down one row |
| `page_up` | <kbd>Ctrl-U</kbd> | Move backward by a large step |
| `page_down` | <kbd>Ctrl-D</kbd> | Move forward by a large step |
| `first` | <kbd>g</kbd> | Select the first code point in the range or block |
| `last` | <kbd>G</kbd> | Select the last code point in the range or block |
| `activate` | <kbd>Enter</kbd> | Inspect the selected code point |

## Help

Context: `help`. The underlying screen's commands are inactive while help is open; global bindings remain active.

| Command | Keys | Action |
| --- | --- | --- |
| `close` | <kbd>Esc</kbd> | Close help |
| `move_up` | <kbd>k</kbd>, <kbd>Up</kbd> | Scroll up one line |
| `move_down` | <kbd>j</kbd>, <kbd>Down</kbd> | Scroll down one line |
| `page_up` | <kbd>Ctrl-U</kbd> | Scroll up one page |
| `page_down` | <kbd>Ctrl-D</kbd> | Scroll down one page |
| `first` | <kbd>g</kbd> | Go to the beginning |
| `last` | <kbd>G</kbd> | Go to the end |
