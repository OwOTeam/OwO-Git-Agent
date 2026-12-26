use super::super::kin::tests::talk;
use super::super::kin::whole;
use super::*;
use std::sync::Arc;

fn of(older: &str, newer: &str) -> Option<Cause> {
    replaced(&talk("a", "", older), &talk("b", "", newer))
}

fn holds(newer: &str, older: &str) -> bool {
    has_all(&talk("b", "", newer), &talk("a", "", older))
}

#[test]
fn every_answer_has_to_be_in_the_newer_one() {
    assert!(holds("u0 m1 u2 m3", "u0 m1"));
    assert!(!holds("u0 m1 u2 m3", "u0 m1 u4 m5"));
    // Also those from before they parted.
    assert!(!holds("m3 u20 m21", "u0 m1 u2 m3"));
    // An error is no answer, and without any answer there is nothing to compare.
    assert!(holds("u0 m1 u2 m3", "u0 m1 u4 e5"));
    assert!(!holds("u0 m1", "u0"));

    // An answer can have several parts, and only the first ones were copied.
    let (mut older, newer) = (talk("a", "", "u0 m1"), talk("b", "", "u0 m1 u2 m3"));
    Arc::make_mut(&mut older.course.trail)[1].until = "2026-12-25T10:01:30Z".to_owned();
    assert!(!has_all(&newer, &older));
    let mut codex = talk("a", "", "u0 m1");
    codex.agent = Agent::Codex;
    assert!(!has_all(&newer, &codex));

    // The files of a conversation count together.
    let files = ["u0 m1 u2 m3", "m3 u4 m5"];
    let files = files.iter().zip(["b1", "b2"]);
    let files = files.map(|(steps, id)| talk(id, "", steps)).collect();
    assert!(has_all(&whole(files)[0], &talk("a", "", "u0 m1 u2 m3")));
}

#[test]
fn what_is_not_needed_says_why() {
    assert_eq!(of("u0 m1", "u0 m1 u2 m3"), Some(Cause::Copy));
    assert_eq!(of("u0 m1 u2", "u0 m1 u4 m5"), Some(Cause::Resent));
    assert_eq!(of("u0 m1 u2 e3", "u0 m1 u4 m5"), Some(Cause::Resent));
    assert_eq!(of("u0 m1 u2 m3", "u0 m1 u4 m5"), None);
    // The other one got no answer either.
    assert_eq!(of("u0 m1 u2", "u0 m1 u4"), None);
    assert_eq!(of("u0 m1 u2", "u0 m1 u4 e5"), None);
    assert_eq!(of("u0 m1 u2 m3", "u0 m1 u4 e5"), None);
    // It was used later than the other one.
    assert_eq!(of("u0 m1 u8", "u0 m1 u4 m5"), None);
    // The question before the first answer was only not copied.
    assert_eq!(of("u0 m1", "m1 u4 m5"), None);

    // Nobody knows when it was.
    let (mut older, newer) = (talk("a", "", "u0 m1 u2"), talk("b", "", "u0 m1 u4 m5"));
    Arc::make_mut(&mut older.course.trail)[0].at = String::new();
    assert_eq!(replaced(&older, &newer), None);
    // Something was changed that the other one does not show.
    let older = talk("a", "", "u0 m1! u2");
    assert_eq!(replaced(&older, &newer), None);

    // Codex has no trail, and says less.
    let bare = |steps: &str| {
        let mut talk = talk(steps, "", steps);
        talk.agent = Agent::Codex;
        talk.course.trail = Arc::default();
        talk
    };
    let of = |older: &str, newer: &str| replaced(&bare(older), &bare(newer));
    assert_eq!(of("u0 m1 u2", "u0 m1 u4 m5"), Some(Cause::Resent));
    assert_eq!(of("u0 m1 u2", "u0 m1 u4"), None);
}

#[test]
fn a_fork_without_the_beginning_would_lose_it() {
    let old = talk("old", "", "u0 m1 u2 m3 u4 m5 u6 m7");
    let short = talk("short", "", "m5 u20 m21");
    let full = talk("full", "", "u0 m1 u2 m3 u30 m31");
    let other = talk("other", "", "u40 m41");
    let of = |going: &Talk, staying: &[&Talk]| -> Vec<String> {
        let losing = losing_their_beginning(going, staying);
        losing.into_iter().map(|talk| talk.id.clone()).collect()
    };
    assert_eq!(of(&old, &[&short, &other]), ["short"]);
    // Somebody else still has all that came before.
    assert!(of(&old, &[&short, &full, &talk("more", "", "m3 m5")]).is_empty());
    // All that was copied is a question and an error.
    let old = talk("old", "", "u0 m1 u2 e3 u4 m5");
    assert_eq!(of(&old, &[&talk("new", "", "u2 e3 u20 m21")]), ["new"]);
    let old = talk("old", "", "u0 m1 u2 m3 u4 m5 u6 m7");
    // What came later is not the beginning of another one.
    assert!(of(&old, &[&full]).is_empty());
    assert!(of(&short, &[&old]).is_empty());
    assert!(of(&other, &[&old, &short]).is_empty());
}
