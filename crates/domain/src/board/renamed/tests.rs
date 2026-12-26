use super::super::away::Branches;
use super::super::claim::Claim;
use super::super::numbering::CardRef;
use super::super::order::Rule;
use super::super::shelf::{Candidate, candidates};
use super::super::{Agent, Findings, Stage, paper};
use super::*;

const NOW: &str = "2026-12-26";

/// A project whose files are read as the service does it.
#[derive(Default)]
struct Project {
    files: BTreeMap<String, String>,
    branch: String,
    board: Board,
}

fn project(files: &[(&str, &str)]) -> Project {
    let mut it = Project {
        branch: "main".to_owned(),
        ..Project::default()
    };
    it.has(files);
    it
}

impl Project {
    /// From now on, these are its files.
    fn has(&mut self, files: &[(&str, &str)]) {
        let owned = |(path, text): &(&str, &str)| ((*path).to_owned(), (*text).to_owned());
        self.files = files.iter().map(owned).collect();
        self.scan();
    }

    /// The same on another branch.
    fn switch(&mut self, branch: &str, files: &[(&str, &str)]) {
        branch.clone_into(&mut self.branch);
        self.has(files);
    }

    fn scan(&mut self) {
        // Saved and read again, so that nothing counts that is not in the files.
        let (first, rest) = self.board.split();
        let beyond = self.board.beyond();
        self.board = first.join(rest).know_beyond(Some(beyond));

        let paths: Vec<String> = self.files.keys().cloned().collect();
        let shelf = candidates(&paths);
        let read =
            |file: &Candidate| paper::read(file, &self.files[&file.path], |_| NOW.to_owned());
        let findings: Vec<Finding> = shelf.iter().flat_map(read).collect();
        let shelf: Vec<Listed> = shelf
            .into_iter()
            .map(|file| Listed {
                path: file.path,
                used: true,
            })
            .collect();
        let branches = Branches {
            current: Some(self.branch.clone()),
            all: vec!["main".to_owned(), "other".to_owned()],
        };
        let board = &mut self.board;
        let gone = board.missing_files(&shelf);
        let mut new = findings.clone();
        new.retain(|one| {
            let path = &one.file.as_ref().unwrap().path;
            board.shelf.iter().all(|file| file.path != *path)
        });
        let renamed = board.find_renamed(&gone, &new);
        board.follow_files(&renamed);
        board.shelf = shelf;
        board.recognise(&findings, &branches);
        board.leave(&findings, &branches);
        board.merge(Findings::of(findings, Vec::new()), None, NOW);
        board.come_back(&branches, NOW);
    }

    /// The file with this name, which has to be there.
    fn name(&self, path: &str) -> &str {
        self.files.get_key_value(path).unwrap().0
    }

    fn card(&mut self, title: &str) -> &mut Card {
        let mut cards = self.board.cards.iter_mut();
        cards.find(|card| card.title == title).unwrap()
    }

    /// Everything that a user can add to a card.
    fn give(&mut self, title: &str) {
        let card = self.card(title);
        card.set_labels(&["mine".to_owned()]);
        card.more.weight = Some(3);
        card.claim(Claim {
            agent: Agent::Claude,
            talk: Some("talk".to_owned()),
            task: None,
            title: String::new(),
            model: String::new(),
            at: NOW.to_owned(),
        });
    }

    /// Cards with all of that, and the files they are in.
    fn given(&self) -> Vec<(&str, &str)> {
        let cards = self.board.cards.iter().filter(|card| {
            let has_label = card.labels.iter().any(|label| label == "mine");
            assert_eq!(has_label, card.more.claims.len() == 1);
            assert_eq!(has_label, card.weight() == 3);
            has_label
        });
        let path = |card: &'_ Card| card.file.as_ref().map(|file| file.path.clone());
        let mut given: Vec<(&str, &str)> = cards
            .map(|card| (card.title.as_str(), self.name(&path(card).unwrap())))
            .collect();
        given.sort_unstable();
        given
    }
}

const LIST: &str = "# To do\n\n- [ ] Export\n- [ ] Sort\n- [ ] Print\n- [x] Read\n- [x] Write\n";

