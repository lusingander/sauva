use rstest::rstest;
use termlens::{Key, Terminal};

use crate::support::{
    TestFiles, command, footer_contains, quit, resize_and_wait, selected_list_item,
    selected_property, spawn,
};

#[test]
fn browses_through_planes_and_ranges_to_inspect_a_code_point() -> termlens::Result<()> {
    let mut terminal = spawn(command())?;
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
    let mut terminal = spawn(command())?;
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
    let mut terminal = spawn(command())?;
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
