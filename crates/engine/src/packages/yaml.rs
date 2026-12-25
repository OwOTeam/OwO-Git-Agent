//! The part of YAML that package managers write and that people use in a
//! `pubspec.yaml`: names with values, lists, both also in brackets, and texts
//! with and without quotes.
//!
//! Names for values (`&a`, `*a`) and types (`!a`) are refused. None of these
//! files needs them, and with names a small file can stand for a huge one.
//! An error is the number of the line that cannot be read.

mod line;

use line::{end_inside, is_blank, is_header, is_item, name, plain, quoted, without_remark};

/// How deep values can be inside each other. Real files have about seven.
const DEEPEST: usize = 40;

const NOTHING: &Yaml = &Yaml::Nothing;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Yaml {
    /// `name:` without a value.
    Nothing,
    /// Numbers and `true` as well, as they are written.
    Text(String),
    List(Vec<Yaml>),
    /// In the order of the file.
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    /// `Nothing` if there is no such name.
    pub fn get(&self, name: &str) -> &Yaml {
        let entry = self.entries().iter().find(|(known, _)| known == name);
        entry.map_or(NOTHING, |(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, Yaml)] {
        match self {
            Yaml::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Yaml] {
        match self {
            Yaml::List(items) => items,
            _ => &[],
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Yaml::Text(text) => Some(text),
            _ => None,
        }
    }

    /// All texts of a list.
    pub fn texts(&self) -> Vec<String> {
        let texts = self.items().iter().filter_map(Yaml::text);
        texts.map(str::to_owned).collect()
    }
}

/// All documents of a file. A line with `---` stands between them.
pub(super) fn read(text: &str) -> Result<Vec<Yaml>, usize> {
    let mut documents = Vec::new();
    let mut lines = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let number = at + 1;
        let marked = line
            .strip_prefix("---")
            .or_else(|| line.strip_prefix("..."));
        if let Some(rest) = marked.filter(|rest| rest.is_empty() || rest.starts_with(' ')) {
            if !is_blank(rest) {
                return Err(number);
            }
            if !lines.is_empty() {
                documents.push(document(std::mem::take(&mut lines))?);
            }
            continue;
        }
        if !is_blank(line) {
            let text = line.trim_start_matches(' ');
            lines.push(Line {
                number,
                indent: line.len() - text.len(),
                text: text.trim_end(),
            });
        }
    }
    if !lines.is_empty() {
        documents.push(document(lines)?);
    }
    Ok(documents)
}

fn document(lines: Vec<Line>) -> Result<Yaml, usize> {
    let mut reader = Reader { lines, at: 0 };
    let value = reader.block(0, 0)?;
    match reader.peek() {
        Some(line) => Err(line.number),
        None => Ok(value),
    }
}

#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    /// Spaces in front of it.
    indent: usize,
    text: &'a str,
}

