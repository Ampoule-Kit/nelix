//! A language server for the integration tests, which doesn't reply until it is told to.
//!
//! Usage: `fake-language-server <release file> <reply>`. Requests that commands wait for are
//! answered once the release file exists, in the way that `<reply>` says:
//!
//! - `result`: with an edit
//! - `error`: with an error
//! - `outdated-once`: like a server that gives up the first time because the text changed
//! - `then-completions`: with an edit, and completions after the first come a little later
//! - `exit`: not at all, because the server exits
//! - `diagnostics`: with an edit, and each opened file gets a diagnostic
//! - `prefixed`: with an edit, and the completion is `$some-name`
//! - `snippet:<text>`: with an edit, and the completion inserts `<text>` as a snippet
//! - `documentation:<json>`: with an edit, and the completion has `<json>` as its documentation. It is
//!   `unsupported` instead if the editor doesn't say that it can show Markdown there
//! - `slow-start`: with an edit, and the server isn't initialized before the release file exists
//! - `messages`: with an edit, and once the release file exists, the server ends some work and shows
//!   the message `from server`
//! - `watch`: with an edit, and the server asks for changes to `*.watched` files around the first
//!   opened file. It adds a line to `<release file>.changed` for each: the kind of change and URI
//!
//! It adds a line to `<release file>.opened` for each file that is opened: its process, version and
//! URI.
//!
//! With `--port <port>` after that, it listens there instead of using its input and output. It writes
//! the port to `<release file>.port`, and runs until it is killed, as Godot does. `slow-start` then
//! means that it doesn't listen before the release file exists.

use std::{
    fs::File,
    io::{self, BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process,
    sync::{Mutex, OnceLock},
    thread,
    time::Duration,
};

use serde_json::{Value, json};

/// Where messages go, if not to the output.
static CONNECTION: OnceLock<Mutex<TcpStream>> = OnceLock::new();

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let release = PathBuf::from(args.next().expect("the path of the release file"));
    let mut reply = args.next().expect("the kind of reply");

    let mut completions = 0;
    let mut watching = false;
    let mut shows_markdown = false;
    let port = (args.next().as_deref() == Some("--port")).then(|| args.next().expect("the port"));
    let listens = port.is_some();
    let mut input: Box<dyn BufRead> = if let Some(port) = port {
        std::fs::write(release.with_extension("port"), &port)?;
        if reply == "slow-start" {
            wait_for(&release);
        }
        let port = port.parse::<u16>().map_err(io::Error::other)?;
        let (connection, _) = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?.accept()?;
        let input = BufReader::new(connection.try_clone()?);
        CONNECTION.set(Mutex::new(connection)).unwrap();
        Box::new(input)
    } else {
        Box::new(io::stdin().lock())
    };
    while let Some(message) = read(&mut input)? {
        let (Some(method), id) = (message["method"].as_str(), &message["id"]) else {
            continue;
        };
        if method == "exit" && !listens {
            break;
        }
        if method == "textDocument/didOpen" {
            let document = &message["params"]["textDocument"];
            let uri = document["uri"].as_str().unwrap_or_default();
            let line = format!("{} {} {uri}\n", process::id(), document["version"]);
            let log = release.with_extension("opened");
            let mut log = File::options().create(true).append(true).open(log)?;
            log.write_all(line.as_bytes())?;
            if reply == "diagnostics" {
                let start = json!({ "line": 0, "character": 0 });
                let range = json!({ "start": start, "end": start });
                let diagnostics = json!([{ "range": range, "message": "wrong" }]);
                send(json!({
                    "method": "textDocument/publishDiagnostics",
                    "params": { "uri": uri, "diagnostics": diagnostics },
                }))?;
            }
        }
        if method == "textDocument/didOpen" && reply == "watch" && !watching {
            watching = true;
            let uri = message["params"]["textDocument"]["uri"].as_str();
            let folder = uri.and_then(|uri| uri.rsplit_once('/')).unwrap_or_default();
            let pattern = json!({ "baseUri": folder.0, "pattern": "**/*.watched" });
            let options = json!({ "watchers": [{ "globPattern": pattern }] });
            let registration = json!({
                "id": "watch",
                "method": "workspace/didChangeWatchedFiles",
                "registerOptions": options,
            });
            send(json!({
                "id": 1,
                "method": "client/registerCapability",
                "params": { "registrations": [registration] },
            }))?;
        }
        if method == "workspace/didChangeWatchedFiles" {
            let log = release.with_extension("changed");
            let mut log = File::options().create(true).append(true).open(log)?;
            let changes = message["params"]["changes"].as_array();
            for change in changes.into_iter().flatten() {
                let uri = change["uri"].as_str().unwrap_or_default();
                log.write_all(format!("{} {uri}\n", change["type"]).as_bytes())?;
            }
        }
        if method == "initialized" && reply == "messages" {
            let release = release.clone();
            thread::spawn(move || {
                wait_for(&release);
                for value in [
                    json!({ "kind": "begin", "title": "check" }),
                    json!({ "kind": "end" }),
                ] {
                    send(json!({
                        "method": "$/progress",
                        "params": { "token": "check", "value": value },
                    }))?;
                }
                send(json!({
                    "method": "window/showMessage",
                    "params": { "type": 3, "message": "from server" },
                }))
            });
        }
        if method == "initialize" {
            let completion = &message["params"]["capabilities"]["textDocument"]["completion"];
            let formats = completion["completionItem"]["documentationFormat"].as_array();
            shows_markdown = formats.is_some_and(|formats| formats.contains(&json!("markdown")));
        }
        if method == "initialize" && reply == "slow-start" {
            wait_for(&release);
        }
        if id.is_null() {
            continue;
        }
        let params = &message["params"];
        if method == "textDocument/completion" {
            completions += 1;
            if reply == "prefixed" {
                send(json!({ "id": id, "result": [{ "label": "$some-name" }] }))?;
                continue;
            }
            if let Some(snippet) = reply.strip_prefix("snippet:") {
                let item = json!({
                    "label": "snippet",
                    "insertText": snippet,
                    "insertTextFormat": 2,
                });
                send(json!({ "id": id, "result": [item] }))?;
                continue;
            }
            if let Some(documentation) = reply.strip_prefix("documentation:") {
                let documentation = if shows_markdown {
                    serde_json::from_str(documentation)?
                } else {
                    json!("unsupported")
                };
                let item = json!({
                    "label": "documented",
                    "detail": "the detail",
                    "documentation": documentation,
                });
                send(json!({ "id": id, "result": [item] }))?;
                continue;
            }
            if completions > 1 && reply == "then-completions" {
                let answer = json!({ "id": id, "result": result(method, params) });
                let release = release.clone();
                thread::spawn(move || {
                    wait_for(&release);
                    thread::sleep(Duration::from_millis(300));
                    send(answer)
                });
                continue;
            }
        }
        let Some(result) = held_result(method, params) else {
            send(json!({ "id": id, "result": result(method, params) }))?;
            continue;
        };
        let answer = match reply.as_str() {
            "error" => json!({ "id": id, "error": { "code": -32603, "message": "no idea" } }),
            "outdated-once" => {
                reply = "result".to_owned();
                json!({ "id": id, "error": { "code": -32801, "message": "content modified" } })
            }
            _ => json!({ "id": id, "result": result }),
        };
        let exit = reply == "exit";
        let release = release.clone();
        thread::spawn(move || {
            wait_for(&release);
            if exit {
                process::exit(1);
            }
            send(answer)
        });
    }
    if listens {
        loop {
            thread::park();
        }
    }
    Ok(())
}

