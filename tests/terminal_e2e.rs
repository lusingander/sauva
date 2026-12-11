use std::fs;

use rstest::rstest;
use tempfile::tempdir;
use termlens::{Color, Key, Screen, Terminal};

fn spawn(graphics: &str) -> termlens::Result<Terminal> {
    termlens::bin!("sauva", size(100, 30), args(["--graphics", graphics]))
}

fn selected_property(screen: &Screen, label: &str) -> bool {
    (0..screen.rows()).any(|row| {
        screen.row_text(row).trim_start().starts_with(label)
            && screen.cell(row, 3).unwrap().style().bg == Color::Indexed(6)
    })
}

fn selected_list_item(screen: &Screen, code_point: &str) -> bool {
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

fn selected_sequence_point(screen: &Screen, position: usize, code_point: &str) -> bool {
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

fn selected_mapping_point(screen: &Screen, position: usize, code_point: &str) -> bool {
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

fn footer_contains(screen: &Screen, texts: &[&str]) -> bool {
    let footer = screen.row_text(screen.rows() - 1);
    texts.iter().all(|text| footer.contains(text))
}

fn resize_and_wait(
    terminal: &mut Terminal,
    columns: u16,
    rows: u16,
    mut ready: impl FnMut(&Screen) -> bool,
) -> termlens::Result<Screen> {
    // The grid resizes before the app repaints, so ready must identify the new layout.
    terminal.resize(columns, rows)?;
    terminal.snapshot_after(|screen| screen.size() == (columns, rows) && ready(screen))
}

fn quit(terminal: &mut Terminal) -> termlens::Result<()> {
    terminal.send(Key::Char('q'))?;
    let status = terminal.wait_exit()?;
    assert!(status.success(), "exit status: {status}");
    Ok(())
}

#[test]
fn follows_a_single_case_mapping_and_returns_to_the_source_inspector() -> termlens::Result<()> {
    let mut terminal = termlens::bin!("sauva", size(100, 30), args(["é", "--graphics", "off"]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+00E9"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_property(screen, "General Category"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_property(screen, "Uppercase Mapping"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+00C9")
            && selected_property(screen, "Character")
            && !screen.contains("┌ Uppercase Mapping ")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+00E9") && selected_property(screen, "Uppercase Mapping")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn chooses_a_mapping_component_after_help_resizing_and_cancellation() -> termlens::Result<()> {
    let mut terminal = termlens::bin!("sauva", size(100, 30), args(["é", "--graphics", "off"]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+00E9"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_property(screen, "Unicode Version"))?;
    terminal.send(Key::Up)?;
    terminal.wait_until(|screen| selected_property(screen, "Decomposition"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 1, "U+0065")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0301"))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains("Keybindings · Follow Mapping"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 2, "U+0301")
            && !screen.contains("Keybindings")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(6).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 2, "U+0301")
            && footer_contains(screen, &["Enter Inspect", "Esc Cancel"])
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+00E9")
            && selected_property(screen, "Decomposition")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ") && selected_mapping_point(screen, 1, "U+0065")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0301"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+0301")
            && selected_property(screen, "Character")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.snapshot_after(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+00E9")
            && selected_property(screen, "Decomposition")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn follows_long_mappings_with_custom_dialog_bindings() -> termlens::Result<()> {
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(
        &config,
        r#"
            [keybindings.inspector]
            activate = ['f2']

            [keybindings.mapping_dialog]
            move_down = ['n']
            activate = ['f3']
            close = ['f4']
        "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &config),
        args(["U+FDFA", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+FDFA"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_property(screen, "Unicode Version"))?;
    terminal.send(Key::Up)?;
    terminal.wait_until(|screen| selected_property(screen, "Decomposition"))?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ")
            && selected_mapping_point(screen, 1, "U+0635")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    terminal.send(Key::Char('n'))?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 2, "U+0644"))?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_mapping_point(screen, 18, "U+0645"))?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(4).contains("┌ Decomposition ")
            && selected_mapping_point(screen, 18, "U+0645")
            && footer_contains(screen, &["F3 Inspect", "F4 Cancel"])
    })?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+0645")
            && selected_property(screen, "Character")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+FDFA") && selected_property(screen, "Decomposition")
    })?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("┌ Decomposition ") && selected_mapping_point(screen, 1, "U+0635")
    })?;
    terminal.send(Key::F(4))?;
    terminal.wait_until(|screen| {
        !screen.contains("┌ Decomposition ")
            && screen.row_text(2).contains("U+FDFA")
            && selected_property(screen, "Decomposition")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn property_page_keeps_reading_position_and_restores_the_source_inspector() -> termlens::Result<()>
{
    let mut terminal = termlens::bin!("sauva", size(100, 30), args(["éß", "--graphics", "off"]))?;
    terminal.wait_until(|screen| screen.row_text(0).contains("Sequence"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| screen.row_text(0).contains("Inspector"))?;
    terminal.send(Key::Char('a'))?;
    for _ in 0..6 {
        terminal.send(Key::Char('j'))?;
    }
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("All") && selected_property(screen, "General Category")
    })?;
    terminal.send(Key::Char('e'))?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("sauva / Property")
            && screen.row_text(2).contains("General Category · U+00E9")
    })?;
    let minimum = resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(2).contains("General Category · U+00E9")
            && screen.contains("Current value")
            && footer_contains(screen, &["Esc Back", "F1 Help"])
    })?;
    insta::assert_snapshot!("property_page_minimum", minimum.with_styles());
    terminal.send(Key::Char('G'))?;
    terminal
        .wait_until(|screen| screen.contains("Reference") && !screen.contains("Current value"))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains("Keybindings · Property"))?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.row_text(0).contains("sauva / Property")
            && screen.contains("Reference")
            && !screen.contains("Current value")
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.row_text(2).contains("General Category · U+00E9")
            && footer_contains(screen, &["Esc Back", "F1 Help"])
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector")
            && screen.row_text(2).contains("U+00E9")
            && screen.row_text(2).contains("All")
            && selected_property(screen, "General Category")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence") && screen.contains("2 code points")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[case("U+00DF", 13, "Uppercase Mapping", "U+0053 LATIN CAPITAL LETTER S")]
