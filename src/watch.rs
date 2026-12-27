//! How the person's nodes are, and what is worth a warning. Plain rules: no
//! model runs for it, and each warning is given once until it is over.
use crate::clock::MINUTE;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What she heard longer ago than this says nothing about now.
const FRESH: i64 = 5 * MINUTE;
const GB: f64 = (1u64 << 30) as f64;

/// What she can warn about: its name, and what it is called on her page.
pub const KINDS: [(&str, &str); 4] = [
    ("disk", "A drive is nearly full"),
    ("memory", "Memory stays full"),
    ("heat", "A graphics card stays hot"),
    ("away", "A node goes offline"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Bad,
    /// Neither: a warning is not given, and one that was given stands.
    Between,
    Fine,
}

/// Bad from one figure on and fine again only from another, so that a value
/// going back and forth does not warn every time.
fn how(value: f64, fine: f64, bad: f64) -> How {
    if value >= bad {
        How::Bad
    } else if value < fine {
        How::Fine
    } else {
        How::Between
    }
}

struct Look {
    kind: &'static str,
    key: String,
    how: How,
    /// How long it has to last.
    lasts: i64,
    say: String,
}

pub struct Warning {
    pub kind: &'static str,
    pub key: String,
    pub say: String,
}

#[derive(Default)]
pub struct Watch {
    nodes: Vec<Value>,
    heard: i64,
    bad_since: BTreeMap<String, i64>,
}

fn name(node: &Value) -> &str {
    node["name"].as_str().unwrap_or("A node")
}

/// Used and total memory, in bytes.
fn memory(node: &Value) -> Option<(f64, f64)> {
    let total = node["ram_total_bytes"]
        .as_f64()
        .filter(|total| *total > 0.0)?;
    Some((node["ram_used_bytes"].as_f64()?, total))
}

fn list<'a>(node: &'a Value, what: &str) -> impl Iterator<Item = &'a Value> {
    node[what].as_array().into_iter().flatten()
}

/// Name, free and total bytes of each drive.
fn disks(node: &Value) -> impl Iterator<Item = (&str, f64, f64)> {
    list(node, "disks").filter_map(|disk| {
        let total = disk["total_bytes"].as_f64().filter(|total| *total > 0.0)?;
        Some((disk["name"].as_str()?, disk["free_bytes"].as_f64()?, total))
    })
}

fn looks(node: &Value) -> Vec<Look> {
    let (id, name) = (node["node"].as_str().unwrap_or_default(), name(node));
    let on = node["connected"] == true;
    let mut looks = vec![Look {
        kind: "away",
        key: format!("away {id}"),
        how: if on { How::Fine } else { How::Bad },
        lasts: 5 * MINUTE,
        say: format!("Heads up: {name} went offline."),
    }];
    if !on {
        // Its last figures say nothing about now.
        return looks;
    }
    for (disk, free, total) in disks(node) {
        // A share alone would complain about large drives with much room.
        let used = |gb: f64, share: f64| free < gb * GB && free < share * total;
        looks.push(Look {
            kind: "disk",
            key: format!("disk {id} {disk}"),
            how: match (used(10.0, 0.10), used(15.0, 0.15)) {
                (true, _) => How::Bad,
                (_, true) => How::Between,
                _ => How::Fine,
            },
            lasts: 0,
            say: format!(
                "Heads up: {disk} on {name} is nearly full, {:.1} GB free.",
                free / GB
            ),
        });
    }
    if let Some((used, total)) = memory(node) {
        let percent = used / total * 100.0;
        looks.push(Look {
            kind: "memory",
            key: format!("memory {id}"),
            how: how(percent, 85.0, 92.0),
            lasts: 10 * MINUTE,
            say: format!(
                "Heads up: memory on {name} has been nearly full for a while, {percent:.0}%."
            ),
        });
    }
    let hottest = list(node, "gpus").filter_map(|card| card["temp_c"].as_f64());
    if let Some(degrees) = hottest.reduce(f64::max) {
        looks.push(Look {
            kind: "heat",
            key: format!("heat {id}"),
            how: how(degrees, 80.0, 87.0),
            lasts: 5 * MINUTE,
            say: format!(
                "Heads up: the graphics card of {name} has been hot for a while, {degrees:.0} °C."
            ),
        });
    }
    looks
}

