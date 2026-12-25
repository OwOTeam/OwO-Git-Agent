//! Which branches an older protection is for. GitHub compares names like
//! `File.fnmatch` of Ruby with `FNM_PATHNAME`: `*` stays within one part of the
//! name, and `**/` stands for any number of parts.

enum Piece {
    Star,
    Any,
    One(char),
    /// `[a-c]`, or `[!a-c]` for all others.
    Set {
        not: bool,
        ranges: Vec<(char, char)>,
    },
}

pub fn fits(pattern: &str, name: &str) -> bool {
    let wanted: Vec<&str> = pattern.split('/').collect();
    let parts: Vec<&str> = name.split('/').collect();
    let last = wanted.len() - 1;
    // At the end there is no `/` after it, so it is like a single `*`.
    let any_number = |at: usize| wanted[at] == "**" && at < last;
    compare(wanted.len(), parts.len(), any_number, |at, part| {
        part_fits(wanted[at], parts[part])
    })
}

fn part_fits(pattern: &str, part: &str) -> bool {
    let pieces = pieces(pattern);
    let letters: Vec<char> = part.chars().collect();
    let star = |at: usize| matches!(pieces[at], Piece::Star);
    compare(pieces.len(), letters.len(), star, |at, letter| {
        let letter = letters[letter];
        match &pieces[at] {
            Piece::Star | Piece::Any => true,
            Piece::One(wanted) => *wanted == letter,
            Piece::Set { not, ranges } => {
                let within = |(from, to): &(char, char)| (*from..=*to).contains(&letter);
                ranges.iter().any(within) != *not
            }
        }
    })
}

/// Works with positions, for letters as well as for parts. Only the last star
/// has to be tried again, so a strange pattern cannot take long.
fn compare(
    wanted: usize,
    there: usize,
    star: impl Fn(usize) -> bool,
    same: impl Fn(usize, usize) -> bool,
) -> bool {
    let (mut at, mut seen) = (0, 0);
    let mut last_star: Option<(usize, usize)> = None;
    while seen < there {
        if at < wanted && star(at) {
            last_star = Some((at, seen));
            at += 1;
        } else if at < wanted && same(at, seen) {
            at += 1;
            seen += 1;
        } else if let Some((star_at, taken)) = last_star {
            // It takes one more.
            last_star = Some((star_at, taken + 1));
            at = star_at + 1;
            seen = taken + 1;
        } else {
            return false;
        }
    }
    (at..wanted).all(star)
}

fn pieces(pattern: &str) -> Vec<Piece> {
    let letters: Vec<char> = pattern.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&letter) = letters.get(at) {
        at += 1;
        found.push(match letter {
            '*' => Piece::Star,
            '?' => Piece::Any,
            '\\' if at < letters.len() => {
                at += 1;
                Piece::One(letters[at - 1])
            }
            '[' => match set(&letters[at..]) {
                Some((piece, length)) => {
                    at += length;
                    piece
                }
                None => Piece::One('['),
            },
            other => Piece::One(other),
        });
    }
    found
}

/// What comes after `[`, and how long it is.
fn set(letters: &[char]) -> Option<(Piece, usize)> {
    let end = letters.iter().position(|&letter| letter == ']')?;
    let not = matches!(letters.first(), Some('!' | '^'));
    let inside = &letters[usize::from(not)..end];
    let mut ranges = Vec::new();
    let mut at = 0;
    while at < inside.len() {
        if at + 2 < inside.len() && inside[at + 1] == '-' {
            ranges.push((inside[at], inside[at + 2]));
            at += 3;
        } else {
            ranges.push((inside[at], inside[at]));
            at += 1;
        }
    }
    Some((Piece::Set { not, ranges }, end + 1))
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn a_star_stays_within_one_part() {
        let cases = [
            ("main", "main", true),
            ("main", "maintain", false),
            ("ma*", "main", true),
            ("*", "main", true),
            ("*", "release/1", false),
            // Both are examples of GitHub.
            ("qa/*", "qa/foo", true),
            ("qa/*", "qa/foo/bar", false),
            ("qa/**/*", "qa/foo/bar/foobar/hello-world", true),
            ("qa/**/*", "qa/foo", true),
            ("qa/**/*", "qa", false),
            ("**/fix", "fix", true),
            ("**/fix", "a/b/fix", true),
            ("release/**", "release/1", true),
            ("release/**", "release/1/2", false),
            ("*release*", "a-release-b", true),
            ("v?.[0-9]", "v1.7", true),
            ("v?.[!0-9]", "v1.7", false),
            ("a\\*", "a*", true),
            ("a\\*", "ab", false),
            ("a[", "a[", true),
        ];
        for (pattern, name, expected) in cases {
            assert_eq!(fits(pattern, name), expected, "{pattern} {name}");
        }
    }

    #[test]
    fn a_strange_pattern_does_not_take_long() {
        let pattern = "*a".repeat(200) + "b";
        assert!(!fits(&pattern, &"a".repeat(400)));
        let folders = "**/a/".repeat(100) + "b";
        assert!(!fits(&folders, &("a/".repeat(200) + "a")));
    }
}