#[test]
fn a_list_in_another_folder_keeps_what_the_user_did() {
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.card("Sort").change("My words", "why", Stage::Doing, NOW);
    let ids: Vec<String> = it.board.cards.iter().map(|card| card.id.clone()).collect();
    let mut order = ids.clone();
    order.reverse();
    it.board.arrange(Rule::Mine, Some(order));

    it.has(&[("docs/TODO.md", LIST)]);
    assert_eq!(it.given(), [("Export", "docs/TODO.md")]);
    let mine = it.card("My words");
    assert_eq!((&mine.note[..], mine.stage), ("why", Stage::Doing));
    assert_eq!(mine.file.as_ref().unwrap().path, "docs/TODO.md");
    // The old ticks are still one card, and no card is there twice.
    assert_eq!(it.board.cards.len(), 4);
    assert_eq!(it.card("TODO.md").more.finished.len(), 2);
    // A window that was open meanwhile finds its card, and so does the order.
    let now = |id: &String| it.board.id_now(&CardRef::new(id, Some(0))).unwrap();
    let mut now: Vec<String> = ids.iter().map(now).collect();
    assert!(now.iter().all(|id| it.board.card(id).is_some()));
    now.reverse();
    assert_eq!(it.board.more.mine, now);

    // Reading it again changes nothing, and nothing is left behind.
    let before = it.board.clone();
    it.scan();
    assert_eq!(it.board.cards, before.cards);
    let number = |board: &Board| board.more.numbering.number;
    assert_eq!((number(&before), number(&it.board)), (1, 1));
    assert!(it.board.beyond.renamed.is_empty());
}

#[test]
fn lines_can_change_on_the_way() {
    let text = "- [ ] [WIP-api] Export\n- [x] Sort\n- [ ] Copy\n- [ ] Print\n";
    for (path, text) in [("docs/TODO.md", text), ("docs/tasks.md", "- [ ] Export\n")] {
        let mut it = project(&[("TODO.md", LIST)]);
        it.give("Export");
        it.has(&[(path, text)]);
        assert_eq!(it.given(), [("Export", path)]);
    }
    // A line with other words is another task, as in a file that stays.
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.has(&[("docs/TODO.md", &LIST.replace("Export", "Export all"))]);
    assert!(it.given().is_empty());
}

#[test]
fn nothing_moves_while_the_old_file_is_there_or_the_new_one_says_something_else() {
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.has(&[("TODO.md", LIST), ("docs/TODO.md", LIST)]);
    assert_eq!(it.given(), [("Export", "TODO.md")]);
    // The other one was there before, so it is no new name.
    it.has(&[("docs/TODO.md", LIST)]);
    assert!(it.given().is_empty());

    // Of four lines, one is the same.
    let other = "- [ ] Export\n- [ ] Tests\n- [ ] Docs\n- [ ] Icons\n";
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.has(&[("docs/TODO.md", other)]);
    assert!(it.given().is_empty());
}

#[test]
fn of_two_new_files_the_one_with_more_of_it_counts() {
    let some = "- [ ] Export\n- [ ] Sort\n";
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.has(&[("docs/TODO.md", some), ("docs/tasks.md", LIST)]);
    assert_eq!(it.given(), [("Export", "docs/tasks.md")]);
    // With two copies, nobody can say which one it is.
    let mut it = project(&[("TODO.md", LIST)]);
    it.give("Export");
    it.has(&[("docs/TODO.md", LIST), ("docs/tasks.md", LIST)]);
    assert!(it.given().is_empty());
}

#[test]
fn two_lists_can_become_one() {
    let mut it = project(&[
        ("TODO.md", "- [ ] Export\n- [x] a\n- [x] b\n"),
        (
            "docs/TODO.md",
            "- [ ] Sort\n- [ ] Export\n- [x] c\n- [x] d\n",
        ),
    ]);
    for title in ["Sort", "Export"] {
        it.give(title);
    }
    let all = "- [ ] Export\n- [ ] Sort\n- [x] a\n- [x] b\n- [x] c\n- [x] d\n";
    it.has(&[("docs/tasks.md", all)]);
    let there = "docs/tasks.md";
    assert_eq!(it.given(), [("Export", there), ("Sort", there)]);
    assert_eq!(it.board.cards.len(), 3);
    let ids: BTreeSet<&String> = it.board.cards.iter().map(|card| &card.id).collect();
    assert_eq!(ids.len(), 3);
}

