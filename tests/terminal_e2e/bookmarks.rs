use std::fs;

use termlens::{Key, Screen};

use crate::support::{
    TestFiles, footer_contains, help_for, inspector_subject, quit, resize_and_wait,
    selected_list_item, spawn, view_is,
};

fn bookmarks_summary(screen: &Screen, summary: &str) -> bool {
    view_is(screen, "Bookmarks") && screen.row_text(2).contains(summary)
}

fn bookmark_selected(screen: &Screen, code_point: &str) -> bool {
    view_is(screen, "Bookmarks") && selected_list_item(screen, code_point)
}

fn filter_editing(screen: &Screen, query: &str) -> bool {
    view_is(screen, "Bookmarks") && screen.row_text(2).contains(&format!("Filter  {query}|"))
}

fn filter_applied(screen: &Screen) -> bool {
    bookmarks_summary(screen, "Filter:")
}

#[test]
fn bookmarks_persist_and_show_configured_dates_and_restore_the_source_inspector()
-> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
            [ui]
            bookmark_date_format = '%d/%m/%Y %H:%M:%S %Z'
        "#,
    )?;
    let bookmarks = files.write_bookmarks(
        r#"
            [[bookmarks]]
            code_point = 'U+2192'
            added_at = '2020-01-02T03:04:05Z'
        "#,
    )?;
    let launch = || spawn(files.command_with_data().env("TZ", "Asia/Tokyo"));
    let mut terminal = launch()?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("U+0041 · * Bookmarked")
            && footer_contains(screen, &["Bookmarked U+0041"])
    })?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks") && bookmark_selected(screen, "U+0041")
    })?;
    terminal.send(Key::Char('j'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks")
            && bookmark_selected(screen, "U+2192")
            && screen.contains("02/01/2020 12:04:05 JST")
    })?;
    terminal.send(Key::Char('s'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "Oldest first")
            && bookmarks_summary(screen, "2 bookmarks")
            && bookmark_selected(screen, "U+2192")
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| help_for(screen, "Bookmarks"))?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks")
            && bookmark_selected(screen, "U+2192")
            && bookmarks_summary(screen, "Oldest first")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        view_is(screen, "Bookmarks / Inspector") && screen.contains("RIGHTWARDS ARROW")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks")
            && bookmark_selected(screen, "U+2192")
            && bookmarks_summary(screen, "Oldest first")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        footer_contains(screen, &["Esc Close"]) && screen.contains("02/01/2020 12:04:05 JST")
    })?;
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        footer_contains(screen, &["Removed bookmark U+2192"])
            && bookmarks_summary(screen, "1 bookmark")
            && bookmark_selected(screen, "U+0041")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        view_is(screen, "Inspector")
            && screen.row_text(2).contains("U+0041 · * Bookmarked")
            && !footer_contains(screen, &["Esc Close"])
    })?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "1 bookmark")
            && bookmark_selected(screen, "U+0041")
            && bookmarks_summary(screen, "Oldest first")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        view_is(screen, "Inspector") && !footer_contains(screen, &["Esc Close"])
    })?;
    quit(&mut terminal)?;

    let mut restored = launch()?;
    restored.wait_until(|screen| screen.row_text(2).contains("U+0041 · * Bookmarked"))?;
    restored.send(Key::Char('M'))?;
    restored.wait_until(|screen| {
        bookmarks_summary(screen, "1 bookmark")
            && bookmark_selected(screen, "U+0041")
            && bookmarks_summary(screen, "Newest first")
    })?;
    restored.send(Key::Char('m'))?;
    restored.wait_until(|screen| {
        view_is(screen, "Bookmarks")
            && screen.contains("No bookmarks yet")
            && screen.contains("Removed bookmark U+0041")
    })?;
    restored.send(Key::Enter)?;
    restored.wait_until(|screen| bookmarks_summary(screen, "0 bookmarks"))?;
    restored.send(Key::Esc)?;
    restored.wait_until(|screen| {
        view_is(screen, "Inspector")
            && screen.contains("Identity")
            && !screen.row_text(2).contains("Bookmarked")
    })?;
    quit(&mut restored)?;
    let file: toml::Value = toml::from_str(&fs::read_to_string(&bookmarks)?).unwrap();
    assert!(file["bookmarks"].as_array().unwrap().is_empty());
    Ok(())
}

