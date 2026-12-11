use rstest::rstest;
use termlens::Key;

use crate::support::{
    TestFiles, command, footer_contains, quit, resize_and_wait, selected_property, spawn,
};

#[test]
fn property_page_keeps_reading_position_and_restores_the_source_inspector() -> termlens::Result<()>
{
    let mut terminal = spawn(command().args(["éß"]))?;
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
