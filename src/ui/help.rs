use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span, Text},
    widgets::Paragraph,
};

use crate::{
    app::AppState,
    input::context_for_state,
    keybindings::{Command, Context, KeyLabelStyle, ResolvedKeymap, format_key},
    ui::{
        layout,
        scrollbar::{self, ViewportScrollbar},
        theme::ColorTheme,
        workspace,
    },
};

const KEY_COLUMN_WIDTH: usize = 24;
const SECTION_LABEL_HEIGHT: u16 = 1;
const ABOUT_HEIGHT: u16 = 5;
const SECTION_GAP_HEIGHT: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PackageMetadata {
    name: &'static str,
    description: &'static str,
    version: &'static str,
    repository: &'static str,
}

const CARGO_PACKAGE: PackageMetadata = PackageMetadata {
    name: env!("CARGO_PKG_NAME"),
    description: env!("CARGO_PKG_DESCRIPTION"),
    version: env!("CARGO_PKG_VERSION"),
    repository: env!("CARGO_PKG_REPOSITORY"),
};

#[cfg(test)]
const FIXTURE_PACKAGE: PackageMetadata = PackageMetadata {
    name: "sauva",
    description: "Terminal Unicode Explorer",
    version: "1.2.3",
    repository: "https://example.com/sauva",
};

#[cfg(not(test))]
const DISPLAY_PACKAGE: PackageMetadata = CARGO_PACKAGE;
#[cfg(test)]
const DISPLAY_PACKAGE: PackageMetadata = FIXTURE_PACKAGE;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportMetrics {
    pub viewport_height: usize,
    pub document_height: usize,
}

#[derive(Debug, Clone, Copy)]
struct HelpItem {
    command: Command,
    description: &'static str,
}

#[derive(Debug, Clone)]
struct ShortHelpItem {
    commands: Vec<Command>,
    description: &'static str,
    priority: u8,
}

#[derive(Debug, Clone)]
struct RenderedShortHelpItem {
    keys: String,
    description: &'static str,
    priority: u8,
}

#[derive(Debug, Clone)]
pub struct FooterContent {
    pub left: Line<'static>,
    pub right: Line<'static>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HelpSections {
    about_label: Rect,
    about: Rect,
    keybindings_label: Rect,
    help: Rect,
}

pub fn viewport_metrics(area: Rect, state: &AppState, keymap: &ResolvedKeymap) -> ViewportMetrics {
    let Some(layout) = layout::calculate(area) else {
        return ViewportMetrics::default();
    };
    let sections = help_sections(layout.main);
    let context = context_for_state(state);
    let document = document(
        context,
        state.has_inspector_parent(),
        keymap,
        Style::new(),
        Style::new(),
        usize::from(sections.help.width),
    );
    let document_height = document.lines.len();

    ViewportMetrics {
        viewport_height: usize::from(sections.help.height),
        document_height,
    }
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    keymap: &ResolvedKeymap,
    color_theme: &ColorTheme,
) {
    let context = context_for_state(state);
    let sections = help_sections(area);
    let document = document(
        context,
        state.has_inspector_parent(),
        keymap,
        Style::new().fg(color_theme.fg),
        Style::new().fg(color_theme.key),
        usize::from(sections.help.width),
    );
    let document_height = document.lines.len();
    let visible = state.help().visible_range();
    let start = visible.start.min(document_height);
    let end = visible.end.max(start).min(document_height);

    frame.render_widget(
        Paragraph::new("About").style(color_theme.heading_style()),
        sections.about_label,
    );
    frame.render_widget(
        Paragraph::new(about_document(
            DISPLAY_PACKAGE,
            Style::new().fg(color_theme.fg),
            Style::new().fg(color_theme.link),
        )),
        sections.about,
    );
    frame.render_widget(
        Paragraph::new(format!("Keybindings · {}", context_label(context)))
            .style(color_theme.heading_style()),
        sections.keybindings_label,
    );
    frame.render_widget(
        Paragraph::new(document).scroll((u16::try_from(start).unwrap_or(u16::MAX), 0)),
        sections.help,
    );
    frame.render_widget(
        ViewportScrollbar::new(document_height, start..end).style(color_theme.border_style()),
        scrollbar::area_after(sections.help),
    );
}

fn about_document(
    package: PackageMetadata,
    normal_style: Style,
    link_style: Style,
) -> Text<'static> {
    Text::from(vec![
        Line::from(Span::styled(
            format!("{} - {}", package.name, package.description),
            normal_style,
        )),
        Line::default(),
        Line::from(Span::styled(
            format!("Version: {}", package.version),
            normal_style,
        )),
        Line::default(),
        Line::from(Span::styled(package.repository, link_style)),
    ])
}