#[case("U+00BC", 18, "Numeric Value", "1/4")]
#[case("U+D800", 19, "UTF-8", "Not available")]
fn property_page_opens_new_and_unavailable_fields_with_custom_bindings(
    #[case] code_point: &str,
    #[case] index: usize,
    #[case] label: &str,
    #[case] value: &str,
) -> termlens::Result<()> {
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(
        &config,
        r#"
            [keybindings.inspector]
            explain_property = ['x']

            [keybindings.property]
            close = ['backspace']
            move_down = ['n']
        "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &config),
        args([code_point, "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.row_text(2).contains(code_point))?;
    terminal.send(Key::Char('a'))?;
    for _ in 0..index {
        terminal.send(Key::Char('j'))?;
    }
    terminal.send(Key::Char('e'))?;
    terminal.send(Key::Char('x'))?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("sauva / Property")
            && screen.row_text(2).contains(label)
            && screen.contains(value)
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Backspace") && screen.contains("Scroll down one line")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.row_text(0).contains("sauva / Property"))?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.row_text(2).contains(code_point)
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn bookmarks_persist_and_show_configured_dates_and_restore_the_source_inspector()
-> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        r#"
            [ui]
            bookmark_date_format = '%d/%m/%Y %H:%M:%S %Z'
        "#,
    )?;
    let data = directory.path().join("sauva");
    fs::create_dir(&data)?;
    fs::write(
        data.join("bookmarks.toml"),
        r#"
            [[bookmarks]]
            code_point = 'U+2192'
            added_at = '2020-01-02T03:04:05Z'
        "#,
    )?;
    let launch = || {
        termlens::bin!(
            "sauva",
            size(100, 30),
            env("SAUVA_CONFIG_FILE", &path),
            env("XDG_DATA_HOME", directory.path()),
            env("TZ", "Asia/Tokyo"),
            args(["--graphics", "off"])
        )
    };
    let mut terminal = launch()?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+0041 · * Bookmarked")
            && footer_contains(screen, &["Bookmarked U+0041"])
    })?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks") && selected_list_item(screen, "U+0041")
    })?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks")
            && selected_list_item(screen, "U+2192")
            && screen.contains("02/01/2020 12:04:05 JST")
    })?;
    terminal.send(Key::Char('s'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Oldest first")
            && screen.row_text(2).contains("2 bookmarks")
            && selected_list_item(screen, "U+2192")
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains("Keybindings · Bookmarks"))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks")
            && selected_list_item(screen, "U+2192")
            && screen.row_text(2).contains("Oldest first")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Bookmarks / Inspector") && screen.contains("RIGHTWARDS ARROW")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks")
            && selected_list_item(screen, "U+2192")
            && screen.row_text(2).contains("Oldest first")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        footer_contains(screen, &["Esc Close"]) && screen.contains("02/01/2020 12:04:05 JST")
    })?;
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        footer_contains(screen, &["Removed bookmark U+2192"])
            && screen.row_text(2).contains("1 bookmark")
            && selected_list_item(screen, "U+0041")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector")
            && screen.row_text(2).contains("U+0041 · * Bookmarked")
            && !footer_contains(screen, &["Esc Close"])
    })?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("1 bookmark")
            && selected_list_item(screen, "U+0041")
            && screen.row_text(2).contains("Oldest first")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && !footer_contains(screen, &["Esc Close"])
    })?;
    quit(&mut terminal)?;

    let mut restored = launch()?;
    restored.wait_until(|screen| screen.row_text(2).contains("U+0041 · * Bookmarked"))?;
    restored.send(Key::Char('M'))?;
    restored.wait_until(|screen| {
        screen.row_text(2).contains("1 bookmark")
            && selected_list_item(screen, "U+0041")
            && screen.row_text(2).contains("Newest first")
    })?;
    restored.send(Key::Char('m'))?;
    restored.wait_until(|screen| {
        screen.contains("No bookmarks yet") && screen.contains("Removed bookmark U+0041")
    })?;
    restored.send(Key::Enter)?;
    restored.wait_until(|screen| screen.row_text(2).contains("0 bookmarks"))?;
    restored.send(Key::Esc)?;
    restored.wait_until(|screen| {
        screen.contains("Identity") && !screen.row_text(2).contains("Bookmarked")
    })?;
    quit(&mut restored)?;
    let file: toml::Value =
        toml::from_str(&fs::read_to_string(data.join("bookmarks.toml"))?).unwrap();
    assert!(file["bookmarks"].as_array().unwrap().is_empty());
    Ok(())
}

