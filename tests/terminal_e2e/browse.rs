use rstest::rstest;
use termlens::{Key, Screen, Terminal};

use crate::support::{
    TestFiles, command, footer_contains, help_for, inspector_subject, press_and_wait, quit,
    resize_and_wait, selected_list_item, selected_property, spawn, type_and_wait, view_is,
};

fn browse_level(screen: &Screen, level: &str) -> bool {
    view_is(screen, &format!("Browse / {level}"))
}

fn block_selected(screen: &Screen, block: &str) -> bool {
    browse_level(screen, "Blocks") && selected_list_item(screen, block)
}

fn filter_editing(screen: &Screen, input: &str) -> bool {
    browse_level(screen, "Blocks") && screen.row_text(2).contains(&format!("Filter  {input}"))
}

fn filter_applied(screen: &Screen, query: &str) -> bool {
    browse_level(screen, "Blocks") && screen.row_text(2).contains(&format!("Filter: {query}"))
}

fn code_point_selected(screen: &Screen, code_point: &str) -> bool {
    browse_level(screen, "Code Points") && screen.row_text(2).contains(code_point)
}

fn block_code_points(screen: &Screen) -> bool {
    browse_level(screen, "Code Points") && screen.row_text(2).contains("Block Code Points")
}

#[test]
fn browses_through_planes_and_ranges_to_inspect_a_code_point() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('p'), |screen| {
        browse_level(screen, "Planes") && screen.contains("Basic Multilingual Plane")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        browse_level(screen, "Ranges")
            && screen.contains("Plane 0")
            && screen.contains("U+0000–U+00FF")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        browse_level(screen, "Code Points") && screen.contains("Selection")
    })?;
    terminal.send(Key::Right)?;
    let screen = terminal.snapshot_after(|screen| code_point_selected(screen, "U+0042"))?;
    insta::assert_snapshot!(screen.with_styles());

    terminal.send(Key::Enter)?;
    let inspector = terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && inspector_subject(screen, "U+0042")
            && screen.contains("LATIN CAPITAL LETTER B")
    })?;
    insta::assert_snapshot!("inspector_after_browse_selection", inspector.with_styles());

    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn filters_blocks_and_returns_through_help_resizes_and_code_points() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    press_and_wait(&mut terminal, Key::Char('b'), |screen| {
        browse_level(screen, "Blocks") && footer_contains(screen, &["/ Filter"])
    })?;
    press_and_wait(&mut terminal, Key::Char('/'), |screen| {
        footer_contains(screen, &["Enter Apply"])
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.contains("Filter:")
            && footer_contains(screen, &["/ Filter", "Esc Close"])
    })?;
    press_and_wait(&mut terminal, Key::Char('/'), |screen| {
        footer_contains(screen, &["Enter Apply"])
    })?;
    type_and_wait(&mut terminal, "latinx", |screen| {
        filter_editing(screen, "latinx") && screen.contains("No matching blocks")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        filter_applied(screen, "latinx")
            && screen.contains("No matching blocks")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    press_and_wait(&mut terminal, Key::Char('/'), |screen| {
        filter_editing(screen, "latinx") && footer_contains(screen, &["Enter Apply"])
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        filter_editing(screen, "latin")
            && !screen.row_text(2).contains("latinx")
            && !screen.contains("No matching blocks")
    })?;
    terminal.send(Key::Down)?;
    terminal.send(Key::Ctrl('n'))?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Filter Blocks")
            && screen.contains("Apply the filter")
            && !screen.contains("Select the next block")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        filter_editing(screen, "latin") && footer_contains(screen, &["Enter Apply"])
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        filter_editing(screen, "latin")
            && !screen.contains("Selection")
            && footer_contains(screen, &["Enter Apply", "Esc Clear", "F1 Help"])
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        filter_applied(screen, "latin")
            && block_selected(screen, "Basic Latin")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    press_and_wait(&mut terminal, Key::Char('j'), |screen| {
        block_selected(screen, "Latin-1 Supplement")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        block_code_points(screen) && code_point_selected(screen, "U+0080")
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        filter_applied(screen, "latin")
            && block_selected(screen, "Latin-1 Supplement")
            && footer_contains(screen, &["/ Filter", "Esc Clear"])
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        screen.contains("Selection")
            && screen.row_text(3).contains("Latin-1 Supplement")
            && footer_contains(screen, &["Esc Clear", "F1 Help"])
    })?;
    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        block_selected(screen, "Latin Extended-G")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && block_selected(screen, "Latin Extended-G")
            && screen.contains("01DF00–01DFFF  Latin Extended-G")
            && footer_contains(screen, &["/ Filter", "Esc Close"])
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        view_is(screen, "Inspector") && screen.contains("LATIN CAPITAL LETTER A")
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn block_filter_uses_custom_bindings_and_input_cursor_without_changing_search()
-> termlens::Result<()> {
    let files = TestFiles::new(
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
    let mut terminal = spawn(files.command())?;
    terminal.wait_until(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;
    press_and_wait(&mut terminal, Key::Char('s'), |screen| {
        view_is(screen, "Search") && screen.contains("Search by name or alias")
    })?;
    type_and_wait(&mut terminal, "rightwards arrow", |screen| {
        view_is(screen, "Search")
            && screen.row_text(2).contains("rightwards arrow")
            && selected_list_item(screen, "U+2192")
    })?;
    press_and_wait(&mut terminal, Key::Down, |screen| {
        view_is(screen, "Search") && selected_list_item(screen, "U+219B")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        view_is(screen, "Inspector") && inspector_subject(screen, "U+0041")
    })?;
    press_and_wait(&mut terminal, Key::Char('b'), |screen| {
        footer_contains(screen, &["f Filter", "F5 Close"])
    })?;
    press_and_wait(&mut terminal, Key::Char('f'), |screen| {
        filter_editing(screen, "|")
    })?;
    type_and_wait(&mut terminal, "arrows", |screen| {
        filter_editing(screen, "arrows|") && footer_contains(screen, &["F3 Apply", "F4 Clear"])
    })?;
    terminal.send(Key::Enter)?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Filter Blocks")
            && screen.contains("Apply the filter")
            && screen.contains("F3")
            && screen.contains("F4")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        filter_editing(screen, "arrows|") && footer_contains(screen, &["F3 Apply"])
    })?;
    press_and_wait(&mut terminal, Key::F(3), |screen| {
        filter_applied(screen, "arrows")
            && !screen.row_text(2).contains('|')
            && footer_contains(screen, &["f Filter", "F5 Clear"])
    })?;
    press_and_wait(&mut terminal, Key::Char('f'), |screen| {
        filter_editing(screen, "arrows|") && footer_contains(screen, &["F3 Apply"])
    })?;
    type_and_wait(&mut terminal, "x", |screen| {
        filter_editing(screen, "arrowsx|") && screen.contains("No matching blocks")
    })?;
    press_and_wait(&mut terminal, Key::F(4), |screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && block_selected(screen, "Arrows")
            && footer_contains(screen, &["F5 Close"])
    })?;
    press_and_wait(&mut terminal, Key::Char('f'), |screen| {
        filter_editing(screen, "|")
    })?;
    type_and_wait(&mut terminal, "arrows", |screen| {
        filter_editing(screen, "arrows|")
    })?;
    press_and_wait(&mut terminal, Key::F(3), |screen| {
        filter_applied(screen, "arrows") && footer_contains(screen, &["F5 Clear"])
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        block_code_points(screen)
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        view_is(screen, "Inspector") && screen.contains("LEFTWARDS ARROW")
    })?;
    press_and_wait(&mut terminal, Key::Char('b'), |screen| {
        screen.row_text(2).trim_start().starts_with("Blocks")
            && !screen.row_text(2).contains("Filter:")
            && footer_contains(screen, &["f Filter", "F5 Close"])
    })?;
    press_and_wait(&mut terminal, Key::F(5), |screen| {
        view_is(screen, "Inspector")
    })?;
    press_and_wait(&mut terminal, Key::Char('s'), |screen| {
        view_is(screen, "Search")
            && screen.row_text(2).contains("rightwards arrow")
            && selected_list_item(screen, "U+219B")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        view_is(screen, "Inspector")
            && inspector_subject(screen, "U+219B")
            && screen.contains("RIGHTWARDS ARROW WITH STROKE")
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
    let files = TestFiles::new(if custom_key {
        r#"
                [keybindings.inspector]
                activate = ['f2']
            "#
    } else {
        ""
    })?;
    let mut terminal = spawn(files.command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    if from_property {
        for _ in 0..4 {
            terminal.send(Key::Down)?;
        }
        terminal.wait_until(|screen| selected_property(screen, "Block"))?;
        press_and_wait(&mut terminal, Key::F(1), |screen| {
            help_for(screen, "Inspector")
                && screen.contains("Perform the selected property's action")
                && screen.contains(if custom_key { "F2" } else { "Enter" })
        })?;
        press_and_wait(&mut terminal, Key::Esc, |screen| {
            view_is(screen, "Inspector") && selected_property(screen, "Block")
        })?;
    }
    let open_block = |terminal: &mut Terminal| -> termlens::Result<()> {
        if from_property {
            terminal.send(if custom_key { Key::F(2) } else { Key::Enter })?;
        } else {
            press_and_wait(terminal, Key::Char('b'), |screen| {
                browse_level(screen, "Blocks") && screen.contains("Basic Latin")
            })?;
            terminal.send(Key::Enter)?;
        }
        terminal.wait_until(block_code_points)?;
        Ok(())
    };
    open_block(&mut terminal)?;
    press_and_wait(&mut terminal, Key::Right, |screen| {
        code_point_selected(screen, "U+0042")
    })?;

    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        browse_level(screen, "Blocks")
    })?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && inspector_subject(screen, "U+0041")
            && screen.contains("LATIN CAPITAL LETTER A")
            && (!from_property || selected_property(screen, "Block"))
    })?;

    open_block(&mut terminal)?;
    press_and_wait(&mut terminal, Key::Right, |screen| {
        code_point_selected(screen, "U+0042")
    })?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        view_is(screen, "Inspector")
            && screen.contains("LATIN CAPITAL LETTER B")
            && (!from_property || selected_property(screen, "Block"))
    })?;
    quit(&mut terminal)?;
    Ok(())
}

#[test]
fn cancels_direct_code_point_browsing_without_changing_the_inspector() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
    terminal.snapshot_after(|screen| screen.contains("LATIN CAPITAL LETTER A"))?;

    press_and_wait(&mut terminal, Key::Char('c'), |screen| {
        browse_level(screen, "Code Points")
    })?;
    press_and_wait(&mut terminal, Key::Right, |screen| {
        code_point_selected(screen, "U+0042")
    })?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        screen.contains("Identity")
            && inspector_subject(screen, "U+0041")
            && screen.contains("LATIN CAPITAL LETTER A")
    })?;

    quit(&mut terminal)?;
    Ok(())
}