struct Reader<'a> {
    lines: Vec<Line<'a>>,
    /// The next line.
    at: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<Line<'a>> {
        self.lines.get(self.at).copied()
    }

    /// The number of the line that was taken last.
    fn here(&self) -> usize {
        let last = self.lines.get(self.at.saturating_sub(1));
        last.map_or(1, |line| line.number)
    }

    /// The value that begins with the next line, if this line is far enough to
    /// the right to belong to what is before it.
    fn block(&mut self, least: usize, depth: usize) -> Result<Yaml, usize> {
        let Some(line) = self.peek().filter(|line| line.indent >= least) else {
            return Ok(Yaml::Nothing);
        };
        if depth > DEEPEST {
            return Err(line.number);
        }
        if is_item(line.text) {
            self.list(line.indent, depth)
        } else if line.text.starts_with("? ") || name(line.text).is_some() {
            self.map(line.indent, depth)
        } else {
            self.at += 1;
            self.value(line.text, least, depth)
        }
    }

    fn map(&mut self, indent: usize, depth: usize) -> Result<Yaml, usize> {
        let mut entries = Vec::new();
        while let Some(line) = self.peek().filter(|line| line.indent >= indent) {
            if line.indent > indent {
                return Err(line.number);
            }
            self.at += 1;
            if let Some(long) = line.text.strip_prefix("? ") {
                let Yaml::Text(long) = self.value(long, indent + 1, depth)? else {
                    return Err(line.number);
                };
                entries.push((long, self.value_of_long_name(indent, depth)?));
                continue;
            }
            let (name, rest) = name(line.text).ok_or(line.number)?;
            let value = if !rest.is_empty() {
                self.value(rest, indent + 1, depth)?
            } else if self.is_item_at(indent) {
                // A list does not have to be further to the right.
                self.list(indent, depth + 1)?
            } else {
                self.block(indent + 1, depth + 1)?
            };
            entries.push((name, value));
        }
        Ok(Yaml::Map(entries))
    }

    fn is_item_at(&self, indent: usize) -> bool {
        let next = self.peek();
        next.is_some_and(|line| line.indent == indent && is_item(line.text))
    }

    /// A name that is too long for one line with its value is written as
    /// `? name`, and its value follows after a `:` in the next line.
    fn value_of_long_name(&mut self, indent: usize, depth: usize) -> Result<Yaml, usize> {
        let line = self.peek().filter(|line| line.indent == indent);
        let rest = line.and_then(|line| line.text.strip_prefix(':'));
        let rest = rest.ok_or(self.here())?;
        self.enter(indent, rest, depth)
    }

    fn list(&mut self, indent: usize, depth: usize) -> Result<Yaml, usize> {
        let mut items = Vec::new();
        while self.is_item_at(indent) {
            let rest = self.peek().map_or("", |line| &line.text[1..]);
            items.push(self.enter(indent, rest, depth)?);
        }
        // Everything further to the right was part of an item.
        match self.peek().filter(|line| line.indent > indent) {
            Some(line) => Err(line.number),
            None => Ok(Yaml::List(items)),
        }
    }

    /// The value after the `-` or `:` at the beginning of the next line. It can
    /// have several lines, of which the first is this one.
    fn enter(&mut self, indent: usize, rest: &'a str, depth: usize) -> Result<Yaml, usize> {
        if is_blank(rest) {
            self.at += 1;
        } else if rest.starts_with(' ') {
            // From here on, it is as if the sign were a space.
            let text = rest.trim_start_matches(' ');
            let line = &mut self.lines[self.at];
            line.indent = indent + 1 + rest.len() - text.len();
            line.text = text;
        } else {
            return Err(self.lines[self.at].number);
        }
        self.block(indent + 1, depth + 1)
    }

    /// What begins in the middle of the line that was just taken. More lines
    /// belong to it if they are far enough to the right.
    fn value(&mut self, rest: &'a str, least: usize, depth: usize) -> Result<Yaml, usize> {
        let (value, after) = match rest.as_bytes().first() {
            None => return Ok(Yaml::Nothing),
            Some(b'|' | b'>') => {
                if !is_header(rest) {
                    return Err(self.here());
                }
                // A long description. Nobody here needs it.
                while self.peek().is_some_and(|line| line.indent >= least) {
                    self.at += 1;
                }
                (Yaml::Text(String::new()), "")
            }
            Some(b'{' | b'[') => self.brackets(rest, depth)?,
            Some(b'"' | b'\'') => self.quoted(rest)?,
            Some(b'&' | b'*' | b'!' | b'%' | b'@' | b'`') => return Err(self.here()),
            Some(_) => (self.plain(rest, least)?, ""),
        };
        if is_blank(after) {
            Ok(value)
        } else {
            Err(self.here())
        }
    }

    /// A text without quotes. It ends where a remark or the next name begins.
    fn plain(&mut self, rest: &'a str, least: usize) -> Result<Yaml, usize> {
        let mut text = without_remark(rest).to_owned();
        while let Some(line) = self.peek().filter(|line| line.indent >= least) {
            if name(line.text).is_some() {
                return Err(line.number);
            }
            self.at += 1;
            text.push(' ');
            text.push_str(without_remark(line.text));
        }
        Ok(plain(text))
    }

    /// `"text"` or `'text'`, and what follows it. It can have several lines.
    fn quoted(&mut self, rest: &'a str) -> Result<(Yaml, &'a str), usize> {
        let (quote, mut rest) = rest.split_at(1);
        let mut text = String::new();
        loop {
            if let Some(after) = quoted(quote, rest, &mut text).map_err(|()| self.here())? {
                return Ok((Yaml::Text(text), after));
            }
            text.push(' ');
            rest = self.next_line()?;
        }
    }

    /// `{a: 1, b: 2}` or `[a, b]`, and what follows it.
    fn brackets(&mut self, rest: &'a str, depth: usize) -> Result<(Yaml, &'a str), usize> {
        if depth > DEEPEST {
            return Err(self.here());
        }
        let is_map = rest.starts_with('{');
        let end = if is_map { '}' } else { ']' };
        let mut rest = &rest[1..];
        let mut entries = Vec::new();
        let mut items = Vec::new();
        loop {
            rest = self.go_on(rest)?;
            if let Some(after) = rest.strip_prefix(end) {
                let value = if is_map {
                    Yaml::Map(entries)
                } else {
                    Yaml::List(items)
                };
                return Ok((value, after));
            }
            let (value, after) = self.inside(rest, depth + 1)?;
            rest = self.go_on(after)?;
            if !is_map {
                items.push(value);
            } else {
                let Yaml::Text(name) = value else {
                    return Err(self.here());
                };
                let mut value = Yaml::Nothing;
                if let Some(after) = rest.strip_prefix(':') {
                    rest = self.go_on(after)?;
                    if !rest.starts_with([',', end]) {
                        (value, rest) = self.inside(rest, depth + 1)?;
                        rest = self.go_on(rest)?;
                    }
                }
                entries.push((name, value));
            }
            if let Some(after) = rest.strip_prefix(',') {
                rest = after;
            } else if !rest.starts_with(end) {
                return Err(self.here());
            }
        }
    }

    /// One value between brackets.
    fn inside(&mut self, rest: &'a str, depth: usize) -> Result<(Yaml, &'a str), usize> {
        match rest.as_bytes().first() {
            Some(b'{' | b'[') => self.brackets(rest, depth),
            Some(b'"' | b'\'') => self.quoted(rest),
            Some(b'&' | b'*' | b'!') => Err(self.here()),
            _ => {
                let (text, after) = rest.split_at(end_inside(rest));
                // Otherwise it would stay at the same place for ever.
                if text.is_empty() {
                    return Err(self.here());
                }
                Ok((plain(text.trim_end().to_owned()), after))
            }
        }
    }

    /// Leaves out spaces, remarks and ends of lines between brackets.
    fn go_on(&mut self, rest: &'a str) -> Result<&'a str, usize> {
        let mut rest = rest;
        while is_blank(rest) {
            rest = self.next_line()?;
        }
        Ok(rest.trim_start())
    }

    fn next_line(&mut self) -> Result<&'a str, usize> {
        let line = self.peek().ok_or(self.here())?;
        self.at += 1;
        Ok(line.text)
    }
}

#[cfg(test)]
mod tests;