pub fn footer(
    context: Context,
    state: &AppState,
    width: u16,
    keymap: &ResolvedKeymap,
    color_theme: &ColorTheme,
) -> FooterContent {
    let has_filter = match context {
        Context::Bookmarks => state.bookmarks().filter().is_some(),
        Context::BrowseBlock => state
            .browse()
            .is_some_and(|browse| browse.block_filter().is_some()),
        _ => false,
    };
    let inspector_action = if context == Context::Inspector {
        state
            .inspector_field()
            .and_then(|field| field.action().map(|action| action.label()))
    } else {
        None
    };
    let copy_source = state.copy_dialog().and_then(|_| state.copy_source());
    let mut items = short_help_items(context, state.has_inspector_parent())
        .into_iter()
        .filter_map(|mut item| {
            if context == Context::Inspector && item.commands == [Command::Activate] {
                item.description = inspector_action?;
            }
            if matches!(context, Context::BrowseBlock | Context::Bookmarks)
                && has_filter
                && item.commands == [Command::Close]
            {
                item.description = "Clear";
            }
            Some(item)
        })
        .filter(|item| {
            if context != Context::CopyDialog {
                return true;
            }
            let Some(source) = copy_source else {
                return true;
            };
            match item.commands.as_slice() {
                [Command::MoveUp, Command::MoveDown] => source.targets().len() > 1,
                [Command::MoveLeft, Command::MoveRight] => source.formats().len() > 1,
                _ => true,
            }
        })
        .filter_map(|item| render_short_help_item(context, item, keymap))
        .collect::<Vec<_>>();
    let help = render_short_help_item(
        context,
        short(
            &[Command::Help],
            if context == Context::Help {
                "Close"
            } else {
                "Help"
            },
            0,
        ),
        keymap,
    );
    let help_width = help.as_ref().map_or(0, |item| footer_item_width(item) + 2);

    while footer_width(&items) + help_width > usize::from(width) {
        let Some(index) = items
            .iter()
            .enumerate()
            .max_by_key(|(index, item)| (item.priority, *index))
            .map(|(index, _)| index)
        else {
            break;
        };
        items.remove(index);
    }

    FooterContent {
        left: footer_line(&items, color_theme),
        right: footer_line(&help.into_iter().collect::<Vec<_>>(), color_theme),
    }
}

fn document(
    context: Context,
    has_inspector_parent: bool,
    keymap: &ResolvedKeymap,
    normal_style: Style,
    key_style: Style,
    width: usize,
) -> Text<'static> {
    let mut lines = help_items(context, has_inspector_parent)
        .into_iter()
        .filter_map(|item| help_lines(context, item, keymap, normal_style, key_style, width))
        .flatten()
        .collect::<Vec<_>>();

    if matches!(
        context,
        Context::Search | Context::BrowseBlockFilter | Context::BookmarksFilter
    ) {
        lines.push(Line::default());
        lines.extend(wrap_plain_text(
            "Type normally to edit the query; command keys take precedence.",
            width,
        ));
    }
    if context == Context::CopyDialog {
        lines.push(Line::default());
        lines.extend(wrap_plain_text(
            "Select a target and cycle output formats. Formats: Text, JSON String, Rust String, Code Point List, UTF-8 Hex, UTF-16 Units. JSON and Rust strings include quotes and use ASCII escapes. Preview labels and ellipses are not copied.",
            width,
        ));
    }

    Text::from(lines)
}

fn help_lines(
    context: Context,
    item: HelpItem,
    keymap: &ResolvedKeymap,
    normal_style: Style,
    key_style: Style,
    width: usize,
) -> Option<Vec<Line<'static>>> {
    let keys = keymap.keys_for_active(context, item.command);
    if keys.is_empty() {
        return None;
    }
    let labels = keys
        .into_iter()
        .map(|key| format_key(key, KeyLabelStyle::Full))
        .collect::<Vec<_>>();
    let key_text = labels.join("  ");
    let key_width = Line::from(key_text.as_str()).width();
    let key_column_width = KEY_COLUMN_WIDTH.max(key_width);
    if width <= key_column_width + 1 {
        let mut lines = vec![Line::from(key_spans(&labels, normal_style, key_style))];
        lines.extend(wrap_plain_text(item.description, width));
        return Some(lines);
    }

    let description_width = width - key_column_width - 1;
    let mut description_lines = wrap_words(item.description, description_width).into_iter();
    let first_description = description_lines.next().unwrap_or_default();
    let mut first_line = key_spans(&labels, normal_style, key_style);
    first_line.push(Span::styled(
        " ".repeat(key_column_width - key_width + 1),
        normal_style,
    ));
    first_line.push(Span::styled(first_description, normal_style));
    let mut lines = vec![Line::from(first_line)];
    lines.extend(description_lines.map(|description| {
        Line::from(Span::styled(
            format!("{}{}", " ".repeat(key_column_width + 1), description),
            normal_style,
        ))
    }));
    Some(lines)
}

