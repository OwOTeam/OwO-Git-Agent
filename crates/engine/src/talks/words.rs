//! Tells the words of the user from what programs put into a conversation.

/// Who a request comes from.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Words {
    User(String),
    /// When a conversation gets too long, Claude Code goes on with a summary
    /// that it wrote itself.
    Summary(String),
    /// A command of the program, such as `/model`.
    Command(String),
    /// The user stopped the agent.
    Interruption,
    Nothing,
}

/// The words of a request in a conversation with Claude Code, which marks its
/// own summaries.
pub(super) fn claude(text: &str, is_summary: bool) -> Words {
    // MATCHED: what Claude Code itself writes. Never translate these.
    const SKILL: &str = "Base directory for this skill:";
    const STOPPED: &str = "[Request interrupted by user";
    if text.starts_with(SKILL) {
        return Words::Nothing;
    }
    if text.starts_with(STOPPED) {
        return Words::Interruption;
    }
    match own_words(text) {
        Some(text) if is_summary => Words::Summary(text),
        Some(text) => Words::User(text),
        None => command(text).map_or(Words::Nothing, Words::Command),
    }
}

/// A message that another conversation sent: what the program calls it, and the
/// words.
pub(super) fn letter(text: &str) -> Option<(&str, &str)> {
    // MATCHED: what Claude Code itself writes. Never translate these.
    const START: &str = "<cross-session-message ";
    const END: &str = "</cross-session-message>";
    let at = text.find(START)?;
    // The user may write about it, too.
    let is_own = text[..at].lines().count() <= 1;
    let (head, rest) = text[at + START.len()..].split_once('>')?;
    let (_, from) = head.split_once("from=\"")?;
    let (from, _) = from.split_once('"')?;
    let (words, _) = rest.rsplit_once(END)?;
    is_own.then_some((from, words))
}

/// How something ended that ran on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Notice<'a> {
    pub task: &'a str,
    pub call: Option<&'a str>,
    pub status: &'a str,
}

/// What Claude Code tells the agent about a command or a helper in the
/// background. `None` for news in between. A watch whose time is over has no
/// status, only a last line in the news.
pub(super) fn notice(text: &str) -> Option<Notice<'_>> {
    // MATCHED: what Claude Code itself writes. Never translate these.
    let text = text.trim_start();
    let text = text.strip_prefix("<task-notification>")?;
    let tag = |name: &str| {
        let (_, rest) = text.split_once(&format!("<{name}>"))?;
        let (value, _) = rest.split_once(&format!("</{name}>"))?;
        Some(value.trim())
    };
    Some(Notice {
        task: tag("task-id")?,
        call: tag("tool-use-id"),
        status: tag("status").or_else(|| {
            tag("event")
                .filter(|news| is_over(news))
                .map(|_| "completed")
        })?,
    })
}

fn is_over(news: &str) -> bool {
    let last = news.lines().rfind(|line| !line.trim().is_empty());
    // MATCHED: looked up on 2026-12-26 in records of Claude Code 2.1, now and before.
    let signs = ["[Monitor expired after ", "[Monitor timed out"];
    last.is_some_and(|last| signs.iter().any(|sign| last.trim_start().starts_with(sign)))
}

