//! The examples of Help ▸ Functions: each row's `example → result` runs through Simplify on the
//! headless MCP server with the real engine and gives exactly the stated result.

mod mcp_server;
use mcp_server::Server;

use acas_commands::functions_page;
use serde_json::json;

#[test]
fn every_example_of_the_functions_page_gives_its_stated_result() {
    let mut server = Server::spawn(&[]);
    server.handshake();
    // The functions page shows word-mode signatures, and chi(...) is a function call only in
    // word mode, so the examples run with input_mode = word.
    let reply = server.request(
        2,
        "tools/call",
        json!({"name": "set_setting", "arguments": {"name": "input_mode", "value": "word"}}),
    );
    assert_ne!(reply["result"]["isError"], json!(true), "{reply}");
    let mut wrong = Vec::new();
    let mut count = 0;
    for (id, row) in (3_i64..).zip(functions_page().sections.iter().flat_map(|s| &s.rows)) {
        let (example, expected) = row
            .detail
            .split_once(" → ")
            .unwrap_or_else(|| panic!("`example → result` expected: {row:?}"));
        let reply = server.request(
            id,
            "tools/call",
            json!({"name": "simplify", "arguments": {"expr": example}}),
        );
        let text = reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        if reply["result"]["isError"] == json!(true) || text != expected {
            wrong.push(format!("{example} → {expected}, the engine says: {text}"));
        }
        count += 1;
    }
    let (code, _) = server.finish();
    assert_eq!(code, Some(0));
    assert!(count > 0, "the functions page has no rows");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
