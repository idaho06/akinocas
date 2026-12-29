//! The problems of Wester's review of computer algebra systems on sets, numbers, combinatorics
//! and number theory (B to G), algebra (H), trigonometry, special functions, complex numbers
//! and zero equivalence (I to L), equations (M), inequalities (N), vectors and matrices (O and
//! P), sums and products (R and S), calculus (T to X), transforms (Y)
//! and recurrences and differential equations (Z), run through the headless MCP server with the real engine.
//!
//! A case is a list of tool calls in a fresh session; the reply of the last one is graded. `expect`
//! is the correct answer in canonical text, one line per result, in any order. A case the engine
//! does not answer correctly also has `known`, which pins the reply it gets, so that any change
//! fails the test. `remarks` pins the `warning:` and `note:` lines where the answer depends on them.
//! A case that AkinoCAS has no notation or command for has `missing` with what it lacks, and one
//! whose source states no problem has `no_problem`.
//!
//! The tally counts problems, the part of an id before `-`. The cases of a problem are the
//! questions it asks, and it passes when all of them do. A `workaround` is a rewording that a user
//! has to find, so a problem that only it answers counts as `by_steps`. An `extra` case asks
//! something beside the problem and is not counted.
//!
//! `WESTER_PRINT=1` prints every reply. `WESTER_WINDOW=<seconds>` runs the cases one after another
//! in one window, pausing that long on each; the run ends when the window is closed.

mod mcp_server;
use mcp_server::Server;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const SECTIONS: [&str; 8] = [
    include_str!("wester/numbers.json"),
    include_str!("wester/trigonometry.json"),
    include_str!("wester/algebra.json"),
    include_str!("wester/equations.json"),
    include_str!("wester/calculus.json"),
    include_str!("wester/sums.json"),
    include_str!("wester/matrices.json"),
    include_str!("wester/transforms.json"),
];

/// The time limit of one engine job.
const TIME_LIMIT_MS: u64 = 10_000;

/// A server session with its own request ids.
struct Chat {
    server: Server,
    next_id: i64,
}

impl Chat {
    fn start(mut server: Server) -> Self {
        server.handshake();
        Self { server, next_id: 2 }
    }

    /// One tool call: the reply's text, or `Err` with the error's.
    fn tool(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let response = self.server.request(
            self.next_id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        );
        self.next_id += 1;
        let failed =
            response["result"]["isError"] == json!(true) || response.get("error").is_some();
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .or_else(|| response["error"]["message"].as_str())
            .unwrap_or_default()
            .to_owned();
        if failed { Err(text) } else { Ok(text) }
    }

    fn finish(mut self) {
        assert_eq!(self.server.finish().0, Some(0));
    }

    /// The result lines of the last call, sorted, and the warnings and notes apart. An error is
    /// a line that starts with `error: `.
    fn run(&mut self, calls: &[Value]) -> (Vec<String>, Vec<String>) {
        let mut reply = String::new();
        for call in calls {
            let tool = call[0].as_str().expect("a tool name");
            let mut arguments = call[1].clone();
            if !matches!(
                tool,
                "declare"
                    | "declare_function"
                    | "declare_matrix"
                    | "declare_vector"
                    | "define"
                    | "set_setting"
                    | "library"
            ) {
                arguments["time_limit_ms"] = json!(TIME_LIMIT_MS);
            }
            match self.tool(tool, arguments) {
                Ok(text) => reply = text,
                Err(text) => {
                    reply = format!("error: {text}");
                    break;
                }
            }
        }
        let (mut remarks, mut results): (Vec<String>, Vec<String>) = reply
            .lines()
            .map(str::to_owned)
            .partition(|line| line.starts_with("warning:") || line.starts_with("note:"));
        results.sort();
        remarks.sort();
        (results, remarks)
    }
}

fn lines(value: &Value) -> Vec<String> {
    let mut lines: Vec<String> = value
        .as_array()
        .expect("a list of lines")
        .iter()
        .map(|line| line.as_str().expect("a line").to_owned())
        .collect();
    lines.sort();
    lines
}

