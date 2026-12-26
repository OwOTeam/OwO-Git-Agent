//! What a script of Codex calls. Its newer versions let the model write a few
//! lines of JavaScript, such as `await tools.exec_command({"cmd": "ls"})`, in
//! place of naming one tool. Such a script only says what was meant to run, so
//! this reads what stands there literally and leaves out the rest.

use serde_json::{Map, Value};

/// Lists in lists are followed so far.
const DEEPEST: usize = 16;
/// So many calls of one script are read.
const MOST: usize = 64;

/// After one of these words, nobody can say any more what runs.
const TURNS: &[&str] = &[
    "if", "else", "for", "while", "do", "switch", "try", "catch", "function", "class", "return",
    "throw", "break", "continue", "exit",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub tool: String,
    /// `Null` for whatever is not written down literally, such as a variable.
    pub input: Value,
    /// Nothing in front of it can keep it from running.
    pub sure: bool,
}

/// In the order in which they stand there.
pub fn calls(source: &str) -> Vec<Call> {
    let mut text = Text(source);
    let mut calls = Vec::new();
    let (mut certain, mut depth) = (true, 0_usize);
    // How deep the statement stands whose rest may not run.
    let mut maybe: Option<usize> = None;
    let mut before = ';';
    while let Some(next) = text.next_sign() {
        match next {
            '"' | '\'' | '`' => {
                text.string();
            }
            '/' if starts_pattern(before) => text.pattern(),
            _ if is_name(next) => {
                let name = text.name();
                let is_own = before != '.';
                let tool = (is_own && name == "tools").then(|| text.tool());
                if let Some(tool) = tool.flatten() {
                    depth += 1;
                    calls.push(Call {
                        tool: tool.to_owned(),
                        // The scan goes on inside: there can be more calls.
                        input: Text(text.0).value(0),
                        sure: certain && maybe.is_none(),
                    });
                    if calls.len() == MOST {
                        break;
                    }
                    before = '(';
                    continue;
                }
                certain &= !(is_own && TURNS.contains(&name));
            }
            _ => {
                match next {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => {
                        depth = depth.saturating_sub(1);
                        maybe = maybe.filter(|at| depth >= *at);
                    }
                    ';' => maybe = maybe.filter(|at| depth > *at),
                    _ if text.chooses() => maybe = maybe.or(Some(depth)),
                    _ => {}
                }
                text.take();
            }
        }
        before = next;
    }
    calls
}

/// A division follows a name, a number or a bracket that ends.
fn starts_pattern(before: char) -> bool {
    !(is_name(before) || matches!(before, ')' | ']' | '"' | '\'' | '`' | '.'))
}

fn is_name(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '$')
}

/// What is left of a script.
struct Text<'a>(&'a str);

impl<'a> Text<'a> {
    fn peek(&self) -> Option<char> {
        self.0.chars().next()
    }

    fn take(&mut self) -> Option<char> {
        let next = self.peek()?;
        self.0 = &self.0[next.len_utf8()..];
        Some(next)
    }

    fn skip(&mut self, what: &str) -> bool {
        let rest = self.0.strip_prefix(what);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    /// Behind spaces and comments.
    fn next_sign(&mut self) -> Option<char> {
        loop {
            self.0 = self.0.trim_start();
            let end = if self.0.starts_with("//") {
                self.0.find('\n')
            } else if self.0.starts_with("/*") {
                self.0.find("*/").map(|at| at + 2)
            } else {
                return self.peek();
            };
            self.0 = &self.0[end.unwrap_or(self.0.len())..];
        }
    }

    fn name(&mut self) -> &'a str {
        let end = self.0.find(|letter| !is_name(letter));
        let (name, rest) = self.0.split_at(end.unwrap_or(self.0.len()));
        self.0 = rest;
        name
    }