impl Watch {
    pub fn hear(&mut self, nodes: &Value, now: i64) {
        self.nodes = nodes.as_array().cloned().unwrap_or_default();
        self.nodes.sort_by(|a, b| name(a).cmp(name(b)));
        if now - self.heard > FRESH {
            // She was not looking, so nothing is known to have lasted.
            self.bad_since.clear();
        }
        self.heard = now;
        for look in self.nodes.iter().flat_map(looks) {
            if look.how == How::Bad {
                self.bad_since.entry(look.key).or_insert(now);
            } else {
                self.bad_since.remove(&look.key);
            }
        }
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// What to warn about now, and which earlier warnings are over.
    pub fn news(&self, warned: &BTreeSet<String>) -> (Vec<Warning>, Vec<String>) {
        let (mut new, mut over) = (vec![], vec![]);
        for look in self.nodes.iter().flat_map(looks) {
            if warned.contains(&look.key) {
                if look.how == How::Fine {
                    over.push(look.key);
                }
                continue;
            }
            let lasted = self.bad_since.get(&look.key);
            if lasted.is_some_and(|since| self.heard - since >= look.lasts) {
                new.push(Warning {
                    kind: look.kind,
                    key: look.key,
                    say: look.say,
                });
            }
        }
        (new, over)
    }

    /// Each node's name and how it is, in words.
    pub fn words(&self, now: i64) -> Vec<(String, String, String)> {
        if now - self.heard > FRESH {
            return vec![];
        }
        let words = self.nodes.iter().map(|node| {
            let id = node["node"].as_str().unwrap_or_default().to_owned();
            (id, name(node).to_owned(), words(node))
        });
        words.collect()
    }
}

/// What the computer is, which does not change.
fn hardware(node: &Value) -> String {
    let made = &node["hardware"];
    let mut parts = vec![];
    if let Some(cpu) = made["cpu_name"].as_str() {
        let threads = made["cpu_cores"].as_u64();
        let threads = threads.map_or(String::new(), |n| format!(" with {n} threads"));
        parts.push(format!("processor {}{threads}", cpu.trim()));
    }
    // The first name is missing from an eef before 0.5.0-alpha.41.
    let card = made["gpu_model"].as_str().filter(|name| !name.is_empty());
    let cards = list(node, "gpus").filter_map(|card| card["name"].as_str());
    let cards = card.map_or(cards.collect::<Vec<_>>().join(", "), str::to_owned);
    if !cards.is_empty() {
        parts.push(format!("graphics card {cards}"));
    }
    for screen in list(made, "displays") {
        if let (Some(w), Some(h)) = (screen["width"].as_u64(), screen["height"].as_u64()) {
            let hz = screen["refresh_hz"].as_u64();
            let hz = hz.map_or(String::new(), |hz| format!(" at {hz} Hz"));
            parts.push(format!("screen {w} x {h}{hz}"));
        }
    }
    if let Some(system) = made["platform"].as_str() {
        parts.push(format!("system {system}"));
    }
    parts.join("; ")
}

/// Why it went or is about to, as it said itself.
fn leaving(node: &Value) -> Option<&'static str> {
    Some(match node["leaving"].as_str()? {
        "restart" => "restarting eef, back in a moment",
        "update" => "restarting to update eef, back in a moment",
        "stop" => "eef was closed there",
        "computer" => "the whole computer is restarting",
        "windows" => "the computer was shut down or restarted",
        _ => return None,
    })
}

fn words(node: &Value) -> String {
    if node["connected"] != true {
        let why = leaving(node).map_or(String::new(), |why| format!(" ({why})"));
        return format!("offline{why}");
    }
    let mut parts = vec!["online".to_owned()];
    if node["leaving"] == "computer" {
        parts.push("restarts very soon".into());
    }
    if let Some(cpu) = node["cpu"].as_f64() {
        parts.push(format!("CPU {:.0}%", cpu * 100.0));
    }
    if let Some((used, total)) = memory(node) {
        parts.push(format!(
            "memory {:.0}% used ({:.1} of {:.0} GB free)",
            used / total * 100.0,
            (total - used) / GB,
            total / GB
        ));
    }
    for card in list(node, "gpus") {
        if let Some(percent) = card["util_percent"].as_f64() {
            parts.push(format!("graphics card {percent:.0}%"));
        }
        if let (Some(used), Some(total)) = (
            card["vram_used_mb"].as_f64(),
            card["vram_total_mb"].as_f64(),
        ) {
            let (used, total) = (used / 1024.0, total / 1024.0);
            parts.push(format!("graphics memory {used:.1} of {total:.0} GB"));
        }
        if let Some(degrees) = card["temp_c"].as_f64() {
            parts.push(format!("{degrees:.0} °C"));
        }
    }
    let made = hardware(node);
    if !made.is_empty() {
        parts.push(format!("made of: {made}"));
    }
    for (disk, free, total) in disks(node) {
        parts.push(format!(
            "drive {disk} {:.1} of {:.0} GB free",
            free / GB,
            total / GB
        ));
    }
    parts.join(", ")
}

#[cfg(test)]
#[test]
fn what_a_node_is_made_of_is_said() {
    let node = serde_json::json!({"connected": true, "gpus": [{"name": "Card 4050"}],
        "hardware": {"cpu_name": "Chip 5 ", "cpu_cores": 8, "gpu_model": "", "platform": "windows",
            "displays": [{"width": 1920, "height": 1080, "refresh_hz": 60}]}});
    assert_eq!(
        words(&node),
        "online, made of: processor Chip 5 with 8 threads; graphics card Card 4050; \
         screen 1920 x 1080 at 60 Hz; system windows"
    );
    let old = serde_json::json!({"connected": true});
    assert_eq!(words(&old), "online");
    let gone = serde_json::json!({"connected": false, "leaving": "update"});
    assert_eq!(
        words(&gone),
        "offline (restarting to update eef, back in a moment)"
    );
    let soon = serde_json::json!({"connected": true, "leaving": "computer"});
    assert_eq!(words(&soon), "online, restarts very soon");
}
