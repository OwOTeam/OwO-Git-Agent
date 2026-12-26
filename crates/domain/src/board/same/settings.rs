//! What the user gave to a card stays with its line, whatever happens to the
//! files. Each setting here is a conversation with a name of its own.

use super::super::away::Away;
use super::super::claim::Claim;
use super::super::shelf::candidates;
use super::super::{Agent, Findings, paper};
use super::*;

const NOW: &str = "2026-12-26";

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

/// Two branches of a project, one of them checked out, and its board.
#[derive(Clone, Default)]
struct Project {
    files: [Vec<String>; 2],
    current: usize,
    board: Board,
}

/// The line of the card that a setting is on. `None` if it is away.
type Settings = BTreeMap<String, Option<String>>;

fn branch(at: usize) -> String {
    ["main", "other"][at].to_owned()
}

fn project(main: &[&str], other: &[&str]) -> Project {
    let lines = |lines: &[&str]| lines.iter().map(|line| format!("- {line}")).collect();
    let mut project = Project {
        files: [lines(main), lines(other)],
        ..Project::default()
    };
    project.scan();
    project
}

impl Project {
    fn scan(&mut self) {
        let file = candidates(&["TODO.md".to_owned()]).remove(0);
        let text = self.files[self.current].join("\n");
        let findings = paper::read(&file, &text, |_| NOW.to_owned());
        let branches = Branches {
            current: Some(branch(self.current)),
            all: vec![branch(0), branch(1)],
        };
        let board = &mut self.board;
        board.recognise(&findings, &branches);
        board.leave(&findings, &branches);
        board.merge(Findings::of(findings, Vec::new()), None, NOW);
        board.come_back(&branches, NOW);
    }

    fn switch(&mut self) {
        self.current = 1 - self.current;
        self.scan();
    }

    /// Gives something to the card of a line, if it has one of its own.
    fn give(&mut self, line: usize, name: &str) {
        let mut cards = self.board.cards.iter_mut();
        let card = cards.find(|card| line_of(card.file.as_ref()) == line);
        if let Some(card) = card.filter(|card| card.is_line()) {
            card.claim(Claim {
                agent: Agent::Claude,
                talk: Some(name.to_owned()),
                task: None,
                title: String::new(),
                model: String::new(),
                at: NOW.to_owned(),
            });
        }
    }

    fn settings(&self) -> Settings {
        let mut all = Settings::new();
        for card in &self.board.cards {
            for claim in &card.more.claims {
                let text = card.more.seen.as_ref().map(|seen| seen.text.clone());
                assert!(text.is_some(), "a card without a line");
                let twice = all.insert(claim.talk.clone().unwrap(), text);
                assert_eq!(twice, None);
            }
        }
        for claim in self.board.more.away.iter().flat_map(|task| &task.claims) {
            assert_eq!(all.insert(claim.talk.clone().unwrap(), None), None);
        }
        all
    }

    /// Where a setting is that is away.
    fn home(&self, name: &str) -> Option<&Away> {
        let has = |task: &&Away| {
            task.claims
                .iter()
                .any(|one| one.talk.as_deref() == Some(name))
        };
        self.board.more.away.iter().find(has)
    }

    fn at(&self, name: &str) -> Option<String> {
        self.settings().get(name).cloned().flatten()
    }
}

#[test]
fn lines_that_change_places_keep_what_they_have() {
    let mut it = project(&["[ ] [api] Tests", "[ ] [ui] Tests"], &[]);
    it.give(1, "api");
    it.files[0].swap(0, 1);
    it.scan();
    assert_eq!(it.at("api").as_deref(), Some("- [ ] [api] Tests"));
    // A board that does not know yet what its lines said goes by the ids.
    for card in &mut it.board.cards {
        card.more.seen = None;
    }
    it.files[0].swap(0, 1);
    it.scan();
    assert_eq!(it.at("api").as_deref(), Some("- [ ] [api] Tests"));
}

#[test]
fn an_old_tick_on_another_branch_gets_nothing() {
    // One tick has a card of its own, and several of them share one.
    for more in [&[][..], &["[x] Sort", "[x] Print"]] {
        let main = [&["[ ] Tests", "[x] Tests"], more].concat();
        let other = [&["[x] Tests"], more].concat();
        let mut it = project(&main, &other);
        it.give(1, "mine");
        for _ in 0..2 {
            it.switch();
            assert_eq!(it.settings()["mine"], None);
            // Reading it again changes nothing.
            it.scan();
            assert_eq!(it.settings()["mine"], None);
            it.switch();
            assert_eq!(it.at("mine").as_deref(), Some("- [ ] Tests"));
        }
    }
}

#[test]
fn a_file_in_the_middle_of_a_merge_takes_nothing_away() {
    let mut it = project(&["[ ] Tests", "[x] Tests"], &[]);
    it.give(1, "mine");
    let merged = it.files[0].clone();
    let conflict = "<<<<<<< HEAD\n- [x] Tests\n=======\n- [ ] Tests\n- [x] Tests\n>>>>>>> other";
    for lines in [conflict.lines().map(str::to_owned).collect(), merged] {
        it.files[0] = lines;
        it.scan();
        assert_eq!(it.at("mine").as_deref(), Some("- [ ] Tests"));
    }
}

