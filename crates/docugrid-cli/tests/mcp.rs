//! `dgd mcp` end to end: the handshake, the tool list, and tool calls that
//! keep the same gates as `dgd run`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use docugrid_cli::{Agent, COMMANDS, Grants, Level, Policy, Server, ToolSet};
use docugrid_core::SessionConfig;
use serde_json::{Value, json};

struct Dirs {
    _root: tempfile::TempDir,
    edit: std::path::PathBuf,
    outside: std::path::PathBuf,
}

fn dirs() -> Dirs {
    let root = tempfile::tempdir().unwrap();
    let edit = root.path().join("work");
    let outside = root.path().join("private");
    std::fs::create_dir_all(&edit).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    Dirs {
        _root: root,
        edit,
        outside,
    }
}

fn server(d: &Dirs) -> Server {
    server_with(d, ToolSet::All)
}

fn server_with(d: &Dirs, set: ToolSet) -> Server {
    let mut g = Grants::default();
    g.add(&d.edit, Level::Edit).unwrap();
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        app_version: "test".into(),
        crash_guard: false,
        ..SessionConfig::default()
    };
    Server::new(Agent::new(g.clone(), config).unwrap(), &g, set)
}

fn send(s: &mut Server, id: u64, method: &str, params: &Value) -> Value {
    let line = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string();
    let reply: Value = serde_json::from_str(&s.handle(&line).unwrap()).unwrap();
    assert_eq!(reply["jsonrpc"], "2.0");
    assert_eq!(reply["id"], id);
    reply
}

/// A tool call's answer: (the app's answer, whether it is an error).
fn call(s: &mut Server, name: &str, args: &Value) -> (Value, bool) {
    let r = send(s, 9, "tools/call", &json!({"name":name,"arguments":args}));
    let result = &r["result"];
    let text = result["content"][0]["text"].as_str().unwrap();
    (
        serde_json::from_str(text).unwrap(),
        result["isError"].as_bool().unwrap(),
    )
}

