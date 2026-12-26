use super::super::shelf::candidates;
use super::*;

fn file(path: &str) -> Candidate {
    candidates(&[path.to_owned()]).remove(0)
}

/// Every line as it is on the board.
fn seen(text: &str) -> Vec<SeenLine> {
    let findings = read(&file("TODO.md"), text, |_| String::new());
    findings.into_iter().filter_map(|one| one.seen).collect()
}

#[test]
fn an_unchanged_file_needs_nothing_but_the_number() {
    let text = "# To do\n\n- [ ] Tests\n- [ ] Tests\r\n";
    let lines = seen(text);
    let numbers = |text: &str| -> Vec<_> { lines.iter().map(|line| line.find_in(text)).collect() };
    assert_eq!(numbers(text), [Some(3), Some(4)]);
    // Anything else in the file is another file, and they say the same.
    assert_eq!(numbers(&format!("{text}\nMore\n")), [None, None]);
    // What a request says has to fit together.
    for line in [0, 1, 9] {
        let wrong = SeenLine {
            line,
            ..lines[0].clone()
        };
        assert_eq!(wrong.find_in(text), None);
    }
}

#[test]
fn in_another_file_only_a_line_with_words_of_its_own_is_found() {
    for (before, after, expected) in [
        (
            "- [ ] Tests\n- [ ] Sort\n",
            "- [ ] Sort\n\n- [ ] Tests\n",
            [Some(3), Some(1)],
        ),
        // Its own mark or box is another one.
        (
            "- [ ] Tests\n- [ ] Sort\n",
            "- [ ] [WIP] Tests\n- [x] Sort\n",
            [None, None],
        ),
        // Two lines have these words, then or now, and whatever their marks are.
        (
            "- [ ] [WIP] Tests\n- [ ] Tests\n",
            "- [ ] [WIP] Tests\n",
            [None, None],
        ),
        (
            "- [ ] Tests\n- [ ] Sort\n",
            "- [ ] Tests\n- [ ] Sort\n- [x] [api] Tests\n",
            [None, Some(2)],
        ),
        // The text of the first line is there, but the second one has it now.
        (
            "- [ ] [WIP] Tests\n- [ ] Tests\n",
            "- [x] Tests\n- [ ] [WIP] Tests\n",
            [None, None],
        ),
        // A step and a sentence count, too.
        (
            "- [ ] Tests\n- [ ] Sort\n",
            "- [ ] Tests\n  - [ ] Tests\n\nSort\n- [ ] Sort\n",
            [None, None],
        ),
    ] {
        let now: Vec<_> = seen(before)
            .iter()
            .map(|line| line.find_in(after))
            .collect();
        assert_eq!(now, expected, "{after}");
    }
}

