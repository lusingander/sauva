use rstest::rstest;
use termlens::{Key, Screen};

use crate::support::{
    TestFiles, command, footer_contains, help_for, inspector_subject, press_and_wait, quit,
    resize_and_wait, selected_property, spawn, view_is,
};

fn property_subject(screen: &Screen, label: &str, code_point: &str) -> bool {
    view_is(screen, "Property")
        && screen
            .row_text(2)
            .contains(&format!("{label} · {code_point}"))
}

#[test]
fn property_page_keeps_reading_position_and_restores_the_source_inspector() -> termlens::Result<()>
{
    let mut terminal = spawn(command().args(["éß"]))?;
    terminal.wait_until(|screen| view_is(screen, "Sequence"))?;
    press_and_wait(&mut terminal, Key::Enter, |screen| {
        view_is(screen, "Sequence / Inspector")
    })?;
    terminal.send(Key::Char('a'))?;
    for _ in 0..6 {
        terminal.send(Key::Char('j'))?;
    }
    terminal.wait_until(|screen| {
        screen.row_text(2).contains("All") && selected_property(screen, "General Category")
    })?;
    press_and_wait(&mut terminal, Key::Char('e'), |screen| {
        property_subject(screen, "General Category", "U+00E9")
    })?;
    let minimum = resize_and_wait(&mut terminal, 60, 16, |screen| {
        property_subject(screen, "General Category", "U+00E9")
            && screen.contains("Current value")
            && footer_contains(screen, &["Esc Back", "F1 Help"])
    })?;
    insta::assert_snapshot!("property_page_minimum", minimum.with_styles());
    press_and_wait(&mut terminal, Key::Char('G'), |screen| {
        screen.contains("Reference") && !screen.contains("Current value")
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Property")
    })?;
    terminal.send(Key::Esc)?;
    terminal.snapshot_after(|screen| {
        view_is(screen, "Property")
            && screen.contains("Reference")
            && !screen.contains("Current value")
    })?;
    resize_and_wait(&mut terminal, 100, 30, |screen| {
        property_subject(screen, "General Category", "U+00E9")
            && footer_contains(screen, &["Esc Back", "F1 Help"])
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        inspector_subject(screen, "U+00E9")
            && screen.row_text(2).contains("All")
            && selected_property(screen, "General Category")
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        view_is(screen, "Sequence") && screen.contains("2 code points")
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
    let files = TestFiles::new(
        r#"
            [keybindings.inspector]
            explain_property = ['x']

            [keybindings.property]
            close = ['backspace']
            move_down = ['n']
        "#,
    )?;
    let mut terminal = spawn(files.command().args([code_point]))?;
    terminal.wait_until(|screen| screen.row_text(2).contains(code_point))?;
    terminal.send(Key::Char('a'))?;
    for _ in 0..index {
        terminal.send(Key::Char('j'))?;
    }
    terminal.send(Key::Char('e'))?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Inspector")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        inspector_subject(screen, code_point) && selected_property(screen, label)
    })?;
    press_and_wait(&mut terminal, Key::Char('x'), |screen| {
        property_subject(screen, label, code_point) && screen.contains(value)
    })?;
    press_and_wait(&mut terminal, Key::F(1), |screen| {
        help_for(screen, "Property")
            && screen.contains("Backspace")
            && screen.contains("Scroll down one line")
    })?;
    press_and_wait(&mut terminal, Key::Esc, |screen| {
        view_is(screen, "Property")
    })?;
    resize_and_wait(&mut terminal, 60, 16, |screen| {
        property_subject(screen, label, code_point)
            && screen.contains("Current value")
            && footer_contains(screen, &["F1 Help"])
    })?;
    press_and_wait(&mut terminal, Key::Char('n'), |screen| {
        property_subject(screen, label, code_point)
            && !screen.contains("Current value")
            && screen.contains(value)
    })?;
    press_and_wait(&mut terminal, Key::Backspace, |screen| {
        inspector_subject(screen, code_point)
    })?;
    quit(&mut terminal)?;
    Ok(())
}