#[test]
fn bookmark_filter_connects_editing_inspection_sorting_and_removal() -> termlens::Result<()> {
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(
        &config,
        r#"
            [ui.input_cursor]
            text = '|'
        "#,
    )?;
    let data = directory.path().join("sauva");
    fs::create_dir(&data)?;
    let path = data.join("bookmarks.toml");
    let original = r#"
        [[bookmarks]]
        code_point = 'U+0041'
        added_at = '2020-01-01T00:00:00Z'
        [[bookmarks]]
        code_point = 'U+0042'
        added_at = '2021-01-01T00:00:00Z'
        [[bookmarks]]
        code_point = 'U+2192'
        added_at = '2022-01-01T00:00:00Z'
    "#;
    fs::write(&path, original)?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &config),
        env("XDG_DATA_HOME", directory.path()),
        args(["--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("3 bookmarks") && selected_list_item(screen, "U+0041")
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("LaTiN")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  LaTiN|")
            && screen.row_text(4).contains("2 / 3 bookmarks")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(2).contains("Filter  LaTiN|")
            && !screen.contains("│")
            && footer_contains(screen, &["Clear"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: LaTiN")
            && screen.row_text(2).contains("2 / 3 bookmarks")
            && selected_list_item(screen, "U+0041")
            && screen.contains("Added at")
    })?;
    terminal.send(Key::Char('s'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Oldest first") && selected_list_item(screen, "U+0041")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_list_item(screen, "U+0042"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Bookmarks / Inspector")
            && screen.contains("LATIN CAPITAL LETTER B")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: LaTiN")
            && screen.row_text(2).contains("Oldest first")
            && selected_list_item(screen, "U+0042")
    })?;
    assert_eq!(fs::read_to_string(&path)?, original);
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("1 / 2 bookmarks")
            && selected_list_item(screen, "U+0041")
            && footer_contains(screen, &["Removed bookmark U+0042"])
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  LaTiN|"))?;
    terminal.send(Key::Ctrl('u'))?;
    terminal.send_str("u+2192")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  u+2192|")
            && screen.row_text(4).contains("1 / 2 bookmarks")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter:") && selected_list_item(screen, "U+2192")
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  u+2192|"))?;
    terminal.send_str("x")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  u+2192x|") && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks")
            && !screen.row_text(2).contains("Filter")
            && selected_list_item(screen, "U+2192")
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("no matches")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  no matches|")
            && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter:")
            && screen.row_text(2).contains("0 / 2 bookmarks")
            && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("2 bookmarks")
            && selected_list_item(screen, "U+2192")
            && !screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.row_text(2).contains("U+0041")
    })?;
    quit(&mut terminal)?;
    let file: toml::Value = toml::from_str(&fs::read_to_string(&path)?).unwrap();
    let remaining = file["bookmarks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["code_point"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(remaining, ["U+2192", "U+0041"]);
    Ok(())
}

#[test]
fn bookmark_custom_bindings_drive_sorting_and_filtering_without_writing_the_file()
-> termlens::Result<()> {
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(
        &config,
        r#"
            [ui.input_cursor]
            text = '|'
            [keybindings.bookmarks]
            switch_sort = ['o']
            filter = ['f']
            close = ['f5']
            [keybindings.bookmarks_filter]
            apply = ['f3']
            close = ['f4']
        "#,
    )?;
    let data = directory.path().join("sauva");
    fs::create_dir(&data)?;
    let path = data.join("bookmarks.toml");
    let source = r#"
        [[bookmarks]]
        code_point = 'U+0042'
        added_at = '2020-01-03T00:00:00Z'

        [[bookmarks]]
        code_point = 'U+0043'
        added_at = '2020-01-02T00:00:00Z'

        [[bookmarks]]
        code_point = 'U+0041'
        added_at = '2020-01-01T00:00:00Z'
    "#;
    fs::write(&path, source)?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &config),
        env("XDG_DATA_HOME", directory.path()),
        args(["--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("3 bookmarks")
            && selected_list_item(screen, "U+0041")
            && screen.row_text(2).contains("Newest first")
            && footer_contains(screen, &["o Sort"])
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Bookmarks") && screen.contains("Switch sort order")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Newest first") && footer_contains(screen, &["o Sort"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("letter a")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  letter a|")
            && screen.row_text(4).contains("1 / 3 bookmarks")
    })?;
    // The default apply key is inactive after remapping it.
    terminal.send(Key::Enter)?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Filter Bookmarks")
            && screen.contains("F3")
            && screen.contains("F4")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  letter a|")
            && footer_contains(screen, &["F3 Apply", "F4 Clear"])
    })?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter:")
            && screen.row_text(2).contains("1 / 3 bookmarks")
            && selected_list_item(screen, "U+0041")
            && footer_contains(screen, &["F5 Clear"])
    })?;
    terminal.send(Key::F(5))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("3 bookmarks")
            && !screen.row_text(2).contains("Filter:")
            && footer_contains(screen, &["F5 Close"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("letter b")?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  letter b|"))?;
    terminal.send(Key::F(4))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("3 bookmarks")
            && selected_list_item(screen, "U+0041")
            && footer_contains(screen, &["o Sort", "F5 Close"])
    })?;
    for (label, first) in [
        ("Oldest first", "U+0041"),
        ("Code point asc", "U+0041"),
        ("Code point desc", "U+0043"),
        ("Newest first", "U+0042"),
    ] {
        terminal.send(Key::Char('o'))?;
        let screen = terminal.snapshot_after(|screen| {
            screen.row_text(2).contains(label) && screen.row_text(3).contains(first)
        })?;
        assert!(
            screen.row_text(2).contains("3 bookmarks") && selected_list_item(&screen, "U+0041"),
            "{screen}"
        );
    }
    terminal.send(Key::F(5))?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.row_text(2).contains("U+0041")
    })?;
    quit(&mut terminal)?;
    assert_eq!(fs::read_to_string(&path)?, source);
    Ok(())
}