/// What the cases of one problem came to.
#[derive(Default)]
struct Problem {
    /// The outcome of each question.
    questions: Vec<String>,
    worked_around: bool,
}

impl Problem {
    fn outcome(&self) -> &str {
        match self.questions.iter().find(|outcome| *outcome != "pass") {
            None => "pass",
            Some(_) if self.worked_around => "by_steps",
            Some(outcome) => outcome,
        }
    }
}

/// The number of problems with each outcome, by section and in all.
fn report(problems: &BTreeMap<String, Problem>) {
    let mut sections: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for (id, problem) in problems {
        let section = id.trim_end_matches(|c: char| !c.is_ascii_uppercase());
        for name in [section, "all"] {
            let tally = sections.entry(name).or_default();
            *tally.entry(problem.outcome()).or_default() += 1;
        }
    }
    for (section, tally) in sections {
        println!("{section}: {tally:?}");
    }
}

#[test]
#[ignore = "a survey of the engine, run with `just wester`"]
fn wester_problems_give_the_recorded_answers() {
    // The recorded answers hold for an optimised engine: unoptimised, some jobs pass the limit.
    if cfg!(debug_assertions) {
        println!("skipped in a debug build, run `just wester`");
        return;
    }
    let print = std::env::var_os("WESTER_PRINT").is_some();
    let mut problems: BTreeMap<String, Problem> = BTreeMap::new();
    let mut failures = Vec::new();
    let pause = std::env::var("WESTER_WINDOW")
        .ok()
        .map(|seconds| Duration::from_secs_f64(seconds.parse().expect("a number of seconds")));
    let mut window = pause.map(|_| Chat::start(Server::spawn_windowed()));
    for section in SECTIONS {
        let cases: Vec<Value> = serde_json::from_str(section).expect("a list of cases");
        for case in cases {
            let id = case["id"].as_str().expect("an id");
            let problem = problems
                .entry(id.split('-').next().expect("a problem").to_owned())
                .or_default();
            let unrun = ["missing", "no_problem"]
                .into_iter()
                .find(|key| case.get(key).is_some());
            if let Some(outcome) = unrun {
                problem.questions.push(outcome.to_owned());
                continue;
            }
            let expect = lines(&case["expect"]);
            let calls = case["calls"].as_array().expect("calls");
            let mut headless = None;
            let chat = match &mut window {
                Some(chat) => {
                    chat.tool("reset", json!({})).expect("reset");
                    let real = json!({"name": "domain", "value": "real"});
                    chat.tool("set_setting", real).expect("the real domain");
                    chat
                }
                None => headless.insert(Chat::start(Server::spawn(&[]))),
            };
            let started = Instant::now();
            let (results, remarks) = chat.run(calls);
            if print {
                let seconds = started.elapsed().as_secs_f64();
                println!("{id} ({seconds:.1} s): {results:?} {remarks:?}");
            }
            let known = case.get("known");
            let outcome = match known {
                Some(known) => known["outcome"].as_str().expect("an outcome"),
                None => "pass",
            };
            let pinned = known.map_or_else(|| expect.clone(), |known| lines(&known["reply"]));
            let warned = case
                .get("remarks")
                .is_none_or(|expected| lines(expected) == remarks);
            let kept = results == pinned && warned;
            let counted = if kept { outcome } else { "changed" };
            if case.get("workaround").is_some() {
                problem.worked_around |= counted == "pass";
            } else if case.get("extra").is_none() {
                problem.questions.push(counted.to_owned());
            }
            if let (Some(chat), Some(pause)) = (&mut window, pause) {
                let title = json!({"expr": format!("\"## {id}: {counted}")});
                chat.tool("append", title).expect("a comment");
                std::thread::sleep(pause);
            }
            if let Some(chat) = headless {
                chat.finish();
            }
            if !kept {
                let now = if results == expect {
                    " (now correct)"
                } else {
                    ""
                };
                failures.push(format!(
                    "{id}{now}\n  recorded: {pinned:?}\n  reply:    {results:?} {remarks:?}"
                ));
            }
        }
    }
    report(&problems);
    if let Some(chat) = window {
        println!("close the window to end the run");
        chat.finish();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