#[test]
fn bookmark_filter_connects_editing_inspection_sorting_and_removal() -> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
            [ui.input_cursor]
            text = '|'
        "#,
    )?;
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
    let path = files.write_bookmarks(original)?;
    let mut terminal = spawn(files.command_with_data())?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "3 bookmarks") && bookmark_selected(screen, "U+0041")
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| filter_editing(screen, ""))?;
    terminal.send_str("LaTiN")?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "LaTiN") && screen.row_text(4).contains("2 / 3 bookmarks")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        filter_editing(screen, "LaTiN")
            && !screen.contains("│")
            && footer_contains(screen, &["Clear"])
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "Filter: LaTiN")
            && bookmarks_summary(screen, "2 / 3 bookmarks")
            && bookmark_selected(screen, "U+0041")
            && screen.contains("Added at")
    })?;
    terminal.send(Key::Char('s'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "Oldest first") && bookmark_selected(screen, "U+0041")
    })?;
    terminal.send(Key::Down)?;
    terminal.wait_until(|screen| bookmark_selected(screen, "U+0042"))?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        view_is(screen, "Bookmarks / Inspector") && screen.contains("LATIN CAPITAL LETTER B")
    })?;
    terminal.send(Key::Backspace)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "Filter: LaTiN")
            && bookmarks_summary(screen, "Oldest first")
            && bookmark_selected(screen, "U+0042")
    })?;
    assert_eq!(fs::read_to_string(&path)?, original);
    terminal.send(Key::Char('m'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "1 / 2 bookmarks")
            && bookmark_selected(screen, "U+0041")
            && footer_contains(screen, &["Removed bookmark U+0042"])
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| filter_editing(screen, "LaTiN"))?;
    terminal.send(Key::Ctrl('u'))?;
    terminal.send_str("u+2192")?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "u+2192") && screen.row_text(4).contains("1 / 2 bookmarks")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| filter_applied(screen) && bookmark_selected(screen, "U+2192"))?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| filter_editing(screen, "u+2192"))?;
    terminal.send_str("x")?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "u+2192x") && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks")
            && !screen.row_text(2).contains("Filter")
            && bookmark_selected(screen, "U+2192")
    })?;
    terminal.send(Key::Char('/'))?;
    terminal.wait_until(|screen| filter_editing(screen, ""))?;
    terminal.send_str("no matches")?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "no matches") && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Enter)?;
    terminal.wait_until(|screen| {
        filter_applied(screen)
            && bookmarks_summary(screen, "0 / 2 bookmarks")
            && screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "2 bookmarks")
            && bookmark_selected(screen, "U+2192")
            && !screen.contains("No matching bookmarks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| inspector_subject(screen, "U+0041"))?;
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
    let files = TestFiles::new(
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
    let path = files.write_bookmarks(source)?;
    let mut terminal = spawn(files.command_with_data())?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    terminal.send(Key::Char('M'))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "3 bookmarks")
            && bookmark_selected(screen, "U+0041")
            && bookmarks_summary(screen, "Newest first")
            && footer_contains(screen, &["o Sort"])
    })?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        help_for(screen, "Bookmarks") && screen.contains("Switch sort order")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "Newest first") && footer_contains(screen, &["o Sort"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| filter_editing(screen, ""))?;
    terminal.send_str("letter a")?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "letter a") && screen.row_text(4).contains("1 / 3 bookmarks")
    })?;
    // The default apply key is inactive after remapping it.
    terminal.send(Key::Enter)?;
    terminal.send(Key::F(1))?;
    terminal.wait_until(|screen| {
        help_for(screen, "Filter Bookmarks") && screen.contains("F3") && screen.contains("F4")
    })?;
    terminal.send(Key::Esc)?;
    terminal.wait_until(|screen| {
        filter_editing(screen, "letter a") && footer_contains(screen, &["F3 Apply", "F4 Clear"])
    })?;
    terminal.send(Key::F(3))?;
    terminal.wait_until(|screen| {
        filter_applied(screen)
            && bookmarks_summary(screen, "1 / 3 bookmarks")
            && bookmark_selected(screen, "U+0041")
            && footer_contains(screen, &["F5 Clear"])
    })?;
    terminal.send(Key::F(5))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "3 bookmarks")
            && !filter_applied(screen)
            && footer_contains(screen, &["F5 Close"])
    })?;
    terminal.send(Key::Char('f'))?;
    terminal.wait_until(|screen| filter_editing(screen, ""))?;
    terminal.send_str("letter b")?;
    terminal.wait_until(|screen| filter_editing(screen, "letter b"))?;
    terminal.send(Key::F(4))?;
    terminal.wait_until(|screen| {
        bookmarks_summary(screen, "3 bookmarks")
            && bookmark_selected(screen, "U+0041")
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
            bookmarks_summary(screen, label) && screen.row_text(3).contains(first)
        })?;
        assert!(
            bookmarks_summary(&screen, "3 bookmarks") && bookmark_selected(&screen, "U+0041"),
            "{screen}"
        );
    }
    terminal.send(Key::F(5))?;
    terminal.wait_until(|screen| inspector_subject(screen, "U+0041"))?;
    quit(&mut terminal)?;
    assert_eq!(fs::read_to_string(&path)?, source);
    Ok(())
}

#[test]
fn invalid_bookmark_files_report_save_failure_without_changing_registration() -> termlens::Result<()>
{
    let files = TestFiles::new("")?;
    let invalid = "invalid bookmark file";
    let bookmarks = files.write_bookmarks(invalid)?;
    let mut terminal = spawn(files.command_with_data())?;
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
