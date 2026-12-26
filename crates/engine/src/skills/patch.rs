//! Changes the settings of an agent as text, and touches only what is another
//! value afterwards. The rest stays letter by letter: lists in one line, empty
//! lines, a key that is there twice, and the way a number is written.

mod toml;

use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};

pub(crate) use toml::patched_toml;

/// `text` with `new` as its content. `None` if the result would say something
/// else than `new`, or if `text` holds no object.
pub(crate) fn patched(text: &str, new: &Map<String, Value>) -> Option<String> {
    let text = match text.trim().is_empty() {
        true => "{}\n",
        false => text,
    };
    // Now it is known to be JSON, and what follows only has to find the places.
    let old: Value = serde_json::from_str(text).ok()?;
    let new = Value::Object(new.clone());
    let root = Reader { text, at: 0 }.value()?;
    let Kind::Object(members) = &root.kind else {
        return None;
    };
    let is_flat = !members.is_empty() && !text.trim().contains('\n');
    let patch = Patch { text, is_flat };
    let body = patch.value(&root, &old, &new)?;
    let after = format!("{}{body}{}", &text[..root.from], &text[root.to..]);
    let found: Value = serde_json::from_str(&after).ok()?;
    (found == new).then_some(after)
}

/// A value and where it stands.
struct Node {
    from: usize,
    to: usize,
    kind: Kind,
}

enum Kind {
    Plain,
    List(Vec<Node>),
    Object(Vec<Member>),
}

struct Member {
    key: String,
    /// Where the key begins.
    from: usize,
    value: Node,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    /// The next sign after any space.
    fn sign(&mut self) -> Option<u8> {
        let rest = self.text.get(self.at..)?;
        self.at += rest.len() - rest.trim_start().len();
        self.text.as_bytes().get(self.at).copied()
    }

    fn value(&mut self) -> Option<Node> {
        let first = self.sign()?;
        let from = self.at;
        let kind = match first {
            b'{' => Kind::Object(self.members()?),
            b'[' => Kind::List(self.values()?),
            b'"' => {
                self.string()?;
                Kind::Plain
            }
            _ => {
                let rest = self.text.get(from..)?;
                let is_over = |sign: char| ",]}".contains(sign) || sign.is_whitespace();
                self.at += rest.find(is_over).unwrap_or(rest.len());
                Kind::Plain
            }
        };
        let to = self.at;
        Some(Node { from, to, kind })
    }

    /// With its quotation marks.
    fn string(&mut self) -> Option<&str> {
        let from = self.at;
        let mut is_escaped = true;
        for (at, sign) in self.text.get(from..)?.char_indices() {
            if sign == '"' && !is_escaped {
                self.at = from + at + 1;
                return self.text.get(from..self.at);
            }
            is_escaped = sign == '\\' && !is_escaped;
        }
        None
    }

    fn values(&mut self) -> Option<Vec<Node>> {
        let mut values = Vec::new();
        self.at += 1;
        loop {
            match self.sign()? {
                b']' => {
                    self.at += 1;
                    return Some(values);
                }
                b',' => self.at += 1,
                _ => values.push(self.value()?),
            }
        }
    }

    fn members(&mut self) -> Option<Vec<Member>> {
        let mut members = Vec::new();
        self.at += 1;
        loop {
            match self.sign()? {
                b'}' => {
                    self.at += 1;
                    return Some(members);
                }
                b',' => self.at += 1,
                _ => {
                    let from = self.at;
                    let key: String = serde_json::from_str(self.string()?).ok()?;
                    // The colon.
                    self.sign()?;
                    self.at += 1;
                    let value = self.value()?;
                    members.push(Member { key, from, value });
                }
            }
        }
    }
}

struct Patch<'a> {
    text: &'a str,
    /// All of it stands in one line.
    is_flat: bool,
}

/// A part of a list or an object that was there before.
struct Part {
    from: usize,
    to: usize,
    /// `None` if it is taken out.
    text: Option<String>,
}

/// A new part. Those of an object have a key.
type Added<'a> = (Option<&'a String>, &'a Value);

