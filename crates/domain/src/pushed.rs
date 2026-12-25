//! Reads what `git push --porcelain` says: where it goes, and what becomes of
//! each branch there. Git and the server know that, whatever is set up here.

use crate::rehearsal::Touched;

/// One address with everything that is sent there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// As Git writes it: without a password, and not shortened.
    pub url: String,
    pub refs: Vec<Sent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// Full name here. Empty if something is deleted.
    pub from: String,
    /// Full name there.
    pub to: String,
    pub how: How,
    /// What was there before, as a short id.
    pub old: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Same,
    Forward,
    /// Commits that are there now would be gone.
    Forced,
    New,
    Deleted,
    Refused,
}

impl Sent {
    /// The name there if it is a branch.
    pub fn branch(&self) -> Option<&str> {
        self.to.strip_prefix("refs/heads/")
    }

    pub fn is_tag(&self) -> bool {
        self.to.starts_with("refs/tags/")
    }

    pub fn changes(&self) -> bool {
        !matches!(self.how, How::Same | How::Refused)
    }
}

/// Tags that are sent, replaced or deleted: a letter as for files, and the
/// name. A remote with several addresses gets the same ones at each.
pub fn tags(to: &[Destination]) -> Vec<Touched> {
    let mut found: Vec<Touched> = Vec::new();
    for sent in to.iter().flat_map(|there| &there.refs) {
        let kind = match sent.how {
            How::New => 'A',
            How::Forward | How::Forced => 'M',
            How::Deleted => 'D',
            How::Same | How::Refused => continue,
        };
        let Some(name) = sent.to.strip_prefix("refs/tags/") else {
            continue;
        };
        if !found.iter().any(|tag| tag.path == name) {
            let path = name.to_owned();
            found.push(Touched { kind, path });
        }
    }
    found
}

/// What is new for the server, by the names here.
pub fn tips(to: &[Destination]) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    for sent in to.iter().flat_map(|there| &there.refs) {
        let here = sent.from.as_str();
        if sent.changes() && !here.is_empty() && !found.contains(&here) {
            found.push(here);
        }
    }
    found
}

/// A line such as `*\trefs/heads/a:refs/heads/a\t[new branch]` belongs to the
/// address in the last line that begins with `To`.
pub fn parse_push(told: &str) -> Vec<Destination> {
    let mut found: Vec<Destination> = Vec::new();
    for line in told.lines() {
        if let Some(url) = line.strip_prefix("To ") {
            found.push(Destination {
                url: url.to_owned(),
                refs: Vec::new(),
            });
            continue;
        }
        if let (Some(sent), Some(destination)) = (sent(line), found.last_mut()) {
            destination.refs.push(sent);
        }
    }
    found
}

fn sent(line: &str) -> Option<Sent> {
    let mut fields = line.split('\t');
    let how = match fields.next()? {
        "=" => How::Same,
        " " => How::Forward,
        "+" => How::Forced,
        "*" => How::New,
        "-" => How::Deleted,
        "!" => How::Refused,
        _ => return None,
    };
    let (from, to) = fields.next()?.split_once(':')?;
    // `1234567..89abcde`, with three dots if it is forced.
    let old = fields.next().unwrap_or_default().split_once("..");
    let old = old.map(|(old, _)| old);
    let is_id = |id: &&str| id.len() >= 4 && id.bytes().all(|byte| byte.is_ascii_hexdigit());
    Some(Sent {
        from: from.to_owned(),
        to: to.to_owned(),
        how,
        old: old.filter(is_id).map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_has_its_own_branches() {
        // Written by Git 2.56 for `push.default=matching` and two addresses.
        let told = "To github.com:eva/demo.git\n \
            \trefs/heads/main:refs/heads/main\tf81dc77..1d10741\n\
            +\trefs/heads/topic:refs/heads/topic\t93bee19...0e3fb99 (forced update)\n\
            =\trefs/heads/old:refs/heads/old\t[up to date]\n\
            Done\n\
            To github.com:ann/demo.git\n\
            *\trefs/heads/topic:refs/heads/new\t[new branch]\n\
            -\t:refs/heads/main\t[deleted]\n\
            *\trefs/tags/v1:refs/tags/v1\t[new tag]\n\
            Would set upstream of 'topic' to 'new' of 'origin'\n\
            Done\n";
        let found = parse_push(told);
        let short = |at: usize| {
            let refs = found[at].refs.iter();
            let each = refs.map(|sent| (sent.how, sent.branch(), sent.old.as_deref()));
            each.collect::<Vec<_>>()
        };
        assert_eq!(found[0].url, "github.com:eva/demo.git");
        assert_eq!(
            short(0),
            [
                (How::Forward, Some("main"), Some("f81dc77")),
                (How::Forced, Some("topic"), Some("93bee19")),
                (How::Same, Some("old"), None),
            ]
        );
        assert_eq!(found[1].url, "github.com:ann/demo.git");
        assert_eq!(
            short(1),
            [
                (How::New, Some("new"), None),
                (How::Deleted, Some("main"), None),
                (How::New, None, None),
            ]
        );
        assert!(found[1].refs[2].is_tag() && !found[0].refs[2].changes());
        assert_eq!(parse_push("Everything up-to-date\n"), []);
    }

    #[test]
    fn says_what_happens_to_tags() {
        let told = "To /srv/shop.git\n \trefs/heads/main:refs/heads/main\ta..b\n\
                    *\trefs/tags/v1:refs/tags/v1\t[new tag]\n\
                    +\trefs/tags/v2:refs/tags/v2\ta...b (forced update)\n\
                    -\t:refs/tags/v3\t[deleted]\n\
                    =\trefs/tags/v4:refs/tags/v4\t[up to date]\n\
                    !\trefs/tags/v5:refs/tags/v5\t[rejected] (already exists)\nDone\n";
        let tags = tags(&parse_push(told));
        let read: Vec<_> = tags.iter().map(|t| (t.kind, t.path.as_str())).collect();
        assert_eq!(read, [('A', "v1"), ('M', "v2"), ('D', "v3")]);
        // Neither what is deleted nor what is there already.
        let new = ["refs/heads/main", "refs/tags/v1", "refs/tags/v2"];
        assert_eq!(tips(&parse_push(told)), new);
    }
}
