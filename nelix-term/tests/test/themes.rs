//! What the user is told about a theme that has mistakes in it.

use std::sync::Arc;

use nelix_term::application::Application;
use nelix_view::{
    editor::Severity,
    theme::{self, Loader},
};
use tempfile::TempDir;

use super::*;

/// Folders with themes, instead of those of the user.
fn themes(files: &[(&str, &str)]) -> anyhow::Result<(TempDir, Arc<Loader>)> {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("themes");
    std::fs::create_dir(&folder)?;
    for (name, text) in files {
        std::fs::write(folder.join(name), text)?;
    }
    let loader = Loader::new(&[dir.path().to_owned()]);
    Ok((dir, Arc::new(loader)))
}

fn assert_error(app: &Application, expected: &str) {
    let (message, severity) = app.editor.get_status().expect("there is a message");
    assert_eq!((message.as_ref(), severity), (expected, &Severity::Error));
}

#[tokio::test(flavor = "multi_thread")]
async fn choosing_a_theme_with_mistakes_reports_them() -> anyhow::Result<()> {
    let text = "'ui.selection' = 'blue'\n'comment' = 'blurple'\n'keyword' = { bold = true }";
    let (_dir, loader) = themes(&[("mine.toml", text)])?;
    let mut app = AppBuilder::new().build()?;
    app.editor.theme_loader = loader;
    test_key_sequence(
        &mut app,
        Some(":theme mine<ret>"),
        Some(&|app| {
            assert_eq!(app.editor.theme.name(), "mine");
            let expected = "Theme 'mine': `comment`: Unknown color: blurple (and 1 more)";
            assert_error(app, expected);
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn choosing_a_theme_that_is_not_toml_says_where_it_is_wrong() -> anyhow::Result<()> {
    let (_dir, loader) = themes(&[
        ("mine.toml", "inherits = 'base'"),
        ("base.toml", "'ui.selection' = 'blue'\n'comment' = \n"),
    ])?;
    let mut app = AppBuilder::new().build()?;
    app.editor.theme_loader = loader;
    test_key_sequence(
        &mut app,
        Some(":theme mine<ret>"),
        Some(&|app| {
            let (message, _) = app.editor.get_status().unwrap();
            assert!(message.contains("base.toml:2: "), "{message}");
            assert!(!message.contains('\n'), "{message}");
            assert!(app.editor.is_err());
        }),
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_configured_theme_that_is_missing_is_reported_at_start() -> anyhow::Result<()> {
    let mut config = test_config();
    config.theme = Some(theme::Config::Constant("no_such_theme".into()));
    let app = AppBuilder::new().with_config(config).build()?;
    assert_error(
        &app,
        "Could not load theme 'no_such_theme': File not found for: no_such_theme",
    );
    Ok(())
}