#[test]
fn of_three_equal_lines_none_takes_what_belongs_to_the_other_branch() {
    let mut it = project(&["[ ] Sort"; 3], &["[ ] Sort"]);
    it.give(2, "main");
    it.switch();
    assert_eq!(it.settings()["main"], None);
    it.give(1, "other");
    for expected in ["main", "other", "main"] {
        it.switch();
        for name in ["main", "other"] {
            let there = it.at(name);
            assert_eq!(there.is_some(), name == expected, "{name}");
        }
    }
    // A new branch has the same lines, and what is on them.
    let mut it = project(&["[ ] Sort"; 3], &["[ ] Sort"; 3]);
    it.give(2, "main");
    for _ in 0..2 {
        it.switch();
        assert!(it.at("main").is_some());
    }
}

fn line(dice: &mut Dice) -> String {
    let sign = [" ", " ", " ", "x"][dice.roll(4)];
    let mark = ["", "", "[api] ", "[ui] "][dice.roll(4)];
    format!("- [{sign}] {mark}{}", ["Tests", "Sort"][dice.roll(2)])
}

fn edit(lines: &mut Vec<String>, dice: &mut Dice) {
    let at = dice.roll(lines.len() + 1);
    if at == lines.len() {
        lines.push(line(dice));
        return;
    }
    let to = dice.roll(lines.len());
    match dice.roll(5) {
        0 => lines.swap(at, to),
        1 => {
            let moved = lines.remove(at);
            lines.insert(to, moved);
        }
        2 => lines.insert(at, line(dice)),
        3 => drop(lines.remove(at)),
        _ => lines[at] = line(dice),
    }
}

/// Compares each setting with where it was before the last scan.
fn check(before: &Project, after: &Project) {
    let is_switch = before.current != after.current;
    let now = after.settings();
    let story = || {
        let story = [before, after].map(|it| (it.current, &it.files, it.settings()));
        format!("{story:#?}")
    };
    let file = &after.files[after.current];
    let is = |line: &str, raw: &str| crate::board::lines::stamp(line) == raw;
    for (name, place) in before.settings() {
        let there = now.get(&name);
        let raw = match (&place, before.home(&name)) {
            (Some(text), _) => crate::board::lines::stamp(text),
            (None, home) => home.unwrap().raw.clone(),
        };
        let lines = file.iter().filter(|line| is(line, &raw)).count();
        let cards = before.board.cards.iter();
        let cards = cards.filter(|card| card.more.seen.as_ref().is_some_and(|s| is(&s.text, &raw)));
        let current = Some(branch(after.current));
        let is_home = |task: &&Away| task.raw == raw && task.branch == current;
        let home = before.board.more.away.iter().filter(is_home).count();
        let cards = cards.count();
        let has_to_stay = match &place {
            None => before.home(&name).unwrap().branch == current,
            // Lines that say the same go to the other branch if all of them can.
            Some(text) if is_switch => lines == cards && home == 0 && text.starts_with("- [ ]"),
            Some(_) => lines >= cards,
        };
        if has_to_stay {
            let there = there.cloned().flatten();
            let there = there.unwrap_or_else(|| panic!("{name} is gone\n{}", story()));
            assert!(is(&there, &raw), "{name} is at {there}\n{}", story());
        } else {
            // On the same branch, somebody took the line out.
            let is_out = !is_switch && place.is_some();
            assert!(there.is_some() || is_out, "{name} is lost\n{}", story());
        }
    }
}

#[test]
fn every_setting_stays_at_its_line_or_with_its_branch() {
    let mut dice = Dice(20_261_227);
    let (mut switches, mut settings) = (0, 0);
    for _ in 0..4_000 {
        let mut it = Project::default();
        for file in &mut it.files {
            *file = (0..dice.roll(5)).map(|_| line(&mut dice)).collect();
        }
        it.scan();
        for step in 0..8 {
            let line = 1 + dice.roll(4);
            it.give(line, &format!("s{step}"));
            settings += it.settings().len();
            // There and back again, everything is where it was.
            let mut trip = it.clone();
            trip.switch();
            check(&it, &trip);
            trip.switch();
            let now = trip.settings();
            for (name, before) in it.settings() {
                let there = now.get(&name);
                // From the other branch, it can have come along to the same line.
                let is_same = there == Some(&before) || (before.is_none() && there.is_some());
                assert!(
                    is_same,
                    "{name}\n{:#?}\n{:#?}\n{now:#?}",
                    it.files,
                    it.settings()
                );
            }

            let before = it.clone();
            if dice.roll(4) == 0 {
                it.switch();
                switches += 1;
            } else {
                let current = it.current;
                for _ in 0..=dice.roll(2) {
                    edit(&mut it.files[current], &mut dice);
                }
                it.scan();
            }
            check(&before, &it);
        }
    }
    assert!(
        switches > 5_000 && settings > 20_000,
        "{switches} {settings}"
    );
}
