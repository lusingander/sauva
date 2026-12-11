# Browse

Browse Unicode by numeric location or by a named block.

## Planes and Ranges

This path explores Unicode by code point value:

```text
Plane → Range → Code Point → Inspector
```

A plane contains 65,536 code points. Sauva divides each plane into ranges of 256 code points for browsing. These ranges are numeric subdivisions, independent of named Unicode blocks.

![Plane browser](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/plane.png)

![Range browser](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/range.png)

![Code point browser](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/code-points.png)

## Blocks

This path explores named blocks from the Unicode Character Database:

```text
Block → Code Point → Inspector
```

Blocks have different sizes and may leave gaps between them. The block list can be filtered by name.

![Block browser](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/block.png)

![Filtered block list](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/block-filter.png)

![Block code point browser](https://raw.githubusercontent.com/lusingander/sauva/refs/heads/master/img/block-code-points.png)

Code point grids include unassigned and special code points, so an entry may have no visible glyph. The Inspector provides the available property details for each entry.

## Operations

In the Inspector:

| Keys | Action |
| --- | --- |
| <kbd>p</kbd> | Open the Plane list |
| <kbd>r</kbd> | Open the Range list for the current plane |
| <kbd>b</kbd> | Open the Block list |
| <kbd>c</kbd> | Open code points in the current range |

| Keys | In Browse | While editing the Block filter |
| --- | --- | --- |
| Arrow keys | Select an item or code point | — |
| <kbd>/</kbd> | Edit the Block name filter | — |
| <kbd>Enter</kbd> | Open the next level or inspect the selected code point | Apply the filter and return to the Block list |
| <kbd>Backspace</kbd> | Return to the previous browse level, or to the Inspector at the starting level | Edit the query |
| <kbd>Esc</kbd> | Clear an active filter in the Block list; otherwise close Browse | Clear the filter |

See [Keybindings](../keybindings/index.md#browse-lists) for all Browse controls.
