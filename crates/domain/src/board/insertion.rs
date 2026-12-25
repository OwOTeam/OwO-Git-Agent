//! Finds the place for new tasks in a to-do list, and writes them like the ones
//! that are there. No other line changes.

use super::paper::items;
use super::plain::plain;
use super::writing::Task;

/// New lines for a file, and where they go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insertion {
    /// How many lines stay above them.
    pub after: usize,
    /// Can begin with an empty line.
    pub lines: Vec<String>,
    /// The heading above them. Empty if there is none.
    pub under: String,
    /// The numbers of the lines with the tasks, counted from one.
    pub tasks: Vec<usize>,
}

/// Behind the last open task, and written like it. What is done stays below if
/// it was there.
pub fn insertion(text: &str, tasks: &[Task]) -> Insertion {
    let known = items(text);
    let last = known.iter().rev().find(|item| !item.ticked);
    let last = last.or(known.last()).map(|item| item.line - 1);
    let lines: Vec<&str> = text.lines().collect();
    let after = last.map_or(lines.len(), |start| end_of(&lines, start));
    let sign = last.and_then(|start| lines[start].split_once('['));
    let sign = sign.map_or("- ", |(sign, _)| sign);
    let above = after.checked_sub(1).map(|index| lines[index]);
    let gap = last.is_none() && above.is_some_and(|line| !line.trim().is_empty());
    let mut new = if gap { vec![String::new()] } else { Vec::new() };
    let first = after + new.len() + 1;
    for (index, task) in tasks.iter().enumerate() {
        new.push(format!("{}{}", sign_for(sign, index + 1), task.line()));
    }
    Insertion {
        after,
        lines: new,
        under: heading_above(&lines[..after]),
        tasks: (first..first + tasks.len()).collect(),
    }
}

/// `3. ` is followed by `4. `, everything else stays as it is.
fn sign_for(sign: &str, step: usize) -> String {
    let start = sign.trim_start();
    let digits = start.bytes().take_while(u8::is_ascii_digit).count();
    match start[..digits].parse::<usize>() {
        Ok(number) => {
            let indent = &sign[..sign.len() - start.len()];
            format!(
                "{indent}{}{}",
                number.saturating_add(step),
                &start[digits..]
            )
        }
        Err(_) => sign.to_owned(),
    }
}

/// How many lines there are up to the end of what belongs to an item: whatever
/// is moved in further, and a sentence that goes on below it.
fn end_of(lines: &[&str], start: usize) -> usize {
    let depth = |line: &str| line.len() - line.trim_start().len();
    let mut end = start + 1;
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim().is_empty() {
            continue;
        }
        let goes_on = index == end && !begins_something(line.trim_start());
        if !goes_on && depth(line) <= depth(lines[start]) {
            break;
        }
        end = index + 1;
    }
    end
}

fn begins_something(line: &str) -> bool {
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let is_number = number.len() < line.len() && number.starts_with([')', '.']);
    is_number || line.starts_with(['#', '>', '|', '<', '-', '*', '+', '`', '~', '='])
}

fn heading_above(lines: &[&str]) -> String {
    let mut in_code = false;
    let mut found = "";
    for line in lines {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        }
        let words = line.trim_start_matches('#');
        if !in_code && words.len() < line.len() && words.starts_with(' ') {
            found = words;
        }
    }
    plain(found)
}

#[cfg(test)]
mod tests {
    use super::super::Stage;
    use super::super::writing::HEADING;
    use super::*;

    #[test]
    fn a_task_goes_behind_the_last_open_one_and_looks_like_it() {
        let task = [Task::typed("[api]  New\none", Stage::Planned)];
        for (text, after, line, under) in [
            // Everything that belongs to the last open one stays with it.
            (
                "# Next\n- [ ] a\n  - [x] b\n\n  more\n- [x] c\n",
                5,
                "- [ ] [api] New one",
                "Next",
            ),
            (
                "## **One**\n\n* [ ] a\ngoes on\n\ntext\n",
                4,
                "* [ ] [api] New one",
                "One",
            ),
            ("  2. [ ] a\n  3. [x] b\n", 1, "  3. [ ] [api] New one", ""),
            // Nothing is open any more.
            ("- [x] a\n\n# Old\n", 1, "- [ ] [api] New one", ""),
            (
                "```\n# no\n- [ ] no\n```\n- [ ] a",
                5,
                "- [ ] [api] New one",
                "",
            ),
            // There is no list yet.
            (HEADING, 2, "- [ ] [api] New one", "TODO"),
            ("", 0, "- [ ] [api] New one", ""),
        ] {
            let new = insertion(text, &task);
            assert_eq!((new.after, new.under.as_str()), (after, under), "{text}");
            assert_eq!(new.lines, [line], "{text}");
            assert_eq!(new.tasks, [after + 1]);
        }
        let new = insertion("Words.", &task);
        assert_eq!(new.lines, ["", "- [ ] [api] New one"]);
        assert_eq!(new.tasks, [3]);
    }
}
