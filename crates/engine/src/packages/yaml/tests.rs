#![allow(clippy::unwrap_used)]

use super::*;

fn one(text: &str) -> Yaml {
    let mut documents = read(text).unwrap();
    assert_eq!(documents.len(), 1, "{documents:?}");
    documents.remove(0)
}

fn text(text: &str) -> Yaml {
    Yaml::Text(text.to_owned())
}

fn list(items: &[&str]) -> Yaml {
    Yaml::List(items.iter().map(|item| text(item)).collect())
}

#[test]
fn reads_names_with_values_at_any_depth() {
    let file = one("\
# A remark
name: shop   # and one more
version: 1.0.0+3
'quoted one': 'it''s'
\"@a/b@1.0.0(c@2.0.0)\":
  resolution: {integrity: sha512-a+b/c==, tarball: https://a.b/c.tgz}
  engines: {node: '>= 10', npm: ^8 || >=9}
  os: [darwin, '!win32']

  empty:
  deeper:
      still: here
last: ''
");
    assert_eq!(file.get("name"), &text("shop"));
    assert_eq!(file.get("version"), &text("1.0.0+3"));
    assert_eq!(file.get("quoted one"), &text("it's"));
    let entry = file.get("@a/b@1.0.0(c@2.0.0)");
    let resolution = entry.get("resolution");
    assert_eq!(resolution.get("integrity"), &text("sha512-a+b/c=="));
    assert_eq!(resolution.get("tarball"), &text("https://a.b/c.tgz"));
    assert_eq!(entry.get("engines").get("npm"), &text("^8 || >=9"));
    assert_eq!(entry.get("os"), &list(&["darwin", "!win32"]));
    assert_eq!(entry.get("empty"), &Yaml::Nothing);
    assert_eq!(entry.get("deeper").get("still"), &text("here"));
    assert_eq!(file.get("last"), &text(""));
    assert_eq!(file.get("missing"), &Yaml::Nothing);
}

#[test]
fn reads_lists_where_people_put_them() {
    let file = one("\
same:
- a
- b: 1
  c: 2
- - d
  - e
right:
  - 'x: y'
  -
    f: 3
  - https://a.b
end: true
");
    let same = file.get("same").items();
    assert_eq!(same[0], text("a"));
    assert_eq!(
        (same[1].get("b"), same[1].get("c")),
        (&text("1"), &text("2"))
    );
    assert_eq!(same[2], list(&["d", "e"]));
    let right = file.get("right").items();
    assert_eq!((right.len(), &right[0]), (3, &text("x: y")));
    assert_eq!(right[1].get("f"), &text("3"));
    assert_eq!(right[2], text("https://a.b"));
    assert_eq!(file.get("end"), &text("true"));
}

#[test]
fn reads_values_with_several_lines() {
    let file = one("\
description: >-
  A shop: with everything.

    # not a remark
  And more.
plain: first
  second
quoted: \"one
  two\"
git: {
  url: \"https://a.b/c.git\",  # where
  ref: main,
}
list: [a,
  b]
end: 1
");
    assert_eq!(file.get("plain"), &text("first second"));
    assert_eq!(file.get("quoted"), &text("one two"));
    assert_eq!(file.get("git").get("url"), &text("https://a.b/c.git"));
    assert_eq!(file.get("git").get("ref"), &text("main"));
    assert_eq!(file.get("list"), &list(&["a", "b"]));
    assert_eq!(file.get("end"), &text("1"));
    assert_eq!(file.entries().len(), 6);
}

#[test]
fn reads_names_that_are_very_long() {
    let file = one("\
? \"a@npm:1, a@npm:2\"
:
  version: 1
? 'b@1'
: version: 2
  other: 3
c: 4
");
    assert_eq!(file.get("a@npm:1, a@npm:2").get("version"), &text("1"));
    let b = file.get("b@1");
    assert_eq!((b.get("version"), b.get("other")), (&text("2"), &text("3")));
    assert_eq!(file.get("c"), &text("4"));
}

#[test]
fn tells_documents_apart() {
    let documents = read("---\na: 1\r\n---\r\nb: 2\r\n").unwrap();
    assert_eq!(documents.len(), 2);
    assert_eq!(documents[1].get("b"), &text("2"));
    assert!(read("").unwrap().is_empty());
    assert!(read("# nothing\n---\n").unwrap().is_empty());
}

#[test]
fn understands_signs_in_quotes() {
    let file = one(r#"a: "\"x\" \\ \u00e9 \x41 \n""#);
    assert_eq!(file.get("a"), &text("\"x\" \\ é A  "));
    assert_eq!(one(r"a: 'b\n'").get("a"), &text(r"b\n"));
    assert_eq!(one("a: ~").get("a"), &Yaml::Nothing);
    assert_eq!(one("a: '~'").get("a"), &text("~"));
}

#[test]
fn names_the_line_that_it_cannot_read() {
    for (text, line) in [
        ("a: 1\nb: &x 2\n", 2),
        ("a: 1\nb: *x\n", 2),
        ("a: !!str 1\n", 1),
        ("a:\n  b: 1\n    c: 2\n", 3),
        ("a:\n  b: 1\n c: 2\n", 3),
        ("a: 1\noops\n", 2),
        ("a: 1\n- b\n", 2),
        ("a: {b: 1\n", 1),
        ("a: \"b\n", 1),
        ("a: [b}\n", 1),
        ("a: [:]\n", 1),
        ("a: 'b' c\n", 1),
        ("a: >=1.0.0\n", 1),
        ("? a\nb: 1\n", 1),
        ("a: 1\n\tb: 2\n", 2),
    ] {
        assert_eq!(read(text), Err(line), "{text}");
    }
}

#[test]
fn stops_where_values_are_too_deep() {
    assert!(read(&format!("a: {}", "[".repeat(100_000))).is_err());
    assert!(read(&format!("a: {}", "{a: ".repeat(100_000))).is_err());
    assert!(read(&"- ".repeat(100_000)).is_err());
    assert!(read(&format!("{}a", "- ".repeat(100_000))).is_err());
    let steps: Vec<String> = (0..200).map(|at| format!("{}a:", " ".repeat(at))).collect();
    assert!(read(&steps.join("\n")).is_err());
}
