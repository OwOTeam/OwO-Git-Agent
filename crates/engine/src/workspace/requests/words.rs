//! What an agent is told about its request.

pub const DONE: &str = "Done. The user agreed.";
pub const FAILED: &str = "The user agreed, but Git could not do it.";
pub const NOBODY: &str = "Nobody answered in time. Nothing was done, and the request is over. \
                      Tell the user what you wanted to do, and ask again only when they are there.";

/// For a line that a hook holds. The next time, nobody is there to ask.
pub const CLOSING: &str = "OwO! Git Agent is being closed, so the user cannot decide about this any more. \
                           Nothing was done. You may run the same command again.";

/// The user agreed to something of which nothing would be left.
pub fn unsaved(why: &str) -> String {
    format!(
        "Nothing was done. The user agreed, but this program makes a backup first, and that did not work: \
         {why}. Tell them, and do not try it in another way."
    )
}

pub fn refusal(reason: &str, never: bool) -> String {
    let next = match (never, reason.is_empty()) {
        (true, _) => {
            "They do not want to be asked again in this project. Do not try it in another way."
        }
        (false, true) => "Do not try another way before you have talked to them.",
        (false, false) => "Change it as they say before you ask again.",
    };
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(" They wrote: {reason:?}.")
    };
    format!("The user looked at it and said no. Nothing was done.{reason} {next}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_agent_what_a_refusal_means() {
        let plain = refusal("", false);
        assert!(plain.contains("Nothing was done.") && plain.contains("talked to them"));
        let better = refusal("In English,\nplease", false);
        assert!(
            better.contains(r#"They wrote: "In English,\nplease"."#),
            "{better}"
        );
        assert!(better.ends_with("before you ask again."));
        assert!(refusal("x", true).contains("do not want to be asked again"));
    }
}
