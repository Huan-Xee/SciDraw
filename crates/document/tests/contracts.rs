//! Exercise the unchanged Node contract suites through the Rust engine. No
//! application data directories, sockets, or native GUI are used.
use scidraw_document::{Engine, Services};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;

struct Host {
    output: RefCell<ChildStdin>,
    input: RefCell<BufReader<ChildStdout>>,
    now: Cell<u64>,
}

impl Host {
    fn read(&self) -> Option<Value> {
        let mut line = String::new();
        let n = self.input.borrow_mut().read_line(&mut line).unwrap();
        (n != 0).then(|| serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}")))
    }
    fn send(&self, message: Value) {
        writeln!(self.output.borrow_mut(), "{message}").unwrap();
    }
    fn service(&self, message: Value) -> Value {
        self.send(message);
        self.read().expect("missing Node reply")
    }
}

struct Callbacks(Rc<Host>);

impl Services for Callbacks {
    fn now_ms(&self) -> u64 {
        self.0.now.get()
    }
    fn journal(&self, doc: &Value) -> bool {
        self.0.service(json!({"kind":"journal","doc":doc})) == true
    }
    fn check(&self, scene: &Value) -> Value {
        self.0.service(json!({"kind":"check","scene":scene}))
    }
}

fn suite(name: &str) {
    let mut child = Command::new("node")
        .args(["tests/contracts.cjs", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Node.js is required for contract tests");
    let host = Rc::new(Host {
        input: RefCell::new(BufReader::new(child.stdout.take().unwrap())),
        output: RefCell::new(child.stdin.take().unwrap()),
        now: Cell::new(0),
    });
    let mut engines = HashMap::new();
    while let Some(mut message) = host.read() {
        let engine = engines
            .entry(message["host"].as_u64().unwrap())
            .or_insert_with(|| Engine::new(Callbacks(Rc::clone(&host))));
        host.now.set(message["now"].as_u64().unwrap());
        let value = engine.call(message["input"].take());
        host.send(json!({"kind":"return","value":value}));
    }
    assert!(
        child.wait().unwrap().success(),
        "{name} contract suite failed"
    );
    assert!(!engines.is_empty(), "suite did not invoke the Rust engine");
}

#[test]
fn document() {
    suite("document");
}
#[test]
fn library() {
    suite("library");
}
