//! eve's only way out of her sandbox: lines of JSON to and from eefn
//! (docs/MODULE-LINK.md in eef).
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

pub trait Eef {
    /// Ask and wait for the answer.
    fn call(&mut self, call: &str, params: Value) -> Result<Value, String>;
    /// Ask, and hear the answer later as a line with this id.
    fn begin(&mut self, call: &str, params: Value) -> Result<u64, String>;
}

pub struct Line {
    last: u64,
    from: Receiver<Value>,
    /// What came while she waited for something else.
    waiting: VecDeque<Value>,
}

impl Line {
    pub fn open() -> Self {
        let (sender, from) = channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(line) => {
                        if sender.send(line).is_err() {
                            return;
                        }
                    }
                    Err(_) => eprintln!("eefn sent a line that is not JSON"),
                }
            }
        });
        Self {
            last: 0,
            from,
            waiting: VecDeque::new(),
        }
    }

    /// Wait for whatever happens next; none when eefn closed the line. With a
    /// time, that it is over happens too.
    pub fn next(&mut self, within: Option<Duration>) -> Option<Value> {
        if let Some(waited) = self.waiting.pop_front() {
            return Some(waited);
        }
        let Some(within) = within else {
            return self.from.recv().ok();
        };
        match self.from.recv_timeout(within) {
            Err(RecvTimeoutError::Timeout) => Some(json!({"event": "later"})),
            line => line.ok(),
        }
    }
}

/// What a line with an id says.
pub fn answer(line: &Value) -> Result<Value, String> {
    match line["error"].as_str() {
        Some(error) => Err(error.into()),
        None => Ok(line["result"].clone()),
    }
}

impl Eef for Line {
    fn begin(&mut self, call: &str, params: Value) -> Result<u64, String> {
        self.last += 1;
        let line = json!({"id": self.last, "call": call, "params": params});
        let mut out = std::io::stdout().lock();
        writeln!(out, "{line}")
            .and_then(|()| out.flush())
            .map_err(|error| format!("the line to eefn is closed: {error}"))?;
        Ok(self.last)
    }

    fn call(&mut self, call: &str, params: Value) -> Result<Value, String> {
        let id = self.begin(call, params)?;
        loop {
            let line = self
                .from
                .recv()
                .map_err(|_| "the line to eefn is closed".to_owned())?;
            if line["id"] == id {
                return answer(&line);
            }
            self.waiting.push_back(line);
        }
    }
}
