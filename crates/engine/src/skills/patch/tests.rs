use serde_json::json;

use super::*;

fn with(text: &str, change: impl Fn(&mut Map<String, Value>)) -> String {
    let mut content = match text {
        "" => Map::new(),
        _ => serde_json::from_str(text).unwrap(),
    };
    change(&mut content);
    patched(text, &content).unwrap()
}

#[test]
fn everything_else_stays_as_it_was_written() {
    for text in [
        "{\n  \"allow\": [\"a\", \"b\"],\n\n  \"n\": 1.50,\n  \"twice\": 1,\n  \"twice\": 2\n}\n",
        "{\n\t\"o\": { \"x\": [ 1,2 ], \"y\": \"\\\"}{\\u00fc,\" }\n}",
        "{\r\n    \"a\": {}\r\n}\r\n",
        "{\"a\":1,\"b\":[true,null]}",
        "{ \"a\": 1 }",
        " { \"a\": 1,\n   \"b\": 2 }\n\n",
        "{\n  \"a\": 1\n, \"b\": 2\n}\n",
        "{\n    \"a\": 1\n  , \"b\": 2\n}",
    ] {
        let added = with(text, |content| {
            content.insert("new".to_owned(), json!({ "list": [{ "k": 1 }] }));
        });
        let before = text.trim_end().trim_end_matches('}').trim_end();
        assert!(added.starts_with(before), "{added}");
        let gone = with(&added, |content| {
            content.shift_remove("new");
        });
        assert_eq!(gone, text);
    }
}

#[test]
fn a_new_part_stands_like_its_neighbours() {
    let add = |content: &mut Map<String, Value>| {
        content.insert("b".to_owned(), json!([1]));
    };
    assert_eq!(with("", add), "{\n  \"b\": [\n    1\n  ]\n}\n");
    assert_eq!(with("{}", add), "{\n  \"b\": [\n    1\n  ]\n}");
    assert_eq!(with("{\"a\":0}", add), "{\"a\":0,\"b\":[1]}");
    assert_eq!(
        with("{\r\n\t\"a\": 0\r\n}", add),
        "{\r\n\t\"a\": 0,\r\n\t\"b\": [\r\n\t\t1\r\n\t]\r\n}"
    );
    assert_eq!(
        with("{\n  \"a\": 0\n, \"c\": 0\n}", add),
        "{\n  \"a\": 0\n, \"c\": 0\n, \"b\": [\n  1\n]\n}"
    );
    let push = |content: &mut Map<String, Value>| {
        content["l"].as_array_mut().unwrap().push(json!({ "k": 1 }));
    };
    assert_eq!(
        with("{\n  \"l\": [{ \"k\": 0 }]\n}", push),
        "{\n  \"l\": [{ \"k\": 0 },{\"k\":1}]\n}"
    );
    assert_eq!(
        with("{\n  \"l\": []\n}", push),
        "{\n  \"l\": [\n    {\n      \"k\": 1\n    }\n  ]\n}"
    );
}

#[test]
fn takes_out_and_changes_single_parts() {
    let text = "{\n  \"l\": [1,  2,\n   3], \"o\": {\"x\": 1, \"y\": 2}\n}";
    let list = |new: Value| {
        with(text, move |content| {
            content["l"] = new.clone();
        })
    };
    assert_eq!(list(json!([2, 3])), text.replace("1,  2", "2"));
    assert_eq!(list(json!([1, 3])), text.replace(",  2", ""));
    assert_eq!(list(json!([1, 2])), text.replace(",\n   3", ""));
    assert_eq!(
        list(json!([1, 9, 3])),
        text.replace('2', "9").replacen("\"y\": 9", "\"y\": 2", 1)
    );
    assert_eq!(list(json!([])), text.replace("1,  2,\n   3", ""));
    let first = with(text, |content| {
        content["o"].as_object_mut().unwrap().shift_remove("x");
    });
    assert_eq!(first, text.replace("\"x\": 1, ", ""));
}

#[test]
fn of_two_with_the_same_key_the_last_one_counts() {
    let text = "{\"a\": [1], \"a\": [2]}";
    let more = with(text, |content| {
        content["a"].as_array_mut().unwrap().push(json!(3));
    });
    assert_eq!(more, "{\"a\": [1], \"a\": [2,3]}");
    // The first one would count again.
    assert_eq!(patched(text, &Map::new()), None);
    assert_eq!(patched("[]", &Map::new()), None);
    assert_eq!(patched("{ // no\n}", &Map::new()), None);
}