fn key_spans(labels: &[String], normal_style: Style, key_style: Style) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("  ", normal_style));
        }
        spans.push(Span::styled(label.clone(), key_style));
    }
    spans
}

fn wrap_plain_text(text: &str, width: usize) -> Vec<Line<'static>> {
    wrap_words(text, width).into_iter().map(Line::raw).collect()
}

fn wrap_words(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if Line::from(candidate.as_str()).width() <= width {
            current = candidate;
        } else {
            if !current.is_empty() {
                lines.push(current);
            }
            current = word.to_owned();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn help_items(context: Context, has_inspector_parent: bool) -> Vec<HelpItem> {
    use crate::keybindings::Command as C;

    let mut items = match context {
        Context::Inspector => vec![
            item(C::PreviousCodePoint, "Previous code point"),
            item(C::NextCodePoint, "Next code point"),
            item(C::MoveUp, "Select the previous property"),
            item(C::MoveDown, "Select the next property"),
            item(
                C::PreviousGroup,
                "Select the first property of the previous section",
            ),
            item(
                C::NextGroup,
                "Select the first property of the next section",
            ),
            item(C::PageUp, "Move properties up one page"),
            item(C::PageDown, "Move properties down one page"),
            item(C::First, "Select the first property"),
            item(C::Last, "Select the last property"),
            item(C::Activate, "Perform the selected property's action"),
            item(C::ExplainProperty, "Explain the selected property"),
            item(C::CopyValue, "Copy the selected property value"),
            item(
                C::OpenCopyDialog,
                "Choose a representation of the current code point",
            ),
            item(C::ToggleProperties, "Toggle relevant or all properties"),
            item(C::OpenSearch, "Open search"),
            item(C::ToggleBookmark, "Add or remove the code point's bookmark"),
            item(C::OpenBookmarks, "Open bookmarks"),
            item(C::BrowsePlanes, "Browse planes"),
            item(C::BrowseRanges, "Browse ranges"),
            item(C::BrowseBlocks, "Browse blocks"),
            item(C::BrowseCodePoints, "Browse code points"),
            item(C::Back, "Return to the previous screen"),
            item(C::Quit, "Quit"),
        ],
        Context::Property => vec![
            item(C::MoveUp, "Scroll up one line"),
            item(C::MoveDown, "Scroll down one line"),
            item(C::PageUp, "Scroll up one page"),
            item(C::PageDown, "Scroll down one page"),
            item(C::First, "Go to the beginning"),
            item(C::Last, "Go to the end"),
            item(C::OpenReference, "Open the specification in a browser"),
            item(C::CopyReferenceUrl, "Copy the specification URL"),
            item(C::Close, "Return to the Inspector"),
            item(C::Quit, "Quit"),
        ],
        Context::Bookmarks => vec![
            item(C::MoveUp, "Select the previous bookmark"),
            item(C::MoveDown, "Select the next bookmark"),
            item(C::PageUp, "Move up one page"),
            item(C::PageDown, "Move down one page"),
            item(C::First, "Select the first bookmark"),
            item(C::Last, "Select the last bookmark"),
            item(C::Activate, "Inspect the selected code point"),
            item(C::ToggleBookmark, "Remove the selected bookmark"),
            item(C::SwitchSort, "Switch sort order"),
            item(C::OpenFilter, "Edit the bookmark filter"),
            item(C::Close, "Clear the filter or return to the Inspector"),
            item(C::Quit, "Quit"),
        ],
        Context::BookmarksFilter => vec![
            item(
                C::ApplyFilter,
                "Apply the filter and return to the bookmark list",
            ),
            item(C::Close, "Clear the filter and restore the bookmark list"),
            item(C::Quit, "Quit"),
        ],
        Context::Search => vec![
            item(C::PreviousResult, "Select the previous result"),
            item(C::NextResult, "Select the next result"),
            item(C::InspectResult, "Inspect the selected result"),
            item(C::Close, "Close search"),
            item(C::Quit, "Quit"),
        ],
        Context::Sequence => vec![
            item(C::MoveUp, "Select the previous code point"),
            item(C::MoveDown, "Select the next code point"),
            item(
                C::PreviousGroup,
                "Select the first code point of the previous grapheme",
            ),
            item(
                C::NextGroup,
                "Select the first code point of the next grapheme",
            ),
            item(C::First, "Select the first code point"),
            item(C::Last, "Select the last code point"),
            item(C::Activate, "Inspect the selected code point"),
            item(C::Normalize, "Compare Unicode normalization forms"),
            item(C::OpenCopyDialog, "Open copy candidates"),
            item(C::Quit, "Quit"),
        ],
        Context::Normalization => vec![
            item(C::MoveUp, "Select the previous normalization form"),
            item(C::MoveDown, "Select the next normalization form"),
            item(C::First, "Select NFC"),
            item(C::Last, "Select NFKD"),
            item(C::Activate, "Inspect the selected normalization result"),
            item(C::CopyValue, "Copy the exact normalized text"),
            item(
                C::OpenCopyDialog,
                "Choose a representation of the whole normalized result",
            ),
            item(C::Back, "Return to the original sequence"),
            item(C::Close, "Return to the original sequence"),
            item(C::Quit, "Quit"),
        ],
        Context::NormalizationResult => vec![
            item(C::MoveUp, "Select the previous code point"),
            item(C::MoveDown, "Select the next code point"),
            item(
                C::PreviousGroup,
                "Select the first code point of the previous grapheme",
            ),
            item(
                C::NextGroup,
                "Select the first code point of the next grapheme",
            ),
            item(C::First, "Select the first code point"),
            item(C::Last, "Select the last code point"),
            item(C::Activate, "Inspect the selected code point"),
            item(C::OpenCopyDialog, "Open copy candidates"),
            item(C::Back, "Return to normalization comparison"),
            item(C::Close, "Return to normalization comparison"),
            item(C::Quit, "Quit"),
        ],
        Context::CopyDialog => vec![
            item(C::MoveUp, "Select the previous copy target"),
            item(C::MoveDown, "Select the next copy target"),
            item(C::MoveLeft, "Select the previous output format"),
            item(C::MoveRight, "Select the next output format"),
            item(C::First, "Select the first copy target"),
            item(C::Last, "Select the last copy target"),
            item(C::Activate, "Copy the selected target and format"),
            item(C::Close, "Cancel and return to the source screen"),
            item(C::Quit, "Quit"),
        ],
        Context::MappingDialog => vec![
            item(C::MoveUp, "Select the previous mapped code point"),
            item(C::MoveDown, "Select the next mapped code point"),
            item(C::First, "Select the first mapped code point"),
            item(C::Last, "Select the last mapped code point"),
            item(C::Activate, "Inspect the selected code point"),
            item(C::Close, "Cancel and return to the Inspector"),
            item(C::Quit, "Quit"),
        ],
        Context::BrowsePlane => vec![
            item(C::MoveUp, "Select the previous plane"),
            item(C::MoveDown, "Select the next plane"),
            item(C::First, "Select the first plane"),
            item(C::Last, "Select the last plane"),
            item(C::Activate, "Open ranges in the selected plane"),
            item(C::Back, "Return to Inspector"),
            item(C::Close, "Cancel browse"),
            item(C::Quit, "Quit"),
        ],
        Context::BrowseRange => vec![
            item(C::MoveUp, "Select the previous range"),
            item(C::MoveDown, "Select the next range"),
            item(C::PageUp, "Move backward by a large step"),
            item(C::PageDown, "Move forward by a large step"),
            item(C::First, "Select the first range"),
            item(C::Last, "Select the last range"),
            item(C::Activate, "Open code points in the selected range"),
            item(C::Back, "Return to the previous screen"),
            item(C::Close, "Cancel browse"),
            item(C::Quit, "Quit"),
        ],
        Context::BrowseBlock => vec![
            item(C::OpenFilter, "Filter blocks by name"),
            item(C::MoveUp, "Select the previous block"),
            item(C::MoveDown, "Select the next block"),
            item(C::PageUp, "Move backward by a large step"),
            item(C::PageDown, "Move forward by a large step"),
            item(C::First, "Select the first block"),
            item(C::Last, "Select the last block"),
            item(C::Activate, "Open code points in the selected block"),
            item(C::Back, "Return to Inspector"),
            item(C::Close, "Clear the filter or return to the Inspector"),
            item(C::Quit, "Quit"),
        ],
        Context::BrowseBlockFilter => vec![
            item(
                C::ApplyFilter,
                "Apply the filter and return to the block list",
            ),
            item(C::Close, "Clear the filter and restore the block list"),
        ],
        Context::BrowseCodePoints => vec![
            item(C::MoveLeft, "Move to the code point on the left"),
            item(C::MoveRight, "Move to the code point on the right"),
            item(C::MoveUp, "Move to the row above"),
            item(C::MoveDown, "Move to the row below"),
            item(C::PageUp, "Move backward by a large step"),
            item(C::PageDown, "Move forward by a large step"),
            item(
                C::First,
                "Move to the first code point in the range or block",
            ),
            item(C::Last, "Move to the last code point in the range or block"),
            item(C::Activate, "Inspect the selected code point"),
            item(C::Back, "Return to the previous screen"),
            item(C::Close, "Cancel browse"),
            item(C::Quit, "Quit"),
        ],
        Context::Help => vec![
            item(C::MoveUp, "Move help up one line"),
            item(C::MoveDown, "Move help down one line"),
            item(C::PageUp, "Move help up one page"),
            item(C::PageDown, "Move help down one page"),
            item(C::First, "Move to the start of help"),
            item(C::Last, "Move to the end of help"),
            item(C::Close, "Close help"),
            item(C::Quit, "Quit"),
        ],
        Context::Global => vec![item(C::Quit, "Quit")],
    };
    if !has_inspector_parent && context == Context::Inspector {
        items.retain(|item| item.command != C::Back);
    }
    items.push(item(C::Help, "Open or close help"));
    items
}

fn item(command: Command, description: &'static str) -> HelpItem {
    HelpItem {
        command,
        description,
    }
}

#[rustfmt::skip]
fn short_help_items(context: Context, has_inspector_parent: bool) -> Vec<ShortHelpItem> {
    use crate::keybindings::Command as C;

    let mut items = match context {
        Context::Inspector => vec![
            short(&[C::PreviousCodePoint, C::NextCodePoint], "Point", 1),
            short(&[C::MoveUp, C::MoveDown], "Field", 1),
            short(&[C::PreviousGroup, C::NextGroup], "Section", 2),
            short(&[C::PageUp, C::PageDown], "Page", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Activate", 2),
            short(&[C::ExplainProperty], "Explain", 2),
            short(&[C::CopyValue], "Copy", 1),
            short(&[C::OpenCopyDialog], "Copy...", 0),
            short(&[C::OpenSearch], "Search", 2),
            short(&[C::ToggleBookmark, C::OpenBookmarks], "Bookmarks", 3),
            short(&[C::BrowsePlanes, C::BrowseRanges, C::BrowseBlocks, C::BrowseCodePoints], "Browse", 2),
            short(&[C::Back], "Back", 1),
            short(&[C::Quit], "Quit", 0),
        ],
        Context::Property => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Page", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::OpenReference], "Reference", 1),
            short(&[C::CopyReferenceUrl], "Copy URL", 2),
            short(&[C::Close], "Back", 0),
        ],
        Context::Bookmarks => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Page", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Inspect", 0),
            short(&[C::ToggleBookmark], "Remove", 0),
            short(&[C::SwitchSort], "Sort", 1),
            short(&[C::OpenFilter], "Filter", 0),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 3),
        ],
        Context::Search => vec![
            short(&[C::PreviousResult, C::NextResult], "Move", 1),
            short(&[C::InspectResult], "Inspect", 1),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::Sequence => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PreviousGroup, C::NextGroup], "Grapheme", 2),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Inspect", 1),
            short(&[C::Normalize], "Normalize", 1),
            short(&[C::OpenCopyDialog], "Copy...", 0),
            short(&[C::Quit], "Quit", 0),
        ],
        Context::Normalization => vec![
            short(&[C::MoveUp, C::MoveDown], "Form", 1),
            short(&[C::Activate], "Inspect", 1),
            short(&[C::CopyValue], "Copy", 0),
            short(&[C::OpenCopyDialog], "Copy...", 0),
            short(&[C::Back, C::Close], "Sequence", 0),
            short(&[C::Quit], "Quit", 3),
        ],
        Context::NormalizationResult => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PreviousGroup, C::NextGroup], "Grapheme", 2),
            short(&[C::Activate], "Inspect", 1),
            short(&[C::OpenCopyDialog], "Copy...", 0),
            short(&[C::Back, C::Close], "Back", 0),
            short(&[C::Quit], "Quit", 3),
        ],
        Context::CopyDialog => vec![
            short(&[C::MoveUp, C::MoveDown], "Target", 0),
            short(&[C::MoveLeft, C::MoveRight], "Format", 0),
            short(&[C::Activate], "Copy", 0),
            short(&[C::Close], "Cancel", 0),
            short(&[C::Quit], "Quit", 3),
        ],
        Context::MappingDialog => vec![
            short(&[C::MoveUp, C::MoveDown], "Select", 0),
            short(&[C::First, C::Last], "Ends", 2),
            short(&[C::Activate], "Inspect", 0),
            short(&[C::Close], "Cancel", 0),
        ],
        Context::BrowsePlane => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Ranges", 1),
            short(&[C::Back], "Back", 1),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::BrowseRange => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Jump", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Points", 1),
            short(&[C::Back], "Back", 1),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::BrowseBlock => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Jump", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Points", 1),
            short(&[C::OpenFilter], "Filter", 0),
            short(&[C::Back], "Back", 1),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::BrowseBlockFilter | Context::BookmarksFilter => vec![
            short(&[C::ApplyFilter], "Apply", 0),
            short(&[C::Close], "Clear", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::BrowseCodePoints => vec![
            short(&[C::MoveLeft, C::MoveRight, C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Jump", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Activate], "Inspect", 1),
            short(&[C::Back], "Back", 1),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 2),
        ],
        Context::Help => vec![
            short(&[C::MoveUp, C::MoveDown], "Move", 1),
            short(&[C::PageUp, C::PageDown], "Page", 3),
            short(&[C::First, C::Last], "Ends", 3),
            short(&[C::Close], "Close", 0),
            short(&[C::Quit], "Quit", 1),
        ],
        Context::Global => vec![
            short(&[C::Quit], "Quit", 0),
        ],
    };
    if !has_inspector_parent && context == Context::Inspector {
        items.retain(|item| !item.commands.contains(&C::Back));
    }
    items
}

fn short(commands: &[Command], description: &'static str, priority: u8) -> ShortHelpItem {
    ShortHelpItem {
        commands: commands.to_vec(),
        description,
        priority,
    }
}

fn render_short_help_item(
    context: Context,
    item: ShortHelpItem,
    keymap: &ResolvedKeymap,
) -> Option<RenderedShortHelpItem> {
    let labels = item
        .commands
        .into_iter()
        .filter_map(|command| keymap.keys_for_active(context, command).first().copied())
        .map(|key| format_key(key, KeyLabelStyle::Compact))
        .collect::<Vec<_>>();
    if labels.is_empty() {
        return None;
    }

    Some(RenderedShortHelpItem {
        keys: labels.join("/"),
        description: item.description,
        priority: item.priority,
    })
}

fn footer_width(items: &[RenderedShortHelpItem]) -> usize {
    if items.is_empty() {
        return 0;
    }
    items.iter().map(footer_item_width).sum::<usize>() + (items.len() - 1) * 2 + 2
}

fn footer_item_width(item: &RenderedShortHelpItem) -> usize {
    Line::from(format!("{} {}", item.keys, item.description)).width()
}

fn footer_line(items: &[RenderedShortHelpItem], color_theme: &ColorTheme) -> Line<'static> {
    if items.is_empty() {
        return Line::default();
    }

    let mut spans = vec![Span::raw(" ")];
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            item.keys.clone(),
            Style::new().fg(color_theme.key),
        ));
        spans.push(Span::styled(
            format!(" {}", item.description),
            Style::new().fg(color_theme.muted),
        ));
    }
    spans.push(Span::raw(" "));
    Line::from(spans)
}