#[test]
fn a_mark_for_the_encoding_in_front_does_not_hide_a_line() {
    let text = "\u{feff}- [ ] Tests\n- [ ] Tests\n- [ ] Sort\n";
    let alone = |text: &str| -> Vec<(usize, bool)> {
        let lines = seen_lines("TODO.md", text, &[2, 3]);
        lines.iter().map(|line| (line.line, line.alone)).collect()
    };
    assert_eq!(alone(text), [(2, false), (3, true)]);
    let line = seen("- [ ] Tests\n").remove(0);
    assert_eq!(line.find_in(text), None);
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

/// `who` is the hidden mark: it stays with a line, whatever happens to that.
#[derive(Clone)]
struct Line {
    who: usize,
    word: &'static str,
    mark: &'static str,
    ticked: bool,
}

fn new_line(dice: &mut Dice, people: &mut usize) -> Line {
    *people += 1;
    Line {
        who: *people,
        word: ["Tests", "Sort", "**Export**: all"][dice.roll(3)],
        mark: ["", "", "[WIP] ", "[api] ", "[!!done] "][dice.roll(5)],
        ticked: dice.roll(3) == 0,
    }
}

fn text(lines: &[Line]) -> String {
    let line = |line: &Line| {
        let sign = if line.ticked { 'x' } else { ' ' };
        format!("- [{sign}] {}{}\n", line.mark, line.word)
    };
    lines.iter().map(line).collect()
}

/// Something that somebody does between the reading and the click.
fn edit(lines: &mut Vec<Line>, dice: &mut Dice, people: &mut usize) {
    let new = new_line(dice, people);
    let at = dice.roll(lines.len() + 1);
    if at == lines.len() {
        lines.push(new);
        return;
    }
    match dice.roll(6) {
        0 => lines[at].ticked = !lines[at].ticked,
        1 | 2 => lines[at].mark = new.mark,
        3 => drop(lines.remove(at)),
        4 => lines.insert(at, new),
        _ => {
            let line = lines.remove(at);
            lines.insert(dice.roll(lines.len() + 1), line);
        }
    }
}

#[test]
fn a_click_changes_the_line_that_was_seen_or_nothing() {
    let mut dice = Dice(20_261_226);
    let (mut found, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let mut people = 0;
        let count = 1 + dice.roll(5);
        let before: Vec<Line> = (0..count)
            .map(|_| new_line(&mut dice, &mut people))
            .collect();
        let mut after = before.clone();
        for _ in 0..dice.roll(5) {
            edit(&mut after, &mut dice, &mut people);
        }
        let (old, now) = (text(&before), text(&after));
        let all = seen(&old);
        assert_eq!(all.len(), before.len());
        for (line, seen) in before.iter().zip(all) {
            let Some(number) = seen.find_in(&now) else {
                refused += 1;
                continue;
            };
            found += 1;
            let changed = &after[number - 1];
            let story = format!("{old}\n{now}\nline {} became {number}", seen.line);
            assert_eq!(now.lines().nth(number - 1), Some(&seen.text[..]), "{story}");
            if old == now {
                assert_eq!(number, seen.line, "{story}");
                continue;
            }
            // Taken out and typed again, or a copy that was left over: in the
            // file, that is the same line.
            let is_there = after.iter().any(|other| other.who == line.who);
            assert!(changed.who == line.who || !is_there, "{story}");
        }
    }
    // Otherwise the test would show nothing.
    assert!(found > 5_000 && refused > 5_000, "{found} {refused}");
}

#[test]
fn ticks_only_the_box() {
    for (line, ticked, new) in [
        ("- [ ] a [ ] b", true, "- [x] a [ ] b"),
        ("\t* [X] ä [x]", false, "\t* [ ] ä [x]"),
        ("  12) [ ] a", true, "  12) [x] a"),
    ] {
        assert_eq!(tick(line, ticked).as_deref(), Some(new));
    }
    for line in ["- a [ ]", "[ ] a", "- [-] a", "- [ ]", ""] {
        assert_eq!(tick(line, true), None, "{line}");
    }
}

#[test]
fn labels_go_into_the_line_of_the_card() {
    let text = "# [WIP] Plan  \n\n  1. [ ] [next-!api] **Pay**: now \n- [x] Sort\n";
    let labels = ["docs".to_owned()];
    let change = |path: &str, line: usize| labelled(&file(path), text, line, &labels);
    let first = change("TODO.md", 3).unwrap();
    assert_eq!(first.new, "  1. [ ] [next-docs] **Pay**: now ");
    // From then on, the card has the id of the new line.
    let old = text.lines().nth(2).unwrap();
    let after = read(&file("TODO.md"), &text.replace(old, &first.new), |_| {
        String::new()
    });
    assert_eq!(first.moved[&first.id], after[0].id);
    assert_eq!(change("TODO.md", 4).unwrap().new, "- [x] [docs] Sort");
    // No card stands for these.
    assert_eq!((change("TODO.md", 1), change("TODO.md", 9)), (None, None));
    // A plan carries them in its heading and keeps its id.
    let path = "docs/plans/pay.md";
    let plan = change(path, 1).unwrap();
    assert_eq!(
        (&plan.new[..], plan.moved.len()),
        ("# [WIP-docs] Plan  ", 0)
    );
    assert_eq!(change(path, 3), None);
    let heading = &read(&file(path), text, |_| String::new())[0].seen;
    assert_eq!(heading.as_ref().unwrap().line, 1);
}
