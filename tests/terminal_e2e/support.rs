use std::{fs, io, path::PathBuf};

use tempfile::{TempDir, tempdir};
use termlens::{Color, Key, Screen, Terminal, TerminalBuilder};

pub fn command() -> TerminalBuilder {
    Terminal::builder().size(100, 30).env_clear()
}

pub fn spawn(command: TerminalBuilder) -> termlens::Result<Terminal> {
    command
        .args(["--graphics", "off"])
        .spawn(env!("CARGO_BIN_EXE_sauva"))
}

pub fn view_is(screen: &Screen, location: &str) -> bool {
    screen.row_text(0).trim() == format!("sauva / {location}")
}

pub fn help_for(screen: &Screen, context: &str) -> bool {
    let heading = format!("Keybindings · {context}");
    view_is(screen, "Help") && (0..screen.rows()).any(|row| screen.row_text(row).trim() == heading)
}

pub fn inspector_subject(screen: &Screen, code_point: &str) -> bool {
    screen.row_text(0).trim_end().ends_with(" / Inspector")
        && screen.row_text(2).contains(code_point)
}

pub fn inspector_property(screen: &Screen, code_point: &str, property: &str) -> bool {
    inspector_subject(screen, code_point) && selected_property(screen, property)
}

pub fn normalization_form(screen: &Screen, form: &str) -> bool {
    view_is(screen, "Sequence / Normalization") && screen.contains(&format!("{form} Result"))
}

pub struct TestFiles {
    directory: TempDir,
}

impl TestFiles {
    pub fn new(config: &str) -> io::Result<Self> {
        let directory = tempdir()?;
        fs::write(directory.path().join("config.toml"), config)?;
        Ok(Self { directory })
    }

    pub fn command(&self) -> TerminalBuilder {
        command().env(
            "SAUVA_CONFIG_FILE",
            self.directory.path().join("config.toml"),
        )
    }

    pub fn command_with_data(&self) -> TerminalBuilder {
        self.command().env("XDG_DATA_HOME", self.directory.path())
    }

    pub fn write_bookmarks(&self, contents: &str) -> io::Result<PathBuf> {
        let data = self.directory.path().join("sauva");
        fs::create_dir_all(&data)?;
        let path = data.join("bookmarks.toml");
        fs::write(&path, contents)?;
        Ok(path)
    }
}

pub fn selected_property(screen: &Screen, label: &str) -> bool {
    (0..screen.rows()).any(|row| {
        screen.row_text(row).trim_start().starts_with(label)
            && screen.cell(row, 3).unwrap().style().bg == Color::Indexed(6)
    })
}

pub fn selected_list_item(screen: &Screen, code_point: &str) -> bool {
    (3..screen.rows()).any(|row| {
        screen
            .row_text(row)
            .split('│')
            .next()
            .unwrap()
            .contains(code_point)
            && screen.cell(row, 3).unwrap().style().bg == Color::Indexed(6)
    })
}

pub fn selected_sequence_point(screen: &Screen, position: usize, code_point: &str) -> bool {
    let result = (2..screen.rows()).find_map(|row| {
        let text = screen.row_text(row);
        ["NFC Result", "NFD Result", "NFKC Result", "NFKD Result"]
            .into_iter()
            .find_map(|title| text.find(title).map(|column| (row, column)))
    });
    let (heading, left) = result.unwrap_or((2, 0));
    let needle = format!("{position}  {code_point}");
    (heading + 1..screen.rows() - 1).any(|row| {
        let text = screen.row_text(row);
        text.match_indices(&needle).any(|(offset, _)| {
            let column = text[..offset].chars().count();
            column >= left
                && text[..offset]
                    .chars()
                    .next_back()
                    .is_none_or(char::is_whitespace)
                && screen.cell(row, column as u16).unwrap().style().bg == Color::Indexed(6)
        })
    })
}

pub fn selected_mapping_point(screen: &Screen, position: usize, code_point: &str) -> bool {
    let needle = format!("{position}  {code_point}");
    (2..screen.rows() - 1).any(|row| {
        let text = screen.row_text(row);
        text.match_indices(&needle).any(|(offset, _)| {
            let column = text[..offset].chars().count();
            text[..offset]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
                && screen.cell(row, column as u16).unwrap().style().bg == Color::Indexed(6)
        })
    })
}

pub fn footer_contains(screen: &Screen, texts: &[&str]) -> bool {
    let footer = screen.row_text(screen.rows() - 1);
    texts.iter().all(|text| footer.contains(text))
}

pub fn press_and_wait(
    terminal: &mut Terminal,
    key: Key,
    ready: impl FnMut(&Screen) -> bool,
) -> termlens::Result<()> {
    terminal.send(key)?;
    terminal.wait_until(ready)
}

pub fn type_and_wait(
    terminal: &mut Terminal,
    text: &str,
    ready: impl FnMut(&Screen) -> bool,
) -> termlens::Result<()> {
    terminal.send_str(text)?;
    terminal.wait_until(ready)
}

// Open normalization for the first time from Sequence using the default keybindings.
pub fn open_nfkc_comparison(terminal: &mut Terminal) -> termlens::Result<()> {
    press_and_wait(terminal, Key::Char('n'), |screen| {
        normalization_form(screen, "NFC")
    })?;
    terminal.send(Key::Down)?;
    press_and_wait(terminal, Key::Down, |screen| {
        normalization_form(screen, "NFKC")
    })
}

pub fn open_nfkc_result(terminal: &mut Terminal, first_code_point: &str) -> termlens::Result<()> {
    open_nfkc_comparison(terminal)?;
    press_and_wait(terminal, Key::Enter, |screen| {
        view_is(screen, "Sequence / NFKC Result")
            && selected_sequence_point(screen, 1, first_code_point)
    })
}

pub fn resize_and_wait(
    terminal: &mut Terminal,
    columns: u16,
    rows: u16,
    mut ready: impl FnMut(&Screen) -> bool,
) -> termlens::Result<Screen> {
    // The grid resizes before the app repaints, so ready must identify the new layout.
    terminal.resize(columns, rows)?;
    terminal.snapshot_after(|screen| screen.size() == (columns, rows) && ready(screen))
}

pub fn quit(terminal: &mut Terminal) -> termlens::Result<()> {
    terminal.send(Key::Char('q'))?;
    let status = terminal.wait_exit()?;
    assert!(status.success(), "exit status: {status}");
    Ok(())
}
