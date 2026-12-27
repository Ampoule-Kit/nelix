//! Opening the last picker again, after the buffers it lists have changed.

use std::path::{Path, PathBuf};

use nelix_term::application::Application;
use nelix_view::doc;

use super::*;

/// Files with these names, in a folder that is deleted with the returned guard.
fn files<const N: usize>(names: [&str; N]) -> anyhow::Result<(tempfile::TempDir, [PathBuf; N])> {
    let dir = tempfile::tempdir()?;
    let folder = nelix_stdx::path::canonicalize(dir.path());
    let files = names.map(|name| folder.join(name));
    for file in &files {
        std::fs::write(file, "fn first() {}\nfn second() {}\nfn third() {}\n")?;
    }
    Ok((dir, files))
}

fn is_open(path: &Path) -> impl Fn(&Application) + use<> {
    let path = path.to_owned();
    move |app| {
        assert_eq!(doc!(app.editor).path(), Some(path.as_path()));
        assert!(!app.editor.is_err(), "{:?}", app.editor.get_status());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn buffer_picker_leaves_out_closed_buffers() -> anyhow::Result<()> {
    let (_dir, [one, two, three]) = files(["one", "two", "three"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    let open = format!(":o {}<ret>:o {}<ret>", two.display(), three.display());
    let close = format!(":bc {}<ret>", two.display());
    test_key_sequences(
        &mut app,
        vec![
            (Some(&open), Some(&is_open(&three))),
            // The list is "three", "two", "one".
            (Some("<space>b<esc>"), None),
            (Some(&close), Some(&is_open(&three))),
            (Some("<space>'"), None),
            (Some("<home><down><ret>"), Some(&is_open(&one))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn buffer_picker_lists_new_buffers_and_keeps_the_query() -> anyhow::Result<()> {
    let (_dir, [one, two, new]) = files(["one", "two", "new"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    let open_two = format!(":o {}<ret>", two.display());
    let open_new = format!(":o {}<ret>:o {}<ret>", new.display(), two.display());
    test_key_sequences(
        &mut app,
        vec![
            (Some(&open_two), None),
            // The `$` keeps the query from matching letters of the folder.
            (Some("<space>bnew$"), None),
            (Some("<esc>"), None),
            (Some(&open_new), Some(&is_open(&two))),
            (Some("<space>'"), None),
            (Some("<ret>"), Some(&is_open(&new))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn buffer_picker_keeps_the_selected_buffer() -> anyhow::Result<()> {
    let (_dir, [one, two, three]) = files(["one", "two", "three"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    let open = format!(":o {}<ret>:o {}<ret>", two.display(), three.display());
    let other = format!(":o {}<ret>", two.display());
    test_key_sequences(
        &mut app,
        vec![
            (Some(&open), None),
            (Some("<space>b"), None),
            (Some("<end><ret>"), Some(&is_open(&one))),
            // "one" is now second instead of last.
            (Some(&other), Some(&is_open(&two))),
            (Some("<space>'"), None),
            (Some("<ret>"), Some(&is_open(&one))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn jumplist_picker_leaves_out_closed_buffers() -> anyhow::Result<()> {
    let (_dir, [one, two]) = files(["one", "two"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    let open = format!("<C-s>:o {}<ret>", two.display());
    let close = format!(":bc {}<ret>", one.display());
    test_key_sequences(
        &mut app,
        vec![
            (Some(&open), Some(&is_open(&two))),
            (Some("<space>j"), None),
            (Some("<end><esc>"), None),
            (Some(&close), Some(&is_open(&two))),
            (Some("<space>'"), None),
            (Some("<ret>"), Some(&is_open(&two))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn jumplist_picker_follows_a_shorter_text() -> anyhow::Result<()> {
    let (_dir, [one]) = files(["one"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    test_key_sequences(
        &mut app,
        vec![
            (Some("ge<C-s><space>j"), None),
            (Some("<esc>"), None),
            (Some("%d<space>'"), None),
            (Some("<ret>"), Some(&is_open(&one))),
        ],
        false,
    )
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn symbol_picker_of_a_closed_buffer_says_so() -> anyhow::Result<()> {
    let (_dir, [one, two]) = files(["one.rs", "two.rs"])?;
    let mut app = AppBuilder::new().with_file(&one, None).build()?;
    let close = format!(":o {}<ret>:bc {}<ret>", two.display(), one.display());
    test_key_sequences(
        &mut app,
        vec![
            (Some("<space>s"), None),
            (Some("<esc>"), None),
            (Some(&close), Some(&is_open(&two))),
            (Some("<space>'"), None),
            (
                Some("<ret>"),
                Some(&|app| {
                    let (message, _) = app.editor.get_status().unwrap();
                    assert_eq!(message, "The buffer of this symbol is closed");
                }),
            ),
        ],
        false,
    )
    .await
}