#[test]
fn a_plan_keeps_its_card() {
    let plan = "# Plan\n\n- [x] a\n- [ ] b\n- [ ] c\n";
    let (old, new) = ("docs/plans/a.md", "docs/plans/2027/a.md");
    let more = "# [WIP] The plan\n\n- [x] a\n- [x] b\n- [ ] c\n- [ ] d\n";
    for text in [plan, more] {
        let mut it = project(&[(old, plan)]);
        it.give("Plan");
        it.has(&[(new, text)]);
        let title = if text == plan { "Plan" } else { "The plan" };
        assert_eq!(it.given(), [(title, new)]);
        assert_eq!(it.board.cards.len(), 1);
    }
    // Without any boxes, it has to be the very same text.
    for (text, stays) in [("# Plan\n\nFaster.\n", true), ("# Plan\n\nNicer.\n", false)] {
        let mut it = project(&[(old, "# Plan\n\nFaster.\n")]);
        it.give("Plan");
        it.has(&[(new, text)]);
        assert_eq!(it.given().len(), usize::from(stays), "{text}");
    }
    // One step that many plans have does not make it the same plan.
    let mut it = project(&[(old, "# Plan\n\n- [ ] Tests\n- [ ] b\n- [ ] c\n")]);
    it.give("Plan");
    it.has(&[(new, "# Plan\n\n- [ ] Tests\n")]);
    assert!(it.given().is_empty());
}

#[test]
fn a_branch_with_the_old_name_and_one_with_the_new_name_have_the_same_cards() {
    let here = "- [ ] Export\n- [ ] Sort\n- [ ] Only here\n";
    let there = "- [ ] Export\n- [ ] Sort\n- [ ] Only there\n";
    let mut it = project(&[("TODO.md", here)]);
    it.give("Export");
    it.give("Only here");
    for round in 0..3 {
        it.switch("other", &[("docs/TODO.md", there)]);
        if round == 0 {
            it.give("Only there");
        }
        let path = "docs/TODO.md";
        assert_eq!(it.given(), [("Export", path), ("Only there", path)]);
        // The user is told where the other one is, by the name it has there.
        let away: Vec<&str> = it.board.more.away.iter().map(|one| &one.path[..]).collect();
        assert_eq!(away, ["TODO.md"]);
        it.switch("main", &[("TODO.md", here)]);
        assert_eq!(
            it.given(),
            [("Export", "TODO.md"), ("Only here", "TODO.md")]
        );
    }
}

#[test]
fn a_task_of_another_branch_finds_its_line_after_a_merge() {
    let there = "- [ ] Export\n- [ ] Sort\n- [ ] Only there\n";
    let mut it = project(&[("TODO.md", "- [ ] Export\n- [ ] Sort\n")]);
    it.switch("other", &[("TODO.md", there)]);
    it.give("Only there");
    // The file gets two other names here, one after the other.
    it.switch("main", &[("TODO.md", "- [ ] Export\n- [ ] Sort\n")]);
    for path in ["docs/TODO.md", "docs/tasks.md"] {
        it.has(&[(path, "- [ ] Export\n- [ ] Sort\n")]);
        it.scan();
        assert!(it.given().is_empty() && it.board.more.away.len() == 1);
    }
    it.has(&[("docs/tasks.md", there)]);
    assert_eq!(it.given(), [("Only there", "docs/tasks.md")]);
    assert!(it.board.more.away.is_empty());
    // Nothing waits any more, so the old names are forgotten.
    it.scan();
    assert!(it.board.beyond.renamed.is_empty());
}

#[test]
fn a_plan_can_have_another_name_on_another_branch() {
    let plan = "# Plan\n\n- [x] a\n- [ ] b\n";
    let list = ("TODO.md", "- [ ] Export\n");
    let [old, new] = ["docs/plans/a.md", "docs/plans/2027/a.md"];
    let mut it = project(&[list, (old, plan)]);
    it.give("Plan");
    it.switch("other", &[list, (new, plan)]);
    assert_eq!(it.given(), [("Plan", new)]);
    it.switch("main", &[list, (old, plan)]);
    assert_eq!(it.given(), [("Plan", old)]);
}