/// The name of a command that was typed instead of a request.
fn command(text: &str) -> Option<String> {
    let (_, rest) = text.split_once("<command-name>")?;
    let (name, _) = rest.split_once("</command-name>")?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Removes what programs put into a request: notes, tags and hidden comments.
/// Returns `None` if nothing of the user's own is left.
pub(super) fn own_words(text: &str) -> Option<String> {
    let text = decoded(text);
    let text = without(&text, "<system-reminder>", "</system-reminder>");
    let text = without(&text, "<!--", "-->");
    let text = without(&text, "(App note", ")");
    let lines = text.lines().map(str::trim_end);
    let lines = lines.filter(|line| {
        !line.starts_with("<pasted_content") && !line.starts_with("</pasted_content")
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    let text = text.trim();
    // Whole messages from programs start with a tag, such as `<command-name>`.
    (!text.is_empty() && !text.starts_with('<')).then(|| text.to_owned())
}

fn without(text: &str, start: &str, end: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(start) {
        let Some(length) = rest[at..].find(end) else {
            break;
        };
        result.push_str(&rest[..at]);
        rest = &rest[at + length + end.len()..];
    }
    result.push_str(rest);
    result
}

/// Some versions save the first request with `\u8bf7` instead of the character.
fn decoded(text: &str) -> String {
    if text.matches("\\u").count() < 4 {
        return text.to_owned();
    }
    let quoted = format!("\"{}\"", text.replace('"', "\\\"").replace('\n', "\\n"));
    serde_json::from_str(&quoted).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_claude_code_wrote_itself() {
        let user = |text: &str| Words::User(text.to_owned());
        assert_eq!(claude("fix it", false), user("fix it"));
        assert_eq!(claude("so far", true), Words::Summary("so far".into()));
        for (written, words) in [
            ("[Request interrupted by user]", Words::Interruption),
            (
                "[Request interrupted by user for tool use]",
                Words::Interruption,
            ),
            ("Base directory for this skill: /x", Words::Nothing),
            (
                "<command-message>clear</command-message>\n<command-name>/clear</command-name>",
                Words::Command("/clear".to_owned()),
            ),
            (
                "<local-command-stdout>x</local-command-stdout>",
                Words::Nothing,
            ),
        ] {
            assert_eq!(claude(written, false), words);
        }
        // The user may write about it, too.
        let quoted = "Why does it say [Request interrupted by user]?";
        assert_eq!(claude(quoted, false), user(quoted));
    }

    #[test]
    fn reads_what_others_and_the_program_say() {
        let sent = "Another session sent a message:\n<cross-session-message from=\"local_a\" from-name=\"Lead\">\nGo on\n</cross-session-message>\n\nNote";
        assert_eq!(letter(sent), Some(("local_a", "\nGo on\n")));
        let quoted = format!("Why is this here?\nIt says:\n{sent}");
        assert_eq!(letter(&quoted), None);
        assert_eq!(letter("Go on"), None);

        let note = "<task-notification>\n<task-id>b1</task-id>\n<tool-use-id>t1</tool-use-id>\n<status>failed</status>\n</task-notification>";
        let read = notice(note).unwrap();
        assert_eq!(
            (read.task, read.call, read.status),
            ("b1", Some("t1"), "failed")
        );
        assert_eq!(notice(&note.replace("status", "event")), None);
        let news =
            |text: &str| note.replace("<status>failed</status>", &format!("<event>{text}</event>"));
        let over = news(
            "FAILED one\n[Monitor expired after 30m with 5 events delivered. Re-arm it if you still need the watch.]",
        );
        assert_eq!(notice(&over).map(|read| read.status), Some("completed"));
        // The command itself may print such words somewhere.
        assert_eq!(
            notice(&news("[Monitor expired after 30m]\nFAILED two")),
            None
        );
        assert_eq!(notice(&format!("What is {note}?")), None);
    }

    #[test]
    fn a_summary_only_stands_where_a_conversation_begins() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("x.jsonl");
        let lines = [
            r#"{"type":"user","timestamp":"1","cwd":"/a","isCompactSummary":true,"message":{"content":"Before"}}"#,
            r#"{"type":"assistant","timestamp":"2","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"Going on"}]}}"#,
            r#"{"type":"user","timestamp":"3","message":{"content":"fix it"}}"#,
            r#"{"type":"user","timestamp":"4","isCompactSummary":true,"message":{"content":"Later: \""}}"#,
            r#"{"type":"assistant","timestamp":"5","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"Fixed"}]}}"#,
        ];
        std::fs::write(&file, lines.join("\n")).unwrap();
        let place = super::super::Place {
            folder: "/a".into(),
            below: false,
        };
        let entry =
            super::super::entry(file.clone(), owo_git_domain::board::Agent::Claude).unwrap();
        let talk = super::super::Read::default()
            .read(entry, &[place])
            .unwrap()
            .talk;
        let asks = talk.unwrap().requests.clone();
        let short: Vec<_> = asks
            .iter()
            .map(|ask| (ask.text.as_str(), ask.reply.as_str(), ask.summary))
            .collect();
        assert_eq!(
            short,
            [("Before", "Going on", true), ("fix it", "Fixed", false)]
        );
        // Shown to the user, the agent says it.
        let said =
            super::super::transcript::read(&file, super::super::Agent::Claude, false).unwrap();
        let short: Vec<_> = said.iter().map(|said| said.text.as_str()).collect();
        assert_eq!(short, ["Before\n\nGoing on", "fix it", "Fixed"]);
    }

    #[test]
    fn keeps_only_what_the_user_wrote() {
        for (text, own) in [
            (
                "<!-- reply 1 -->\n> a\n(App note, not part.)\n\nyes",
                Some("> a\n\n\nyes"),
            ),
            (
                "fix it\n<system-reminder>x\ny</system-reminder>",
                Some("fix it"),
            ),
            ("<command-name>/clear</command-name>", None),
            ("  \n", None),
            (r"\u8bf7\u4f60\u5e2e\u6211", Some("请你帮我")),
            (r"C:\users and \u12", Some(r"C:\users and \u12")),
        ] {
            assert_eq!(own_words(text).as_deref(), own, "{text}");
        }
    }
}
