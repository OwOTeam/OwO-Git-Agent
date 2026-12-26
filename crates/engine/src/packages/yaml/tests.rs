#![allow(clippy::unwrap_used)]

use super::*;

/// Far more than any of these texts has.
const MANY: usize = 1000;

/// All documents, or the line that is wrong.
fn read(text: &str) -> Result<Vec<Yaml>, usize> {
    parse(text, MANY, &Budget::default()).map_err(|wrong| match wrong {
        Wrong::Line(line) => line,
        Wrong::TooMany => panic!("too many values"),
    })
}

fn one(text: &str) -> Yaml {
    let mut documents = read(text).unwrap();
    assert_eq!(documents.len(), 1, "{documents:?}");
    documents.remove(0)
}

fn text(text: &str) -> Yaml {
    Yaml::Text(Text::whole(text))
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
    assert!(read("# nothing\n").unwrap().is_empty());
}

#[test]
fn understands_signs_in_quotes() {
    let file = one(r#"a: "\"x\" \\ \u00e9 \x41 \n""#);
    assert_eq!(file.get("a"), &text("\"x\" \\ é A \n"));
    assert_eq!(one(r"a: 'b\n'").get("a"), &text(r"b\n"));
    assert_eq!(one("a: ~").get("a"), &Yaml::Nothing);
    assert_eq!(one("a: '~'").get("a"), &text("~"));
}

#[test]
fn names_the_line_that_it_refuses() {
    for (text, line) in [
        ("a: 1\nb: &x 2\nc: *x\n", 2),
        ("a: 1\nb: &x [1]\n", 2),
        ("a: 1\nb: &x\n  c: 1\n", 2),
        ("%TAG !x! tag:a.b,2000:\n---\na: 1\n", 1),
        ("a: 1\n---\nb: 1\r%YAML 1.2\n", 3),
        ("a: 1\nb:\n  - *x\n", 3),
        ("a: 1\n[b, c]: 2\n", 2),
    ] {
        assert_eq!(read(text), Err(line), "{text}");
    }
    // Where exactly a damaged file is damaged is up to the library.
    for text in [
        "a: {b: 1\n",
        "a: \"b\n",
        "a: [b}\n",
        "a: 1\noops\n",
        "a: 1\n- b\n",
    ] {
        assert!(read(text).is_err_and(|line| line > 0), "{text}");
    }
}

/// Every text that is a value on its own, and none that is a name.
#[test]
fn only_values_can_be_nothing() {
    let file = one("null: ~\n'null': 'null'\n");
    assert_eq!(file.entries()[0], ("null".into(), Yaml::Nothing));
    assert_eq!(file.entries()[1], ("null".into(), text("null")));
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

#[test]
fn counts_values_and_not_only_the_signs_between_them() {
    let budget = Budget::default();
    // For YAML, a single `\r` ends a line as well.
    for text in ["a: 1\r".repeat(1000), "a: 1\n".repeat(1000)] {
        assert_eq!(parse(&text, 1999, &budget), Err(Wrong::TooMany));
        assert_eq!(crate::packages::count(text.as_bytes(), MARKS), 1000);
    }
    let deep = format!("{}1{}", "[".repeat(30), "]".repeat(30));
    assert_eq!(parse(&deep, 30, &budget), Err(Wrong::TooMany));
    assert!(parse(&deep, 31, &budget).is_ok());
}

#[test]
fn the_library_gets_no_more_than_the_budget_allows() {
    // Inside of brackets it keeps all signs until the end, as each of them
    // could still turn out to be a name: 15 megabytes became 1.5 gigabytes.
    let ahead = format!("a: [{}", "[]".repeat(1_000_000));
    // And here it goes through more and more of the same letters again.
    let remark = "# a\n".repeat(1_000_000);
    for text in [&ahead, &remark] {
        let budget = Budget::default();
        let _ = parse(text, usize::MAX, &budget);
        assert!(budget.is_over() && budget.kept() < 1000);
    }
    // A real remark is no trouble.
    let budget = Budget::default();
    let long = format!("{}a: 1\n", "# a remark\n".repeat(1000));
    assert_eq!(parse(&long, 10, &budget).unwrap()[0].get("a"), &text("1"));
    assert!(budget.spent() < 1_000_000);
}
