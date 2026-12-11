use termlens::Key;

use crate::support::{TestFiles, command, quit, selected_property, spawn};

#[test]
fn custom_keybindings_appear_in_help_and_drive_the_app() -> termlens::Result<()> {
    let files = TestFiles::new(
        r#"
            [keybindings.global]
            help = ["f2"]

            [keybindings.inspector]
            quit = ["x"]
            toggle_properties = ["t"]
        "#,
    )?;
    let mut terminal = spawn(files.command())?;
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
fn inspector_follows_the_selected_property_across_code_point_changes() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["U+0030"]))?;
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
    let files = TestFiles::new("")?;
    let mut terminal = spawn(files.command_with_data().size(100, 60).args(["U+00C5"]))?;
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
    let mut terminal = spawn(command().size(60, 16).args(["U+D800"]))?;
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
