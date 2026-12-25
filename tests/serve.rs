//! Integration tests of `ontoform serve` (spec 04). Each test starts the built binary, speaks
//! MCP to it over stdio as a client would, and needs no API key, database or network.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{json, Value};

/// How long to wait for any one response.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The protocol version the tests negotiate: the newest with the `initialize` handshake.
const PROTOCOL: &str = "2025-11-25";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> PathBuf {
    root().join("tests/fixtures/serve")
}

fn acme() -> PathBuf {
    root().join("examples/acme/ontology.toml")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A running `ontoform serve` and the lines it has written to stdout.
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    seen: Vec<String>,
    stderr: JoinHandle<String>,
}

impl Session {
    /// Starts `ontoform serve <file>` without a handshake.
    fn spawn(file: &Path) -> Session {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ontoform"))
            .arg("serve")
            .arg(file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start ontoform serve");
        let stdout = child.stdout.take().expect("stdout");
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut stderr_pipe = child.stderr.take().expect("stderr");
        let stderr = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr_pipe.read_to_string(&mut text);
            text
        });
        let stdin = child.stdin.take();
        Session {
            child,
            stdin,
            lines,
            seen: Vec::new(),
            stderr,
        }
    }

    /// Starts the server and completes the `initialize` handshake; returns its result.
    fn start(file: &Path) -> (Session, Value) {
        let mut session = Session::spawn(file);
        let init = json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL,
                "capabilities": {},
                "clientInfo": { "name": "ontoform-tests", "version": "0" }
            }
        });
        let response = session.request(&init.to_string());
        let response: Value = serde_json::from_str(&response).expect("initialize response");
        session.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        (session, response["result"].clone())
    }

    fn send(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{line}").expect("write request");
        stdin.flush().expect("flush request");
    }

    /// Sends one request line and returns the response line with the same id, skipping
    /// server notifications.
    fn request(&mut self, line: &str) -> String {
        let request: Value = serde_json::from_str(line).expect("request is JSON");
        let id = request["id"].clone();
        self.send(line.trim_end());
        loop {
            let line = self
                .lines
                .recv_timeout(TIMEOUT)
                .unwrap_or_else(|e| panic!("no response to id {id}: {e}"));
            self.seen.push(line.clone());
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}"));
            if message.get("id") == Some(&id) {
                return line;
            }
        }
    }

    /// The parsed response to a `tools/call` of `tool` with `arguments`.
    fn call(&mut self, id: u64, tool: &str, arguments: Value) -> Value {
        let line = json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        });
        serde_json::from_str(&self.request(&line.to_string())).expect("response is JSON")
    }

    /// Closes stdin, waits for the exit and returns every stdout line, stderr and the status.
    fn finish(mut self) -> (Vec<String>, String, ExitStatus) {
        drop(self.stdin.take());
        let status = self.child.wait().expect("wait for serve");
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(200)) {
            self.seen.push(line);
        }
        let stderr = self.stderr.join().expect("stderr thread");
        (self.seen, stderr, status)
    }
}