#[test]
fn invalid_bookmark_files_report_save_failure_without_changing_registration() -> termlens::Result<()>
{
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(&config, "")?;
    let data = directory.path().join("sauva");
    fs::create_dir(&data)?;
    let bookmarks = data.join("bookmarks.toml");
    let invalid = "invalid bookmark file";
    fs::write(&bookmarks, invalid)?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &config),
        env("XDG_DATA_HOME", directory.path()),
        args(["--graphics", "off"])
    )?;
    terminal.wait_until(|screen| footer_contains(screen, &["Failed to read bookmarks"]))?;
    terminal.send(Key::Char('m'))?;
    let screen =
        terminal.snapshot_after(|screen| footer_contains(screen, &["Failed to save bookmarks"]))?;
    assert!(!screen.row_text(2).contains("* Bookmarked"), "{screen}");
    assert!(screen.contains("LATIN CAPITAL LETTER A"), "{screen}");
    assert_eq!(fs::read_to_string(&bookmarks)?, invalid);
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn custom_keybindings_appear_in_help_and_drive_the_app() -> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        r#"
            [keybindings.global]
            help = ["f2"]

            [keybindings.inspector]
            quit = ["x"]
            toggle_properties = ["t"]
        "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &path),
        args(["--graphics", "off"])
    )?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('t'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("All"))?;

    terminal.send(Key::F(2))?;
    terminal.send(Key::Char('G'))?;
    let help = terminal.snapshot_after(|screen| {
        screen.contains("sauva / Help")
            && screen.contains("Keybindings · Inspector")
            && screen.contains("x  Ctrl-c                Quit")
            && screen.contains("F2                       Open or close help")
    })?;
    let help = help
        .mask_matching(env!("CARGO_PKG_REPOSITORY"), '▒')
        .mask_matching(env!("CARGO_PKG_DESCRIPTION"), '▒')
        .mask_matching(env!("CARGO_PKG_NAME"), '▒')
        .mask_matching(env!("CARGO_PKG_VERSION"), '▒');
    insta::assert_snapshot!(help.with_styles());
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("Identity")
            && screen.contains("LATIN CAPITAL LETTER A")
            && screen.row_text(2).contains("All")
    })?;
    terminal.send(Key::Char('t'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Relevant"))?;

    terminal.send(Key::Char('q'))?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("sauva / Help") && screen.contains("Keybindings · Inspector")
    })?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| screen.contains("Identity"))?;
    terminal.send(Key::Char('x'))?;
    let status = terminal.wait_exit()?;

    assert!(status.success(), "exit status: {status}");
    Ok(())
}

#[test]
fn starts_and_restores_the_terminal_on_quit() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    let screen = terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    assert!(screen.alternate_screen(), "{screen}");
    assert!(screen.contains("Graphics disabled"), "{screen}");

    quit(&mut terminal)?;
    assert!(!terminal.screen().alternate_screen());
    assert!(terminal.screen().cursor_visible());
    Ok(())
}