#[test]
fn the_handshake_names_the_folders_and_offers_every_agent_command() {
    let d = dirs();
    let mut s = server(&d);
    let init = send(
        &mut s,
        1,
        "initialize",
        &json!({"protocolVersion":"2025-06-18","capabilities":{},
                "clientInfo":{"name":"test","version":"1"}}),
    );
    let result = &init["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["serverInfo"]["name"], "dgd");
    assert!(result["capabilities"]["tools"].is_object());
    let text = result["instructions"].as_str().unwrap();
    // Shown as people write it: Windows' `\\?\` prefix is left off.
    let work = std::fs::canonicalize(&d.edit)
        .unwrap()
        .display()
        .to_string();
    let work = work.strip_prefix(r"\\?\").unwrap_or(&work);
    assert!(text.contains(work), "{text}");
    assert!(!text.contains(r"\\?\"), "{text}");
    assert!(text.contains("save documents"));

    // A version it doesn't know gets the newest it does.
    let other = send(
        &mut s,
        2,
        "initialize",
        &json!({"protocolVersion":"1999-01-01"}),
    );
    assert_eq!(
        other["result"]["protocolVersion"],
        docugrid_cli::mcp::PROTOCOL_VERSIONS[0]
    );

    assert!(
        s.handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none()
    );
    assert_eq!(send(&mut s, 3, "ping", &json!({}))["result"], json!({}));

    let list = send(&mut s, 4, "tools/list", &json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    for (name, policy) in COMMANDS {
        let offered = names.contains(name);
        assert_eq!(
            offered,
            !matches!(policy, Policy::PeopleOnly(_)),
            "{name} offered: {offered}"
        );
    }
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        assert!(!t["description"].as_str().unwrap().is_empty());
        assert_eq!(t["annotations"]["openWorldHint"], false);
    }
    let state = tools.iter().find(|t| t["name"] == "state").unwrap();
    assert_eq!(state["annotations"]["readOnlyHint"], true);
    let save_as = tools.iter().find(|t| t["name"] == "save_as").unwrap();
    assert_eq!(save_as["annotations"]["destructiveHint"], true);
    assert!(save_as["inputSchema"]["properties"]["file"].is_object());
}

#[test]
fn tool_calls_keep_the_gates() {
    let d = dirs();
    let mut s = server(&d);

    // People-only commands aren't tools.
    let r = send(
        &mut s,
        5,
        "tools/call",
        &json!({"name":"trust_approve_all","arguments":{}}),
    );
    assert_eq!(r["error"]["code"], -32602);
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not offered to agents")
    );
    let r = send(&mut s, 6, "tools/call", &json!({"name":"no_such_tool"}));
    assert_eq!(r["error"]["code"], -32602);

    // Unknown fields and a smuggled "cmd" are refused.
    let (a, err) = call(&mut s, "state", &json!({"extra":1}));
    assert!(err, "{a}");
    let (a, err) = call(&mut s, "state", &json!({"cmd":"trust_approve_all"}));
    assert!(err && a["message"].as_str().unwrap().contains("tool's name"));

    // Work stays inside the given folder.
    let (a, err) = call(&mut s, "state", &json!({}));
    assert!(!err, "{a}");
    let outside = d.outside.join("leak.dgd");
    let (a, err) = call(
        &mut s,
        "save_as",
        &json!({"file": outside.to_string_lossy()}),
    );
    assert!(err, "{a}");
    assert!(!outside.exists());
    let inside = d.edit.join("report.dgd");
    let (a, err) = call(
        &mut s,
        "save_as",
        &json!({"file": inside.to_string_lossy()}),
    );
    assert!(!err, "{a}");
    assert!(inside.exists());

    // Both the refusal and the save are in the file's agent log.
    let (log, err) = call(&mut s, "agent_log", &json!({}));
    assert!(!err, "{log}");
    let commands: Vec<&str> = log["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["command"].as_str().unwrap())
        .collect();
    assert!(commands.contains(&"save_as"), "{commands:?}");
    let (sec, _) = call(&mut s, "security", &json!({}));
    assert!(sec["agent_actions"].as_u64().unwrap() >= 1, "{sec}");
}

/// `--tools few`: the main commands are tools, and the others still work.
#[test]
fn few_tools_still_reach_every_command() {
    use docugrid_cli::mcp::{MAIN_COMMANDS, MORE_COMMANDS, RUN_COMMAND};
    let d = dirs();
    let mut s = server_with(&d, ToolSet::Few);
    let init = send(&mut s, 1, "initialize", &json!({}));
    let text = init["result"]["instructions"].as_str().unwrap();
    assert!(text.starts_with("Only the main commands are tools"));
    assert!(text.contains("DocuGrid makes reports"));

    let names: Vec<&str> = s
        .tools()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 38);
    for name in MAIN_COMMANDS.iter().chain([&MORE_COMMANDS, &RUN_COMMAND]) {
        assert!(names.contains(name), "{name}");
    }

    // Tools and list together are all that agents may use.
    let (list, err) = call(&mut s, MORE_COMMANDS, &json!({}));
    assert!(!err, "{list}");
    let list = list["commands"].as_array().unwrap();
    let allowed = |p: &Policy| !matches!(p, Policy::PeopleOnly(_));
    let all = COMMANDS.iter().filter(|(_, p)| allowed(p)).count();
    assert_eq!(list.len() + MAIN_COMMANDS.len(), all);
    assert!(list.iter().all(|c| c["command"] != "trust_approve"));

    let (more, _) = call(&mut s, MORE_COMMANDS, &json!({"names":["count_words"]}));
    assert!(more["commands"][0]["arguments"]["properties"]["text"].is_object());
    let (_, err) = call(&mut s, MORE_COMMANDS, &json!({"names":["trust_approve"]}));
    assert!(err);

    let run = |s: &mut Server, args: Value| call(s, RUN_COMMAND, &args);
    let (words, err) = run(
        &mut s,
        json!({"command":"count_words","arguments":{"text":"one two"}}),
    );
    assert!(!err && words["kind"] != "error", "{words}");
    // The gates and the log are those of the command.
    let (a, err) = run(&mut s, json!({"command":"trust_approve_all"}));
    assert!(err && a["message"].as_str().unwrap().contains("not offered"));
    let (_, err) = run(
        &mut s,
        json!({"command":"state","arguments":{"cmd":"trust_approve_all"}}),
    );
    assert!(err);
    let (a, err) = run(&mut s, json!({"command":"calc_add_sheet","name":"X"}));
    assert!(err && a["message"].as_str().unwrap().contains("in arguments"));
    let outside = d.outside.join("leak.dgd");
    let (_, err) = run(
        &mut s,
        json!({"command":"save_as","arguments":{"file":outside.to_string_lossy()}}),
    );
    assert!(err && !outside.exists());
    let (log, _) = run(&mut s, json!({"command":"agent_log"}));
    assert_eq!(log["entries"][0]["command"], "save_as", "{log}");

    // The two general tools are only there with few.
    let mut s = server(&d);
    let r = send(&mut s, 2, "tools/call", &json!({"name":RUN_COMMAND}));
    assert_eq!(r["error"]["code"], -32602);
}

/// Whether `schema` (a field's) is a plain value, or a list of plain values,
/// with the definitions in `defs`.
fn is_flat(schema: &Value, defs: &Value, in_list: bool) -> bool {
    if schema.get("properties").is_some() || schema["type"] == "object" {
        return false;
    }
    if let Some(name) = schema["$ref"]
        .as_str()
        .and_then(|r| r.strip_prefix("#/$defs/"))
    {
        return is_flat(&defs[name], defs, in_list);
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        if let Some(all) = schema[key].as_array()
            && !all.iter().all(|v| is_flat(v, defs, in_list))
        {
            return false;
        }
    }
    match schema.get("items") {
        Some(items) => !in_list && is_flat(items, defs, true),
        None => true,
    }
}

/// `--tools small`: few tools, short texts, flat inputs; the rest still works.
#[test]
fn small_tools_are_few_short_and_flat() {
    use docugrid_cli::mcp::{MORE_COMMANDS, RUN_COMMAND, SMALL_COMMANDS};
    let d = dirs();
    let mut s = server_with(&d, ToolSet::Small);
    let init = send(&mut s, 1, "initialize", &json!({}));
    let text = init["result"]["instructions"].as_str().unwrap().to_owned();
    assert!(text.starts_with("DocuGrid makes reports. Work in small steps"));
    let tools = s.tools().to_vec();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), SMALL_COMMANDS.len() + 2);
    for name in SMALL_COMMANDS.iter().chain([&MORE_COMMANDS, &RUN_COMMAND]) {
        assert!(names.contains(name), "{name}");
    }
    // All that a small model reads before it starts.
    let size = serde_json::to_string(&tools).unwrap().len() + text.len();
    assert!(size < 16_000, "{size} bytes");
    // run_command's arguments are those of the command it runs.
    for tool in tools.iter().filter(|t| t["name"] != RUN_COMMAND) {
        let schema = &tool["inputSchema"];
        let props = schema["properties"].as_object().unwrap();
        for (field, value) in props {
            assert!(
                is_flat(value, &schema["$defs"], false),
                "{} {field}: {value}",
                tool["name"]
            );
        }
        assert!(
            !props.contains_key("ids") && !props.contains_key("places"),
            "{}",
            tool["name"]
        );
        let description = tool["description"].as_str().unwrap();
        assert!(description.len() < 400, "{}: {description}", tool["name"]);
    }
    // A tool, and a command without one, by run_command.
    let (o, err) = call(&mut s, "outline", &json!({}));
    assert!(!err && o["kind"] == "outline", "{o}");
    let (words, err) = call(
        &mut s,
        RUN_COMMAND,
        &json!({"command":"count_words","arguments":{"text":"one two"}}),
    );
    assert!(!err && words["kind"] != "error", "{words}");
    let (list, _) = call(&mut s, MORE_COMMANDS, &json!({}));
    let list = list["commands"].as_array().unwrap();
    assert!(list.iter().all(|c| c["command"] != "insert"));
    assert!(list.iter().any(|c| c["command"] == "paste"));
}

#[test]
fn bad_messages_get_json_rpc_errors() {
    let d = dirs();
    let mut s = server(&d);
    let r: Value = serde_json::from_str(&s.handle("{not json").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32700);
    let r: Value = serde_json::from_str(&s.handle("[1,2]").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32600);
    let r = send(&mut s, 7, "resources/list", &json!({}));
    assert_eq!(r["error"]["code"], -32601);
}

/// The real program: only protocol lines on standard output.
#[test]
fn the_program_speaks_only_json_rpc() {
    let d = dirs();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dgd"))
        .arg("mcp")
        .arg("--edit")
        .arg(&d.edit)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"state","arguments":{}}}"#,
    ] {
        writeln!(input, "{line}").unwrap();
    }
    drop(input);
    let out = BufReader::new(child.stdout.take().unwrap());
    let lines: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["result"]["protocolVersion"], "2025-11-25");
    assert!(lines[1]["result"]["tools"].as_array().unwrap().len() > 90);
    assert_eq!(lines[2]["result"]["isError"], false);
}