impl Patch<'_> {
    /// The new text of a value.
    fn value(&self, node: &Node, old: &Value, new: &Value) -> Option<String> {
        if old == new {
            return Some(self.text[node.from..node.to].to_owned());
        }
        match (&node.kind, old, new) {
            (Kind::Object(members), Value::Object(old), Value::Object(new)) => {
                self.object(node, members, old, new)
            }
            (Kind::List(nodes), Value::Array(old), Value::Array(new)) => {
                self.list(node, nodes, old, new)
            }
            _ => self.laid_out(new, self.indent_at(node.from)),
        }
    }

    fn object(
        &self,
        node: &Node,
        members: &[Member],
        old: &Map<String, Value>,
        new: &Map<String, Value>,
    ) -> Option<String> {
        let mut parts = Vec::new();
        for (at, Member { key, from, value }) in members.iter().enumerate() {
            let same = members.iter().filter(|other| other.key == *key).count();
            // Of several with the same key, the last one counts.
            let is_last = members[at + 1..].iter().all(|other| other.key != *key);
            let text = match new.get(key) {
                Some(new) if is_last => {
                    let now = self.value(value, old.get(key)?, new)?;
                    Some(format!("{}{now}", &self.text[*from..value.from]))
                }
                Some(_) => Some(self.text[*from..value.to].to_owned()),
                // Without the last one, the one before would count.
                None if same > 1 => return None,
                None => None,
            };
            let (from, to) = (*from, value.to);
            parts.push(Part { from, to, text });
        }
        let added = new.iter().filter(|(key, _)| !old.contains_key(*key));
        let added: Vec<Added> = added.map(|(key, value)| (Some(key), value)).collect();
        self.joined(node, &parts, &added)
    }

    fn list(&self, node: &Node, nodes: &[Node], old: &[Value], new: &[Value]) -> Option<String> {
        let mut parts = Vec::new();
        let mut at = 0;
        for (index, (node, value)) in nodes.iter().zip(old).enumerate() {
            // Then some are taken out, and this one is, unless it is still there.
            let is_shorter = old.len() - index > new.len() - at;
            let text = match new.get(at) {
                Some(new) if new == value || !is_shorter => {
                    at += 1;
                    Some(self.value(node, value, new)?)
                }
                _ => None,
            };
            let (from, to) = (node.from, node.to);
            parts.push(Part { from, to, text });
        }
        let added: Vec<Added> = new[at..].iter().map(|value| (None, value)).collect();
        self.joined(node, &parts, &added)
    }

    /// Puts the parts together again with what stood between them. New ones come
    /// last and stand like the one before them.
    fn joined(&self, node: &Node, parts: &[Part], added: &[Added]) -> Option<String> {
        let mut before = node.from + 1;
        let mut gaps = Vec::new();
        for part in parts {
            gaps.push(&self.text[before..part.from]);
            before = part.to;
        }
        let rest = &self.text[before..node.to - 1];
        let (line_end, own) = (self.line_end(), self.indent_at(node.from));
        let line = format!("{line_end}{own}{}", self.unit());
        let (first, next, rest) = match gaps[..] {
            [] if self.is_flat => (String::new(), ",".to_owned(), String::new()),
            [] => (line.clone(), format!(",{line}"), format!("{line_end}{own}")),
            [only] => (only.to_owned(), format!(",{only}"), rest.to_owned()),
            [first, .., last] => (first.to_owned(), last.to_owned(), rest.to_owned()),
        };
        let mut text = String::new();
        for (part, gap) in parts.iter().zip(gaps) {
            if let Some(part) = &part.text {
                text.push_str(if text.is_empty() { &first } else { gap });
                text.push_str(part);
            }
        }
        for (key, value) in added {
            let gap = if text.is_empty() { &first } else { &next };
            text.push_str(gap);
            // The comma can also stand at the beginning of the line.
            let indent = gap.rsplit_once('\n').map(|(_, line)| space(line));
            if let Some(key) = key {
                text.push_str(&serde_json::to_string(key).ok()?);
                text.push_str(if indent.is_some() { ": " } else { ":" });
            }
            text.push_str(&match indent {
                Some(indent) => self.laid_out(value, indent)?,
                None => serde_json::to_string(value).ok()?,
            });
        }
        if !text.is_empty() {
            text.push_str(&rest);
        }
        let (open, close) = (&self.text[node.from..=node.from], node.to - 1);
        Some(format!("{open}{text}{}", &self.text[close..node.to]))
    }

    /// Over several lines, all but the first one set in by `indent`.
    fn laid_out(&self, value: &Value, indent: &str) -> Option<String> {
        let mut bytes = Vec::new();
        let format = PrettyFormatter::with_indent(self.unit().as_bytes());
        value
            .serialize(&mut Serializer::with_formatter(&mut bytes, format))
            .ok()?;
        let text = String::from_utf8(bytes).ok()?;
        Some(text.replace('\n', &format!("{}{indent}", self.line_end())))
    }

    fn line_end(&self) -> &'static str {
        if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// By how much each level is set in.
    fn unit(&self) -> &str {
        let mut lines = self.text.lines();
        let first = lines.find(|line| line.starts_with([' ', '\t']));
        first.map_or("  ", space)
    }

    /// By how much the line of this place is set in.
    fn indent_at(&self, at: usize) -> &str {
        let line = self.text[..at].rsplit('\n').next();
        line.map_or("", space)
    }
}

/// The space at the beginning of a line.
fn space(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

#[cfg(test)]
mod tests;