fn wait_for(release: &Path) {
    while !release.exists() {
        thread::sleep(Duration::from_millis(5));
    }
}

/// The results that have to wait for the release file.
fn held_result(method: &str, params: &Value) -> Option<Value> {
    let result = match method {
        "completionItem/resolve" => {
            let mut item = params.clone();
            item["additionalTextEdits"] = json!([insert_at_start("import\n")]);
            item
        }
        "codeAction/resolve" => {
            let mut action = params.clone();
            action["edit"] = change(&params["data"], "action ");
            action
        }
        "textDocument/rename" => {
            let name = params["newName"].as_str().unwrap_or_default();
            change(&params["textDocument"]["uri"], &format!("{name} "))
        }
        "textDocument/rangeFormatting" => json!([insert_at_start("formatted ")]),
        "workspace/willRenameFiles" => change(&params["files"][0]["oldUri"], "from server "),
        _ => return None,
    };
    Some(result)
}

fn result(method: &str, params: &Value) -> Value {
    match method {
        "initialize" => json!({ "capabilities": {
            "textDocumentSync": 2,
            "completionProvider": { "resolveProvider": true },
            "codeActionProvider": { "resolveProvider": true },
            "renameProvider": true,
            "documentFormattingProvider": true,
            "documentRangeFormattingProvider": true,
            "workspace": { "fileOperations": {
                "willRename": { "filters": [{ "pattern": { "glob": "**" } }] },
            } },
        } }),
        "textDocument/completion" => json!([{ "label": "complete" }]),
        "textDocument/codeAction" => {
            json!([{ "title": "Act", "data": params["textDocument"]["uri"] }])
        }
        _ => Value::Null,
    }
}

fn change(uri: &Value, text: &str) -> Value {
    json!({ "changes": { uri.as_str().unwrap_or_default(): [insert_at_start(text)] } })
}

fn insert_at_start(text: &str) -> Value {
    let start = json!({ "line": 0, "character": 0 });
    json!({ "range": { "start": start, "end": start }, "newText": text })
}

fn read(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = value.parse().map_err(io::Error::other)?;
        }
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body)?))
}

fn send(mut message: Value) -> io::Result<()> {
    message["jsonrpc"] = json!("2.0");
    let body = message.to_string();
    let message = format!("Content-Length: {}\r\n\r\n{body}", body.len());
    if let Some(connection) = CONNECTION.get() {
        return connection.lock().unwrap().write_all(message.as_bytes());
    }
    let mut output = io::stdout().lock();
    output.write_all(message.as_bytes())?;
    output.flush()
}