#[test]
fn inspector_follows_the_selected_property_across_code_point_changes() -> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        args(["U+0030", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.row_text(2).contains("U+0030"))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_property(screen, "Numeric Value"))?;
    terminal.send(Key::Char('l'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+0031") && selected_property(screen, "Numeric Value")
    })?;
    terminal.send(Key::Char('h'))?;
    terminal.send(Key::Char('h'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+002F") && selected_property(screen, "UTF-8")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn inspector_property_modes_show_optional_fields_and_preserve_the_selected_property()
-> termlens::Result<()> {
    let directory = tempdir()?;
    let config = directory.path().join("config.toml");
    fs::write(&config, "")?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 60),
        env("SAUVA_CONFIG_FILE", &config),
        env("XDG_DATA_HOME", directory.path()),
        args(["U+00C5", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+00C5") && screen.row_text(2).contains("Relevant")
    })?;

    terminal.send(Key::Char('a'))?;
    for _ in 0..3 {
        terminal.send(Key::Char('j'))?;
    }
    let all = terminal.snapshot_after(|screen| {
        screen.row_text(2).contains("All") && selected_property(screen, "Aliases")
    })?;
    insta::assert_snapshot!(all.with_styles());

    terminal.send(Key::Char('a'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Relevant")
            && selected_property(screen, "Plane")
            && !screen.contains("Aliases")
    })?;

    terminal.send(Key::Char('a'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("All") && selected_property(screen, "Plane")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn inspector_group_keys_show_section_headings_and_select_their_first_properties()
-> termlens::Result<()> {
    let mut terminal =
        termlens::bin!("sauva", size(60, 16), args(["U+D800", "--graphics", "off"]))?;
    terminal.wait_until(|screen| {
        screen.row_text(3).trim_start().starts_with("Identity")
            && screen.row_text(2).contains("Relevant")
    })?;
    terminal.send(Key::Char('a'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("All"))?;
    terminal.send(Key::Char('j'))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| {
        screen
            .row_text(3)
            .trim_start()
            .starts_with("Classification")
            && selected_property(screen, "General Category")
    })?;

    terminal.send(Key::Char('j'))?;
    terminal.send(Key::Char('['))?;
    terminal.wait_until(|screen| {
        screen.row_text(3).trim_start().starts_with("Identity")
            && selected_property(screen, "Character")
    })?;

    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| {
        screen.row_text(3).trim_start().starts_with("Encoding")
            && selected_property(screen, "UTF-8")
    })?;
    terminal.send(Key::Char('a'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Relevant"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn sequence_group_keys_skip_cluster_members_and_preserve_selection_across_inspection()
-> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        args(["A\u{0301}👩‍💻B", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 2, "U+0301"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector") && screen.row_text(2).contains(" · 3/6")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Char(']'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 6, "U+0042"))?;
    terminal.send(Key::Char('['))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+1F469"))?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 4, "U+200D"))?;
    terminal.send(Key::Char('['))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::F(1))?;
    terminal
        .wait_until(|screen| screen.contains("Select the first code point of the next grapheme"))?;
    terminal.send(Key::F(1))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn sequence_copy_dialog_preserves_source_and_candidate_across_help_and_resize()
-> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        args(["A\u{0301}👩‍💻B", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 2, "U+0301"))?;
    terminal.send(Key::Char('Y'))?;
    terminal.wait_until(|screen| screen.contains("Preview  ◌\u{0301}"))?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("Preview  A\u{0301}"))?;
    terminal.send(Key::Char('l'))?;
    terminal.wait_until(|screen| screen.contains(r#""A\u0301""#))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains("Keybindings · Copy Dialog"))?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.contains("Keybindings · Copy Dialog") && footer_contains(screen, &["F1 Close"])
    })?;
    terminal.send(Key::Esc)?;
    let screen = terminal.snapshot_after(|screen| screen.contains(r#"Preview  "A\u0301""#))?;
    insta::assert_snapshot!(screen.with_styles());

    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| screen.contains(r#"Preview  "A\u0301\uD83D"#))?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.contains(r#"Preview  "A\u0301\uD83D"#)
            && footer_contains(screen, &["Enter Copy", "F1 Help"])
    })?;
    terminal.send(Key::Esc)?;
    // The source header is also visible behind the dialog. Its footer confirms
    // that Esc was handled before the next character can form an Alt chord.
    terminal.wait_until(|screen| {
        selected_sequence_point(screen, 2, "U+0301") && footer_contains(screen, &["Y Copy..."])
    })?;
    terminal.send(Key::Char('Y'))?;
    terminal.wait_until(|screen| screen.contains("Preview  ◌\u{0301}"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        selected_sequence_point(screen, 2, "U+0301") && footer_contains(screen, &["Y Copy..."])
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalized_copy_dialog_uses_result_text_and_custom_bindings() -> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        r#"
            [keybindings.normalization_result]
            open_copy_dialog = ["C"]

            [keybindings.copy_dialog]
            move_down = ["l"]
            move_right = ["f"]
            activate = ["y"]
            close = ["x"]
        "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(60, 16),
        env("SAUVA_CONFIG_FILE", &path),
        args(["A\u{0301}ﬃ", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+00C1"))?;
    terminal.send(Key::Down)?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 2, "U+0066"))?;
    assert!(screen.contains("C Copy..."), "{screen}");
    terminal.send(Key::Char('C'))?;
    terminal.wait_until(|screen| screen.contains("Preview  f"))?;
    terminal.send(Key::Char('l'))?;
    terminal.send(Key::Char('l'))?;
    let screen = terminal.snapshot_after(|screen| screen.contains("Preview  Áffi"))?;
    assert!(screen.contains("y Copy"), "{screen}");
    assert!(screen.contains("x Cancel"), "{screen}");
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| screen.contains(r#""\u00C1ffi""#))?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.contains(r#""\u00C1ffi""#) && footer_contains(screen, &["y Copy", "F1 Help"])
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Copy Dialog")
            && screen.contains("Copy the selected target and format")
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| screen.contains(r#""\u00C1ffi""#))?;
    terminal.send(Key::Char('x'))?;
    terminal.wait_until(|screen| {
        selected_sequence_point(screen, 2, "U+0066") && footer_contains(screen, &["C Copy..."])
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[case::scalar("U+1F600", false)]
#[case::surrogate("U+D800", true)]
fn inspector_copy_dialog_uses_fixed_scope_and_available_formats(
    #[case] input: &str,
    #[case] surrogate: bool,
) -> termlens::Result<()> {
    let mut terminal = termlens::bin!("sauva", size(60, 16), args([input, "--graphics", "off"]))?;
    terminal
        .wait_until(|screen| screen.row_text(2).contains(input) && screen.contains("Properties"))?;
    terminal.send(Key::Char('Y'))?;
    let screen = terminal.snapshot_after(|screen| screen.contains("Target   Code Point"))?;
    assert!(!footer_contains(&screen, &["Target"]), "{screen}");
    if surrogate {
        assert!(screen.contains("Format   Code Point List"), "{screen}");
        assert!(!footer_contains(&screen, &["Format"]), "{screen}");
    } else {
        terminal.send(Key::Right)?;
        terminal.wait_until(|screen| screen.contains(r#""\uD83D\uDE00""#))?;
    }
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| footer_contains(screen, &["Y Copy..."]))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_comparison_opens_copy_formats_for_the_whole_selected_result()
-> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(60, 16),
        args(["A\u{301}ﬃ", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0041"))?;
    terminal.send(Key::Char('n'))?;
    terminal.wait_until(|screen| screen.contains("NFC Result"))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Char('Y'))?;
    let screen = terminal.snapshot_after(|screen| screen.contains("Target   Whole Text"))?;
    assert!(!footer_contains(&screen, &["Target"]), "{screen}");
    terminal.send(Key::Right)?;
    terminal.wait_until(|screen| screen.contains(r#""\u00C1ffi""#))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| footer_contains(screen, &["y Copy", "Y Copy..."]))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_group_keys_follow_result_clusters_and_update_the_original_highlight()
-> termlens::Result<()> {
    let mut terminal = termlens::bin!("sauva", size(100, 30), args(["ﬃ👩‍💻B", "--graphics", "off"]))?;
    terminal.wait_until(|screen| screen.contains("5 code points"))?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+0066"))?;
    for (position, code_point) in [(2, "U+0066"), (3, "U+0069")] {
        terminal.send(Key::Char(']'))?;
        let screen = terminal
            .snapshot_after(|screen| selected_sequence_point(screen, position, code_point))?;
        assert_eq!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    }
    terminal.send(Key::Char(']'))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 4, "U+1F469"))?;
    assert_ne!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    assert_eq!(screen.cell(4, 6).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 5, "U+200D"))?;
    terminal.send(Key::Char('['))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 3, "U+0069"))?;
    assert_eq!(screen.cell(3, 6).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Normalization Result")
            && screen.contains("Select the first code point of the next grapheme")
    })?;
    terminal.send(Key::F(1))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn starts_at_the_code_point_from_the_command_line() -> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        args(["U+2192", "--graphics", "off"])
    )?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("U+2192") && screen.contains("RIGHTWARDS ARROW")
    })?;

    assert!(screen.contains("Identity"), "{screen}");

    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[case(
    r#"printf 'U+2192' | "$SAUVA_BIN" - --graphics off"#,
    &["Identity", "U+2192", "RIGHTWARDS ARROW"]
)]
#[case(
    r#"printf '41' | "$SAUVA_BIN" --text - --graphics off"#,
    &["2 code points", "U+0034", "U+0031"]
)]
#[case(
    r#"printf 'A\nB\n' | "$SAUVA_BIN" - --graphics off"#,
    &["4 code points", "U+0041", "U+000A", "U+0042"]
)]
fn starts_from_piped_stdin_and_still_accepts_keys(
    #[case] command: &str,
    #[case] expected: &[&str],
) -> termlens::Result<()> {
    let mut terminal = Terminal::builder()
        .size(100, 30)
        .env_clear()
        .env("SAUVA_BIN", env!("CARGO_BIN_EXE_sauva"))
        .args(["-c", command])
        .spawn("/bin/sh")?;
    terminal.snapshot_after(|screen| expected.iter().all(|text| screen.contains(text)))?;

    quit(&mut terminal)?;
    assert!(!terminal.screen().alternate_screen());
    assert!(terminal.screen().cursor_visible());
    Ok(())
}

#[test]
fn inspects_a_text_sequence_and_preserves_its_position_across_search() -> termlens::Result<()> {
    let mut terminal = termlens::bin!("sauva", size(100, 30), args(["A→B", "--graphics", "off"]))?;
    terminal.snapshot_after(|screen| {
        screen.contains("3 code points")
            && screen.contains("U+0041")
            && screen.contains("U+2192")
            && screen.contains("U+0042")
    })?;

    terminal.send(Key::Down)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("Ω")?;
    terminal.wait_until(|screen| {
        screen.contains("U+03A9") && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+03A9")
            && screen.contains("GREEK CAPITAL LETTER OMEGA")
    })?;

    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| screen.contains("3 code points"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/3")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_comparison_highlights_changes_and_preserves_navigation() -> termlens::Result<()> {
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        args(["A\u{0301} ①👩‍💻", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("7 code points"))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Char('n'))?;
    terminal.wait_until(|screen| {
        screen.contains("NFC Result") && screen.contains("1 changed region")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| {
        screen.contains("NFD Result") && screen.contains("Same as Original")
    })?;
    terminal.send(Key::Down)?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("NFKC Result") && screen.contains("2 changed regions")
    })?;
    // vt100 measures emoji scalars separately, so this snapshot is for layout
    // and styles. TestBackend snapshots verify the complete ZWJ cluster.
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / NFKC Result") && screen.contains("6 code points")
    })?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFKC Result / Inspector")
            && screen.row_text(2).contains(" · 3/6")
            && screen.contains("DIGIT ONE")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+0031"))?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / Normalization") && screen.contains("NFKC Result")
    })?;
    terminal.send(Key::Enter)?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFKC Result / Inspector")
            && screen.row_text(2).contains(" · 3/6")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+0031"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("7 code points"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Sequence / Inspector")
            && screen.row_text(2).contains(" · 2/7")
            && screen.contains("COMBINING ACUTE ACCENT")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_fits_the_minimum_terminal_and_opens_single_point_results() -> termlens::Result<()>
{
    let mut terminal = termlens::bin!(
        "sauva",
        size(60, 16),
        answer_queries(false),
        args(["A\u{0301}", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("2 code points"))?;
    terminal.send(Key::Char('n'))?;
    let screen = terminal
        .snapshot_after(|screen| screen.contains("NFC Result") && screen.contains("U+00C1"))?;
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Sequence / NFC Result") && screen.contains("1 CP · 1 GC")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("NFC Result / Inspector")
            && screen.row_text(2).contains(" · 1/1")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 1, "U+00C1"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("2 code points"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_respects_custom_keys_colors_and_contextual_help() -> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        r#"
        [color.difference]
        fg = "white"
        bg = "magenta"
        [keybindings.global]
        help = ["f2"]
        [keybindings.sequence]
        normalize = ["a"]
        [keybindings.normalization]
        move_down = ["l"]
        activate = ["i"]
        [keybindings.normalization_result]
        back = ["b"]
    "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &path),
        args(["A\u{0301} ①", "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("4 code points"))?;
    terminal.send(Key::Char('a'))?;
    let screen = terminal.snapshot_after(|screen| screen.contains("NFC Result"))?;
    assert_eq!(screen.cell(3, 2).unwrap().style().bg, Color::Indexed(5));
    assert_eq!(screen.cell(3, 2).unwrap().style().fg, Color::Indexed(15));
    terminal.send(Key::Char('l'))?;
    terminal.wait_until(|screen| screen.contains("NFD Result"))?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Normalization")
            && screen.contains("Copy the exact normalized text")
    })?;
    terminal.send(Key::F(2))?;
    terminal.wait_until(|screen| screen.contains("NFD Result"))?;
    terminal.send(Key::Char('i'))?;
    terminal.wait_until(|screen| screen.contains("Sequence / NFD Result"))?;
    terminal.send(Key::Char('b'))?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn normalization_reference_scrolls_on_jumps_and_resizes_without_moving_the_original_selection()
-> termlens::Result<()> {
    let source = "ﬃ".repeat(50);
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 16),
        args([source.as_str(), "--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("50 code points"))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Char('n'))?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| screen.contains("NFKC Result"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| screen.contains("Sequence / NFKC Result"))?;
    terminal.send(Key::Char('G'))?;
    let screen =
        terminal.snapshot_after(|screen| selected_sequence_point(screen, 150, "U+0069"))?;
    assert_eq!(screen.cell(13, 7).unwrap().style().bg, Color::Indexed(6));
    let screen = resize_and_wait(&mut terminal, 60, 16, |screen| {
        // The compact counts appear only after the app redraws at this width.
        selected_sequence_point(screen, 150, "U+0069") && screen.contains("150 CP · 150 GC")
    })?;
    assert_eq!(screen.cell(13, 7).unwrap().style().bg, Color::Indexed(6));
    insta::assert_snapshot!(screen.with_styles());
    terminal.send(Key::Char('g'))?;
    let screen = terminal.snapshot_after(|screen| selected_sequence_point(screen, 1, "U+0066"))?;
    assert_eq!(screen.cell(3, 7).unwrap().style().bg, Color::Indexed(6));
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| screen.contains("Sequence / Normalization"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| selected_sequence_point(screen, 3, "U+FB03"))?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn searches_for_a_name_and_opens_the_result_in_the_inspector() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| {
        screen.contains("Search")
            && screen.contains("Search by name or alias, code point, or character")
    })?;
    terminal.send_str("rightwards arrow")?;
    terminal.wait_until(|screen| {
        screen.contains("rightwards arrow")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Identity")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn searches_for_a_name_alias_and_explains_the_match() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("latin capital letter gha")?;
    terminal.wait_until(|screen| {
        screen.contains("U+01A2")
            && screen.contains("LATIN CAPITAL LETTER GHA")
            && screen.contains("Matched Alias")
            && screen.contains("correction")
            && screen.contains("LATIN CAPITAL LETTER OI")
    })?;

    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Identity")
            && screen.contains("U+01A2")
            && screen.contains("LATIN CAPITAL LETTER OI")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn reopens_search_and_corrects_a_query_with_no_results() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("rightwards arrox")?;
    terminal.snapshot_after(|screen| {
        screen.contains("rightwards arrox") && screen.contains("No matching characters")
    })?;

    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity") && screen.contains("LATIN CAPITAL LETTER A")
    })?;
    terminal.send(Key::Char('/'))?;
    let reopened = terminal.snapshot_after(|screen| {
        screen.contains("Search")
            && screen.contains("rightwards arrox")
            && screen.contains("No matching characters")
    })?;
    insta::assert_snapshot!(reopened.with_styles());

    terminal.send(Key::Backspace)?;
    terminal.send(Key::Char('w'))?;
    terminal.snapshot_after(|screen| {
        screen.contains("rightwards arrow")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn keeps_the_search_result_selected_across_terminal_resizes() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("U+2192")?;
    terminal.snapshot_after(|screen| {
        screen.contains("Search")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    let minimum = resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.contains("Search")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
            && footer_contains(screen, &["Esc Close", "F1 Help"])
    })?;
    insta::assert_snapshot!(minimum.with_styles());

    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.contains("Selection")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
            && footer_contains(screen, &["Esc Close", "F1 Help"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn search_help_does_not_edit_the_query_or_lose_the_result() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("U+2192")?;
    terminal
        .wait_until(|screen| screen.contains("1 result") && screen.contains("RIGHTWARDS ARROW"))?;

    terminal.send(Key::F(1))?;
    terminal.snapshot_after(|screen| {
        screen.contains("sauva / Help")
            && screen.contains("Keybindings · Search")
            && screen.contains("Inspect the selected result")
    })?;
    terminal.send(Key::Char('x'))?;
    terminal.send(Key::F(1))?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("Search")
            && screen.contains("1 result")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;
    assert!(!screen.contains("U+2192x"), "{screen}");

    terminal.send(Key::Enter)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+2192")
            && screen.contains("RIGHTWARDS ARROW")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn browses_through_planes_and_ranges_to_inspect_a_code_point() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('p'))?;
    terminal.wait_until(|screen| {
        screen.contains("Browse / Planes") && screen.contains("Basic Multilingual Plane")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Browse / Ranges")
            && screen.contains("Plane 0")
            && screen.contains("U+0000–U+00FF")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.contains("Browse / Code Points") && screen.contains("Selection")
    })?;
    terminal.send(Key::Right)?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("Browse / Code Points") && screen.contains("U+0042")
    })?;
    insta::assert_snapshot!(screen.with_styles());

    terminal.send(Key::Enter)?;
    let inspector = terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+0042")
            && screen.contains("LATIN CAPITAL LETTER B")
    })?;
    insta::assert_snapshot!("inspector_after_browse_selection", inspector.with_styles());

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn filters_blocks_and_returns_through_help_resizes_and_code_points() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('b'))?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Browse / Blocks") && footer_contains(screen, &["/ Filter"])
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| footer_contains(screen, &["Enter Apply"]))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.contains("Filter:")
            && footer_contains(screen, &["/ Filter", "Esc Close"])
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| footer_contains(screen, &["Enter Apply"]))?;
    terminal.send_str("latinx")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("latinx") && screen.contains("No matching blocks")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: latinx")
            && screen.contains("No matching blocks")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  latinx") && footer_contains(screen, &["Enter Apply"])
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  latin")
            && !screen.row_text(2).contains("latinx")
            && !screen.contains("No matching blocks")
    })?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Ctrl('n'))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Filter Blocks")
            && screen.contains("Apply the filter")
            && !screen.contains("Select the next block")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  latin") && footer_contains(screen, &["Enter Apply"])
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.row_text(2).contains("Filter  latin")
            && !screen.contains("Selection")
            && footer_contains(screen, &["Enter Apply", "Esc Clear", "F1 Help"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: latin")
            && selected_list_item(screen, "Basic Latin")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| selected_list_item(screen, "Latin-1 Supplement"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Block Code Points · U+0080"))?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: latin")
            && selected_list_item(screen, "Latin-1 Supplement")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.contains("Selection")
            && screen.row_text(3).contains("Latin-1 Supplement")
            && footer_contains(screen, &["Esc Clear", "F1 Help"])
    })?;
    terminal.send(Key::Char('G'))?;
    terminal.wait_until(|screen| selected_list_item(screen, "Latin Extended-G"))?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && selected_list_item(screen, "Latin Extended-G")
            && screen.contains("01DF00–01DFFF  Latin Extended-G")
            && footer_contains(screen, &["/ Filter", "Esc Close"])
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.contains("LATIN CAPITAL LETTER A")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn block_filter_uses_custom_bindings_and_input_cursor_without_changing_search()
-> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        r#"
        [ui.input_cursor]
        text = '|'
        [keybindings.inspector]
        search = ['s']
        [keybindings.browse_block]
        filter = ['f']
        close = ['f5']
        [keybindings.browse_block_filter]
        apply = ['f3']
        close = ['f4']
    "#,
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &path),
        args(["--graphics", "off"])
    )?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('b'))?;
    terminal.wait_until(|screen| footer_contains(screen, &["f Filter", "F5 Close"]))?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("arrows")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  arrows|")
            && footer_contains(screen, &["F3 Apply", "F4 Clear"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        screen.contains("Keybindings · Filter Blocks")
            && screen.contains("Apply the filter")
            && screen.contains("F3")
            && screen.contains("F4")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  arrows|") && footer_contains(screen, &["F3 Apply"])
    })?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: arrows")
            && !screen.row_text(2).contains('|')
            && footer_contains(screen, &["f Filter", "F5 Clear"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  arrows|") && footer_contains(screen, &["F3 Apply"])
    })?;
    terminal.send_str("x")?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter  arrowsx|") && screen.contains("No matching blocks")
    })?;
    terminal.send(Key::F(4))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && selected_list_item(screen, "Arrows")
            && footer_contains(screen, &["F5 Close"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  |"))?;
    terminal.send_str("arrows")?;
    terminal.wait_until(|screen| screen.row_text(2).contains("Filter  arrows|"))?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("Filter: arrows") && footer_contains(screen, &["F5 Clear"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| screen.contains("Block Code Points"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.contains("LEFTWARDS ARROW")
    })?;
    terminal.send(Key::Char('b'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && footer_contains(screen, &["f Filter", "F5 Close"])
    })?;
    terminal.send(Key::F(5))?;
    terminal.wait_until(|screen| screen.row_text(0).contains("Inspector"))?;
    terminal.send(Key::Char('s'))?;
    terminal.wait_until(|screen| screen.contains("Search by name or alias"))?;
    terminal.send_str("U+2192")?;
    terminal.wait_until(|screen| screen.contains("RIGHTWARDS ARROW"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector") && screen.contains("RIGHTWARDS ARROW")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[rstest]
#[case(false, false)]
#[case(true, false)]
#[case(true, true)]
fn block_browsing_returns_through_its_list_and_inspects_the_selected_code_point(
    #[case] from_property: bool,
    #[case] custom_key: bool,
) -> termlens::Result<()> {
    let directory = tempdir()?;
    let path = directory.path().join("config.toml");
    fs::write(
        &path,
        if custom_key {
            r#"
                [keybindings.inspector]
                activate = ['f2']
            "#
        } else {
            ""
        },
    )?;
    let mut terminal = termlens::bin!(
        "sauva",
        size(100, 30),
        env("SAUVA_CONFIG_FILE", &path),
        args(["--graphics", "off"])
    )?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    if from_property {
        for _ in 0..4 {
            terminal.send(Key::Down)?;
        }
        terminal.wait_until(|screen| selected_property(screen, "Block"))?;
        terminal.send(Key::F(1))?;
        terminal.wait_until(|screen| {
            screen.contains("Keybindings · Inspector")
                && screen.contains("Perform the selected property's action")
                && screen.contains(if custom_key { "F2" } else { "Enter" })
        })?;
        terminal.send(Key::Esc)?;
        terminal.wait_until(|screen| {
            screen.row_text(0).contains("Inspector") && selected_property(screen, "Block")
        })?;
    }
    let open_block = |terminal: &mut Terminal| -> termlens::Result<()> {
        if from_property {
            terminal.send(if custom_key { Key::F(2) } else { Key::Enter })?;
        } else {
            terminal.send(Key::Char('b'))?;
            terminal.wait_until(|screen| {
                screen.contains("Browse / Blocks") && screen.contains("Basic Latin")
            })?;
            terminal.send(Key::Enter)?;
        }
        terminal.wait_until(|screen| screen.contains("Block Code Points"))?;
        Ok(())
    };
    open_block(&mut terminal)?;
    terminal.send(Key::Right)?;
    terminal.wait_until(|screen| screen.contains("U+0042"))?;

    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| screen.contains("Browse / Blocks"))?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+0041")
            && screen.contains("LATIN CAPITAL LETTER A")
            && (!from_property || selected_property(screen, "Block"))
    })?;

    open_block(&mut terminal)?;
    terminal.send(Key::Right)?;
    terminal.wait_until(|screen| screen.contains("U+0042"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        screen.row_text(0).contains("Inspector")
            && screen.contains("LATIN CAPITAL LETTER B")
            && (!from_property || selected_property(screen, "Block"))
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn cancels_direct_code_point_browsing_without_changing_the_inspector() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    terminal.send(Key::Char('c'))?;
    terminal.wait_until(|screen| screen.contains("Browse / Code Points"))?;
    terminal.send(Key::Right)?;
    terminal.wait_until(|screen| screen.contains("U+0042"))?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && screen.contains("U+0041")
            && screen.contains("LATIN CAPITAL LETTER A")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn redraws_across_the_minimum_terminal_size_boundary() -> termlens::Result<()> {
    let mut terminal = spawn("off")?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    resize_and_wait(&mut terminal, 59, 15, |screen| {
        screen.contains("Terminal too small")
    })?;

    resize_and_wait(&mut terminal, 60, 16, |screen| {
        screen.contains("LATIN CAPITAL LETTER A")
    })?;

    quit(&mut terminal)?;
    Ok(())
}

#[test]
#[cfg_attr(
    windows,
    ignore = "ConPTY does not preserve Kitty graphics transmissions"
)]
fn synchronizes_kitty_glyph_updates_across_copy_dialog_transitions() -> termlens::Result<()> {
    let mut terminal = spawn("force")?;
    let screen = terminal.snapshot_after(|screen| {
        screen.contains("Font") && screen.contains("Regular") && screen.graphics().kitty() == 1
    })?;

    assert_eq!(screen.graphics().kitty(), 1, "{screen}");
    assert!(screen.repaints() > 0, "{screen}");

    terminal.send(Key::Char('Y'))?;
    let dialog = terminal.snapshot_after(|screen| footer_contains(screen, &["Enter Copy"]))?;
    assert_eq!(dialog.repaints(), screen.repaints() + 1);
    assert_eq!(dialog.graphics().deletes(), 1);

    terminal.send(Key::Esc)?;
    let restored = terminal.snapshot_after(|screen| {
        screen.contains("Font")
            && footer_contains(screen, &["Y Copy..."])
            && screen.graphics().kitty() == 2
    })?;
    assert_eq!(restored.repaints(), dialog.repaints() + 1);

    quit(&mut terminal)?;
    assert_eq!(terminal.screen().graphics().deletes(), 2);
    Ok(())
}