/// Runs `ontoform serve <file>` with stdin closed at once; returns status, stdout, stderr.
fn run_closed(file: &Path) -> (ExitStatus, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .arg("serve")
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .expect("run ontoform serve");
    (
        output.status,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Every stdout line is a JSON-RPC 2.0 message.
fn assert_json_rpc(lines: &[String]) {
    for line in lines {
        let message: Value =
            serde_json::from_str(line).unwrap_or_else(|e| panic!("not JSON ({e}): {line}"));
        assert_eq!(message["jsonrpc"], json!("2.0"), "{line}");
    }
}

/// The `(case, request, response)` triples of a golden directory, sorted by case name.
fn goldens(dir: &Path) -> Vec<(String, String, String)> {
    let mut cases = Vec::new();
    for entry in std::fs::read_dir(dir).expect("golden dir") {
        let name = entry
            .expect("entry")
            .file_name()
            .into_string()
            .expect("utf-8");
        if let Some(case) = name.strip_suffix(".request.json") {
            let request = read(&dir.join(&name));
            let response = read(&dir.join(format!("{case}.response.json")));
            cases.push((
                case.to_string(),
                request.trim_end().to_string(),
                response.trim_end().to_string(),
            ));
        }
    }
    cases.sort();
    assert!(!cases.is_empty(), "no golden cases in {}", dir.display());
    cases
}

/// The `text` of a tool result and its `isError` flag.
fn tool_text(response: &Value) -> (String, bool) {
    let result = &response["result"];
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text content: {response}"))
        .to_string();
    (text, result["isError"] == json!(true))
}

/// AC1: the handshake, exactly four tools and one resource, and nothing but JSON-RPC on stdout.
#[test]
fn lists_tools_and_resource() {
    let (mut session, init) = Session::start(&acme());
    assert_eq!(init["protocolVersion"], json!(PROTOCOL));
    assert!(init["capabilities"]["tools"].is_object(), "{init}");
    assert!(init["capabilities"]["resources"].is_object(), "{init}");
    assert_eq!(init["serverInfo"]["name"], json!("ontoform"));
    assert_eq!(
        init["serverInfo"]["version"],
        json!(env!("CARGO_PKG_VERSION"))
    );

    let tools = session.request(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
    assert_eq!(
        tools,
        read(&fixtures().join("listing/tools.json")).trim_end()
    );
    let names: Vec<String> = serde_json::from_str::<Value>(&tools).expect("JSON")["result"]
        ["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().expect("name").to_string())
        .collect();
    assert_eq!(
        names,
        [
            "search_concepts",
            "get_concept",
            "explain_metric",
            "join_path"
        ]
    );

    let resources = session.request(r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#);
    assert_eq!(
        resources,
        read(&fixtures().join("listing/resources.json")).trim_end()
    );

    let (lines, stderr, status) = session.finish();
    assert!(status.success(), "{status}: {stderr}");
    assert_json_rpc(&lines);
}

/// AC2: every committed request gets exactly its committed response, all in one session.
#[test]
fn golden_responses() {
    let (mut session, _) = Session::start(&acme());
    for (case, request, expected) in goldens(&fixtures().join("golden")) {
        assert_eq!(session.request(&request), expected, "case {case}");
    }
    let (lines, _, status) = session.finish();
    assert!(status.success());
    assert_json_rpc(&lines);
}

/// AC3: an error-level ontology exits 1, a missing file and a Turtle file exit 2, stdout stays
/// empty; a warnings-only ontology starts and prints its warning on stderr only.
#[test]
fn refuses_invalid_ontology() {
    let invalid = fixtures().join("invalid");
    let cases = [
        (
            invalid.join("duplicate-name.toml"),
            1,
            "error[duplicate-name]",
        ),
        (invalid.join("missing.toml"), 2, "missing.toml"),
        (invalid.join("reference.ttl"), 2, "reference.ttl"),
    ];
    for (file, code, in_stderr) in cases {
        let (status, stdout, stderr) = run_closed(&file);
        assert_eq!(status.code(), Some(code), "{}: {stderr}", file.display());
        assert_eq!(stdout, "", "{}", file.display());
        assert!(stderr.contains(in_stderr), "{}: {stderr}", file.display());
    }

    let (mut session, _) = Session::start(&invalid.join("abstract-concept.toml"));
    let response = session.call(1, "get_concept", json!({ "name": "party" }));
    assert_eq!(tool_text(&response).1, false, "{response}");
    let (lines, stderr, status) = session.finish();
    assert!(status.success());
    assert!(stderr.contains("warning[abstract-concept]"), "{stderr}");
    assert_json_rpc(&lines);
}

/// AC4: unknown names, no path and bad arguments are `isError` results naming the item;
/// unknown tools and resources are JSON-RPC errors; the server keeps serving.
#[test]
fn unknown_name_is_an_error() {
    let (mut session, _) = Session::start(&acme());
    let cases = [
        ("get_concept", json!({ "name": "policy" }), "`policy`"),
        (
            "explain_metric",
            json!({ "name": "loss_ratio" }),
            "`loss_ratio`",
        ),
        (
            "join_path",
            json!({ "from": "claim", "to": "party" }),
            "no path between `claim` and `party`",
        ),
        ("get_concept", json!({}), "`name`"),
        ("get_concept", json!({ "name": "CLAIM" }), "`claim`"),
    ];
    for (id, (tool, arguments, expected)) in (1u64..).zip(cases) {
        let response = session.call(id, tool, arguments);
        let (text, is_error) = tool_text(&response);
        assert!(is_error, "{response}");
        assert!(text.contains(expected), "{text}");
    }

    let unknown_tool = session.request(
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"drop_table","arguments":{}}}"#,
    );
    let unknown_tool: Value = serde_json::from_str(&unknown_tool).expect("JSON");
    assert_eq!(
        unknown_tool["error"]["code"],
        json!(-32602),
        "{unknown_tool}"
    );
    assert!(unknown_tool["error"]["message"]
        .as_str()
        .is_some_and(|m| m.contains("drop_table")));

    let unknown_resource = session.request(
        r#"{"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"file:///etc/passwd"}}"#,
    );
    let unknown_resource: Value = serde_json::from_str(&unknown_resource).expect("JSON");
    assert_eq!(
        unknown_resource["error"]["code"],
        json!(-32002),
        "{unknown_resource}"
    );

    let response = session.call(12, "get_concept", json!({ "name": "claim" }));
    assert_eq!(tool_text(&response).1, false, "{response}");
    let (_, _, status) = session.finish();
    assert!(status.success());
}

/// Added at the spec-reviewer's suggestion: a real `tools/call` with no `arguments` field,
/// through the server rather than straight to `call_tool`, gets the usual missing-field text
/// with `isError: true` (plan, Design, Server; Decisions of the person, item 9).
#[test]
fn call_without_arguments_is_a_missing_field_error() {
    let (mut session, _) = Session::start(&acme());
    let line = session.request(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_concept"}}"#,
    );
    let response: Value = serde_json::from_str(&line).expect("JSON");
    assert!(response.get("error").is_none(), "{response}");
    assert_eq!(
        tool_text(&response),
        ("get_concept needs a string field `name`".to_string(), true)
    );
    let line = session
        .request(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"join_path"}}"#);
    let response: Value = serde_json::from_str(&line).expect("JSON");
    assert_eq!(
        tool_text(&response),
        ("join_path needs a string field `from`".to_string(), true)
    );
    let (_, _, status) = session.finish();
    assert!(status.success());
}

/// AC7: 100 sessions, each sending every AC2 request once, give byte-identical responses.
#[test]
fn responses_are_deterministic() {
    let cases = goldens(&fixtures().join("golden"));
    let mut first: Option<Vec<String>> = None;
    for _ in 0..100 {
        let (mut session, _) = Session::start(&acme());
        let responses: Vec<String> = cases
            .iter()
            .map(|(_, request, _)| session.request(request))
            .collect();
        let (_, _, status) = session.finish();
        assert!(status.success());
        match &first {
            None => first = Some(responses),
            Some(first) => assert_eq!(&responses, first),
        }
    }
}

/// AC9: after the file changes on disk, the server still answers from what it read at start.
#[test]
fn no_reload() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("ontology.toml");
    std::fs::copy(acme(), &file).expect("copy example");
    let (mut session, _) = Session::start(&file);

    let ask = |session: &mut Session, id: u64| -> (Value, Value) {
        let concept = session.call(id, "get_concept", json!({ "name": "claim" }));
        let resource = session.request(
            &json!({
                "jsonrpc": "2.0", "id": id + 1, "method": "resources/read",
                "params": { "uri": "ontoform://ontology" }
            })
            .to_string(),
        );
        let resource: Value = serde_json::from_str(&resource).expect("JSON");
        (concept["result"].clone(), resource["result"].clone())
    };
    let before = ask(&mut session, 1);
    let changed = read(&acme()).replace(
        "A request for payment under a policy.",
        "Changed on disk while serving.",
    );
    std::fs::write(&file, changed).expect("change the file");
    let after = ask(&mut session, 3);
    assert_eq!(before, after);
    assert!(before.0["content"][0]["text"]
        .as_str()
        .is_some_and(|t| t.contains("A request for payment under a policy.")));
    let (_, _, status) = session.finish();
    assert!(status.success());
}

/// AC10: coded values in `get_concept`, and `search_concepts` matching a value meaning next to
/// a name match, equal their committed responses; an attribute without `values` has none.
#[test]
fn values_in_concepts_and_search() {
    let dir = fixtures().join("values");
    let (mut session, _) = Session::start(&dir.join("values.toml"));
    for (case, request, expected) in goldens(&dir) {
        assert_eq!(session.request(&request), expected, "case {case}");
    }
    let concept = session.call(100, "get_concept", json!({ "name": "Party Role" }));
    let concept: Value =
        serde_json::from_str(&tool_text(&concept).0).expect("get_concept text is JSON");
    let attributes = concept["attributes"].as_array().expect("attributes");
    assert_eq!(
        attributes[0]["values"],
        json!({ "AG": "Agent", "PH": "PolicyHolder" })
    );
    assert!(attributes
        .iter()
        .any(|a| a.get("values").is_none() && a["name"].is_string()));

    let search = session.call(101, "search_concepts", json!({ "query": "agent" }));
    let search: Value = serde_json::from_str(&tool_text(&search).0).expect("JSON");
    assert_eq!(
        search["results"],
        json!([
            { "concept": "Agent Commission", "matched": "name", "values": [] },
            { "concept": "Party Role", "matched": "value",
              "values": [{ "attribute": "role", "code": "AG", "meaning": "Agent" }] }
        ])
    );
    let (_, _, status) = session.finish();
    assert!(status.success());
}