pub fn context_label(context: Context) -> &'static str {
    match context {
        Context::Global => "Global",
        Context::Inspector => "Inspector",
        Context::Property => "Property",
        Context::Search => "Search",
        Context::Bookmarks => "Bookmarks",
        Context::BookmarksFilter => "Filter Bookmarks",
        Context::Sequence => "Sequence",
        Context::Normalization => "Normalization",
        Context::NormalizationResult => "Normalization Result",
        Context::CopyDialog => "Copy Dialog",
        Context::MappingDialog => "Follow Mapping",
        Context::BrowsePlane => "Browse Planes",
        Context::BrowseRange => "Browse Ranges",
        Context::BrowseBlock => "Browse Blocks",
        Context::BrowseBlockFilter => "Filter Blocks",
        Context::BrowseCodePoints => "Browse Code Points",
        Context::Help => "Help",
    }
}

fn content_area(area: Rect) -> Rect {
    workspace::primary_canvas(area)
}

fn help_sections(area: Rect) -> HelpSections {
    let [about_label, about, _gap, keybindings_label, help] = Layout::vertical([
        Constraint::Length(SECTION_LABEL_HEIGHT),
        Constraint::Length(ABOUT_HEIGHT),
        Constraint::Length(SECTION_GAP_HEIGHT),
        Constraint::Length(SECTION_LABEL_HEIGHT),
        Constraint::Min(0),
    ])
    .areas(content_area(area));

    HelpSections {
        about_label,
        about: indent_body(about),
        keybindings_label,
        help: indent_body(help),
    }
}

