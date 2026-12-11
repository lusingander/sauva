use termlens::{Key, Screen};

use crate::support::{
    TestFiles, command, help_for, inspector_property, inspector_subject, press_and_wait, quit,
    selected_property, spawn, view_is,
};

fn inspector_mode(screen: &Screen, mode: &str) -> bool {
    view_is(screen, "Inspector") && screen.row_text(2).contains(mode)
}

fn inspector_section(screen: &Screen, section: &str, property: &str) -> bool {
    view_is(screen, "Inspector")
        && screen.row_text(3).trim_start().starts_with(section)
        && selected_property(screen, property)
}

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
    press_and_wait(&mut terminal, Key::Char('t'), |screen| {
        inspector_mode(screen, "All")
    })?;

    terminal.send(Key::F(2))?;
    terminal.send(Key::Char('G'))?;
    let help = terminal.snapshot_after(|screen| {
        help_for(screen, "Inspector")
            && screen.contains("x  Ctrl-c                Quit")
            && screen.contains("F2                       Open or close help")
    })?;
    let help = help
        .mask_matching(env!("CARGO_PKG_REPOSITORY"), '▒')
        .mask_matching(env!("CARGO_PKG_DESCRIPTION"), '▒')
        .mask_matching(env!("CARGO_PKG_NAME"), '▒')
        .mask_matching(env!("CARGO_PKG_VERSION"), '▒');
    insta::assert_snapshot!(help.with_styles());
    press_and_wait(&mut terminal, Key::F(2), |screen| {
        inspector_mode(screen, "All")
            && screen.contains("Identity")
            && screen.contains("LATIN CAPITAL LETTER A")
    })?;
    press_and_wait(&mut terminal, Key::Char('t'), |screen| {
        inspector_mode(screen, "Relevant")
    })?;

    terminal.send(Key::Char('q'))?;
    press_and_wait(&mut terminal, Key::F(2), |screen| {
        help_for(screen, "Inspector")
    })?;
    press_and_wait(&mut terminal, Key::F(2), |screen| {
        view_is(screen, "Inspector") && screen.contains("Identity")
    })?;
    terminal.send(Key::Char('x'))?;
    let status = terminal.wait_exit()?;

    assert!(status.success(), "exit status: {status}");
    Ok(())
}

#[test]
fn inspector_follows_the_selected_property_across_code_point_changes() -> termlens::Result<()> {
    let mut terminal = spawn(command().args(["U+0030"]))?;
    terminal.wait_until(|screen| inspector_subject(screen, "U+0030"))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    press_and_wait(&mut terminal, Key::Char('j'), |screen| {
        selected_property(screen, "Numeric Value")
    })?;
    press_and_wait(&mut terminal, Key::Char('l'), |screen| {
        inspector_property(screen, "U+0031", "Numeric Value")
    })?;
    terminal.send(Key::Char('h'))?;
    press_and_wait(&mut terminal, Key::Char('h'), |screen| {
        inspector_property(screen, "U+002F", "UTF-8")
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
        inspector_subject(screen, "U+00C5") && inspector_mode(screen, "Relevant")
    })?;

    terminal.send(Key::Char('a'))?;
    for _ in 0..3 {
        terminal.send(Key::Char('j'))?;
    }
    let all = terminal.snapshot_after(|screen| {
        inspector_mode(screen, "All") && selected_property(screen, "Aliases")
    })?;
    insta::assert_snapshot!(all.with_styles());

    press_and_wait(&mut terminal, Key::Char('a'), |screen| {
        inspector_mode(screen, "Relevant")
            && selected_property(screen, "Plane")
            && !screen.contains("Aliases")
    })?;

    press_and_wait(&mut terminal, Key::Char('a'), |screen| {
        inspector_mode(screen, "All") && selected_property(screen, "Plane")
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
            && inspector_mode(screen, "Relevant")
    })?;
    press_and_wait(&mut terminal, Key::Char('a'), |screen| {
        inspector_mode(screen, "All")
    })?;
    terminal.send(Key::Char('j'))?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        inspector_section(screen, "Classification", "General Category")
    })?;

    terminal.send(Key::Char('j'))?;
    press_and_wait(&mut terminal, Key::Char('['), |screen| {
        inspector_section(screen, "Identity", "Character")
    })?;

    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    terminal.send(Key::Char(']'))?;
    press_and_wait(&mut terminal, Key::Char(']'), |screen| {
        inspector_section(screen, "Encoding", "UTF-8")
    })?;
    press_and_wait(&mut terminal, Key::Char('a'), |screen| {
        inspector_mode(screen, "Relevant")
    })?;
    quit(&mut terminal)?;
    Ok(())
}
