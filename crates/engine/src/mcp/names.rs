//! Names of tools, the way providers of models accept them.

/// The longest name every provider accepts.
const LONGEST: usize = 64;

/// Only some letters are allowed, and no name twice.
pub fn free_name(server: &str, tool: &str, taken: impl Fn(&str) -> bool) -> String {
    let plain = |text: &str| -> String {
        let letter = |c: char| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        };
        text.chars().map(letter).collect()
    };
    let mut name = format!("mcp_{}_{}", plain(server), plain(tool));
    name.truncate(LONGEST);
    let mut number = 2;
    while taken(&name) {
        let ending = format!("_{number}");
        name.truncate(LONGEST - ending.len());
        name.push_str(&ending);
        number += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tools_so_that_every_provider_accepts_them() {
        let free = |_: &str| false;
        assert_eq!(
            free_name("GitHub 工具", "get.issue", free),
            "mcp_GitHub____get_issue"
        );
        assert_eq!(free_name("x", &"long".repeat(40), free).len(), LONGEST);
        let taken = |name: &str| name == "mcp_a_b";
        assert_eq!(free_name("a", "b", taken), "mcp_a_b_2");
    }
}