fn indent_body(area: Rect) -> Rect {
    Rect::new(
        area.x.saturating_add(1),
        area.y,
        area.width.saturating_sub(1),
        area.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures, keybindings::OptionalKeybindings, ui::layout::MINIMUM_SIZE};

    #[test]
    fn cargo_metadata_is_complete_and_fits_the_minimum_width() {
        let text = about_document(CARGO_PACKAGE, Style::new(), Style::new());
        let (width, height) = MINIMUM_SIZE;
        let shell = layout::calculate(Rect::new(0, 0, width, height)).unwrap();
        let content = help_sections(shell.main).about;

        assert!(
            [
                CARGO_PACKAGE.name,
                CARGO_PACKAGE.description,
                CARGO_PACKAGE.version,
                CARGO_PACKAGE.repository,
            ]
            .into_iter()
            .all(|value| !value.is_empty())
        );
        assert_eq!(usize::from(content.height), text.lines.len());
        assert!(
            text.lines
                .iter()
                .all(|line| line.width() <= usize::from(content.width))
        );
    }

    #[test]
    fn viewport_metrics_exclude_the_fixed_about_area() {
        let state = fixtures::startup();
        let keymap = ResolvedKeymap::default();
        let (width, height) = MINIMUM_SIZE;

        let metrics = viewport_metrics(Rect::new(0, 0, width, height), &state, &keymap);

        assert_eq!(metrics.viewport_height, 4);
        assert!(metrics.document_height > metrics.viewport_height);
    }

    #[test]
    fn footer_prunes_lower_priority_items_to_fit() {
        let keymap = ResolvedKeymap::default();
        let theme = ColorTheme::default();
        let wide = footer_text(footer(
            Context::Inspector,
            &AppState::default(),
            140,
            &keymap,
            &theme,
        ));
        let narrow = footer_text(footer(
            Context::Inspector,
            &AppState::default(),
            60,
            &keymap,
            &theme,
        ));

        assert!(Line::from(wide.as_str()).width() <= 140);
        assert!(Line::from(narrow.as_str()).width() <= 60);
        assert!(wide.contains("C-u/C-d Page"));
        assert!(!narrow.contains("C-u/C-d Page"));
        assert!(wide.contains("Explain"));
        assert!(!narrow.contains("Explain"));
        assert!(narrow.contains("y Copy"));
        assert!(narrow.contains("q Quit"));
        assert!(narrow.contains("F1 Help"));
    }

    #[test]
    fn inspector_footer_offers_available_actions_with_their_configured_keys() {
        use crate::{
            app::{Action, CodePointMove, update},
            inspector::{InspectorFieldId, InspectorMove},
            unicode::CodePoint,
        };

        let mut state = AppState::with_selected(CodePoint::new(0x2fdf).unwrap());
        let metrics = crate::ui::inspector::viewport_metrics(Rect::new(0, 0, 60, 16), &state);
        update(
            &mut state,
            Action::ResizeInspectorViewport {
                viewport_height: metrics.viewport_height,
                document_height: metrics.document_height,
                field_ranges: metrics.field_ranges,
                groups: metrics.groups,
            },
        );
        while state.inspector_field().unwrap().id() != InspectorFieldId::Block {
            update(&mut state, Action::MoveInspector(InspectorMove::NextField));
        }
        let custom: OptionalKeybindings = toml::from_str(
            r#"
                [inspector]
                activate = ['f2']
            "#,
        )
        .unwrap();
        let disabled: OptionalKeybindings = toml::from_str(
            r#"
                [inspector]
                activate = []
            "#,
        )
        .unwrap();
        for (keymap, key) in [
            (ResolvedKeymap::default(), Some("Enter")),
            (
                ResolvedKeymap::with_config(custom.into()).unwrap(),
                Some("F2"),
            ),
            (ResolvedKeymap::with_config(disabled.into()).unwrap(), None),
        ] {
            for width in [60, 100, 140] {
                let text = footer_text(footer(
                    Context::Inspector,
                    &state,
                    width,
                    &keymap,
                    &ColorTheme::default(),
                ));
                assert!(Line::from(text.as_str()).width() <= usize::from(width));
                if width == 140 {
                    assert_eq!(text.contains("Browse block"), key.is_some());
                }
                if text.contains("Browse block") {
                    assert!(text.contains(&format!("{} Browse block", key.unwrap())));
                    assert!(text.find("Field").unwrap() < text.find("Browse block").unwrap());
                }
                if width == 60 {
                    assert!(!text.contains("Browse block"));
                    assert!(text.contains("Point"));
                    assert!(text.contains("Field"));
                }
            }
        }

        update(&mut state, Action::MoveCodePoint(CodePointMove::Next));
        assert_eq!(state.selected().value(), 0x2fe0);
        assert_eq!(
            state.inspector_field().unwrap().id(),
            InspectorFieldId::Block
        );
        for state in [state, AppState::default()] {
            let text = footer_text(footer(
                Context::Inspector,
                &state,
                140,
                &ResolvedKeymap::default(),
                &ColorTheme::default(),
            ));
            assert!(!text.contains("Browse block"));
            assert!(!text.contains("Enter"));
        }
    }

    #[test]
    fn full_help_resolves_context_and_global_keys() {
        let text = document(
            Context::Inspector,
            false,
            &ResolvedKeymap::default(),
            Style::new(),
            Style::new(),
            80,
        );
        let rendered = text
            .lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("q  Esc  Ctrl-c"));
        assert!(rendered.contains("h  Left"));
        assert!(rendered.contains("F1"));
    }

    #[test]
    fn search_help_uses_search_commands() {
        let commands = help_items(Context::Search, false)
            .into_iter()
            .map(|item| item.command)
            .collect::<Vec<_>>();

        assert!(commands.contains(&Command::PreviousResult));
        assert!(commands.contains(&Command::NextResult));
        assert!(commands.contains(&Command::InspectResult));
        assert!(!commands.contains(&Command::BrowseCodePoints));
    }

    #[test]
    fn inspector_help_only_offers_back_when_a_sequence_or_bookmark_parent_exists() {
        let mut sequence = AppState::with_sequence("AB".to_owned());
        crate::app::update(&mut sequence, crate::app::Action::InspectSequenceCodePoint);
        let mut bookmark = AppState::default();
        bookmark.set_bookmarks(vec![crate::bookmarks::Bookmark::new(
            bookmark.selected(),
            jiff::Timestamp::UNIX_EPOCH,
        )]);
        crate::app::update(&mut bookmark, crate::app::Action::OpenBookmarks);
        crate::app::update(&mut bookmark, crate::app::Action::InspectBookmark);
        for (state, expected) in [
            (AppState::default(), false),
            (sequence, true),
            (bookmark, true),
        ] {
            let has_parent = state.has_inspector_parent();
            assert_eq!(
                help_items(Context::Inspector, has_parent)
                    .iter()
                    .any(|item| item.command == Command::Back),
                expected
            );
            assert_eq!(
                short_help_items(Context::Inspector, has_parent)
                    .iter()
                    .any(|item| item.commands.contains(&Command::Back)),
                expected
            );
        }
    }

    #[test]
    fn help_uses_configured_keys_and_omits_disabled_commands() {
        let config: OptionalKeybindings = toml::from_str(
            r#"
                [inspector]
                next_code_point = ["n"]
                search = []
            "#,
        )
        .unwrap();
        let keymap = ResolvedKeymap::with_config(config.into()).unwrap();
        let footer = footer(
            Context::Inspector,
            &AppState::default(),
            140,
            &keymap,
            &ColorTheme::default(),
        );
        let help = document(
            Context::Inspector,
            false,
            &keymap,
            Style::new(),
            Style::new(),
            80,
        );
        let footer_keys = footer
            .left
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();
        let help_keys = help
            .lines
            .iter()
            .filter_map(|line| line.spans.first())
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert!(footer_keys.contains(&"h/n"));
        assert!(!footer_keys.contains(&"/"));
        assert!(help_keys.contains(&"n"));
        assert!(!help_keys.contains(&"l"));
        assert!(!help_keys.contains(&"/"));
    }

    fn footer_text(footer: FooterContent) -> String {
        format!("{}{}", footer.left, footer.right)
    }
}