    /// The name in `.name(`. Nothing is taken if something else stands there.
    fn tool(&mut self) -> Option<&'a str> {
        let mut ahead = Text(self.0.strip_prefix('.')?);
        let name = ahead.name();
        if name.is_empty() || !ahead.skip("(") {
            return None;
        }
        self.0 = ahead.0;
        Some(name)
    }

    /// Whether what follows only runs in some cases, or later.
    fn chooses(&self) -> bool {
        let is_question = self.0.starts_with('?') && !self.0.starts_with("?.");
        is_question
            || ["=>", "&&", "||"]
                .iter()
                .any(|sign| self.0.starts_with(sign))
    }

    /// A pattern such as `/["']/`, whose quotes begin no text.
    fn pattern(&mut self) {
        self.take();
        let mut is_choice = false;
        while let Some(next) = self.take() {
            match next {
                '\\' => {
                    self.take();
                }
                '[' => is_choice = true,
                ']' => is_choice = false,
                '\n' => return,
                '/' if !is_choice => return,
                _ => {}
            }
        }
    }

    /// `None` if parts of it are only known when it runs.
    fn string(&mut self) -> Option<String> {
        match self.take()? {
            '`' => self.template(),
            quote => self.quoted(quote),
        }
    }

    fn quoted(&mut self, quote: char) -> Option<String> {
        let mut text = String::new();
        loop {
            match self.take()? {
                next if next == quote => return Some(text),
                '\\' => text.extend(self.escaped()?),
                // It ends with its line, and so does a mistake.
                '\n' => return None,
                next => text.push(next),
            }
        }
    }

    /// Expressions can hold templates, which can hold expressions.
    fn template(&mut self) -> Option<String> {
        let (mut text, mut is_plain) = (String::new(), true);
        let mut open = vec!['`'];
        while let Some(inside) = open.last() {
            let in_text = *inside == '`';
            match self.take()? {
                '`' if in_text => {
                    open.pop();
                }
                '\\' if in_text => text.extend(self.escaped()?),
                '$' if in_text && self.skip("{") => {
                    is_plain = false;
                    open.push('{');
                }
                next if in_text => {
                    if is_plain {
                        text.push(next);
                    }
                }
                next @ ('{' | '`') => open.push(next),
                '}' => {
                    open.pop();
                }
                quote @ ('"' | '\'') => {
                    self.quoted(quote);
                }
                _ => {}
            }
        }
        is_plain.then_some(text)
    }

    /// Behind a backslash. The outer `None` is the end of the script, the inner
    /// one a line that goes on.
    fn escaped(&mut self) -> Option<Option<char>> {
        let letter = match self.take()? {
            '\n' => return Some(None),
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            'x' => self.code(2).and_then(char::from_u32).unwrap_or('\u{fffd}'),
            'u' => self.unicode(),
            other => other,
        };
        Some(Some(letter))
    }

    fn code(&mut self, digits: usize) -> Option<u32> {
        let (code, rest) = self.0.split_at_checked(digits)?;
        let code = u32::from_str_radix(code, 16).ok()?;
        self.0 = rest;
        Some(code)
    }

    /// The part behind `\u`. Rarer letters are written as two of them.
    fn unicode(&mut self) -> char {
        let code = if self.skip("{") {
            let digits = self.0.find('}').unwrap_or(0);
            let code = self.code(digits);
            self.skip("}");
            code
        } else {
            self.code(4)
        };
        let is_first = code.is_some_and(|code| (0xd800..0xdc00).contains(&code));
        let second = (is_first && self.skip("\\u"))
            .then(|| self.code(4))
            .flatten();
        let code = match (code, second) {
            (Some(first), Some(second)) if (0xdc00..0xe000).contains(&second) => {
                Some(0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00))
            }
            _ => code,
        };
        code.and_then(char::from_u32).unwrap_or('\u{fffd}')
    }

    /// One that stands there literally. Parts that do not are `Null`.
    fn value(&mut self, depth: usize) -> Value {
        let found = match self.next_sign() {
            Some('"' | '\'' | '`') => self.string().map_or(Value::Null, Value::String),
            Some('{') if depth < DEEPEST => self.object(depth),
            Some('[') if depth < DEEPEST => self.list(depth),
            _ => match self.name() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                number => number.parse::<i64>().map_or(Value::Null, Value::from),
            },
        };
        if self.ends() {
            return found;
        }
        // Such as `"ls " + folder`.
        self.pass();
        Value::Null
    }

    fn ends(&mut self) -> bool {
        matches!(self.next_sign(), None | Some(',' | ')' | ']' | '}'))
    }

    /// To the end of a value.
    fn pass(&mut self) {
        let mut depth = 0_usize;
        while let Some(next) = self.next_sign() {
            match next {
                ',' if depth == 0 => return,
                ')' | ']' | '}' if depth == 0 => return,
                ')' | ']' | '}' => depth -= 1,
                '(' | '[' | '{' => depth += 1,
                '"' | '\'' | '`' => {
                    self.string();
                    continue;
                }
                _ => {}
            }
            self.take();
        }
    }

    fn list(&mut self, depth: usize) -> Value {
        self.take();
        let mut list = Vec::new();
        loop {
            match self.next_sign() {
                Some(',') => {
                    self.take();
                }
                Some(']') => {
                    self.take();
                    return Value::Array(list);
                }
                None | Some(')' | '}') => return Value::Null,
                _ => list.push(self.value(depth + 1)),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Value {
        self.take();
        let mut fields = Map::new();
        loop {
            let key = match self.next_sign() {
                Some(',') => {
                    self.take();
                    continue;
                }
                Some('}') => {
                    self.take();
                    return Value::Object(fields);
                }
                None | Some(')' | ']') => return Value::Null,
                Some('"' | '\'') => self.string(),
                Some(next) if is_name(next) => Some(self.name().to_owned()),
                // Such as `...rest`, or a name that is worked out.
                _ => None,
            };
            let is_told = self.next_sign() == Some(':') && self.skip(":");
            match key {
                Some(key) if is_told => {
                    let value = self.value(depth + 1);
                    fields.insert(key, value);
                }
                _ => self.pass(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
