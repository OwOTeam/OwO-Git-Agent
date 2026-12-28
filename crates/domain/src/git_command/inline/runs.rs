//! What a command means, once all of its words are there: Git itself, a way to
//! another folder, or a program that starts others.

use super::pieces::{Around, Input, Place, Word};
use super::reader::{Manner, Reader};
use super::words::{
    FIND_RUNS, GOES, GOES_BACK, GOES_FOR_NOW, GOING, LINE_TAKERS, OWN_STARTERS, QUIET, RESERVED,
    SETTERS, SHELLS, STARTERS, moves_git, name_of, names_git, start_after, starts_something,
};
use super::{Found, InLine, Shell, read};
use crate::git_command::front::is_place;
use crate::git_command::lists::WITH_VALUE;
use crate::git_command::parts;
use crate::work::line::is_assignment;

impl Reader<'_> {
    /// What a command finds around it.
    pub(super) fn here(&self, certain: bool, lost: bool) -> Around {
        let mut place = self.place.clone();
        place.lost |= lost;
        Around {
            certain: certain && self.certain,
            place,
        }
    }

    pub(super) fn run(&mut self, mut words: &[Word], input: &Input, mut around: Around) {
        while let Some((first, rest)) = words.split_first() {
            let name = name_of(&first.text);
            let is = |names: &[&str]| names.contains(&name.as_str());
            if is_assignment(&first.text) {
                let is_quiet = !first.odd && QUIET.contains(&first.text.as_str());
                around.certain &= is_quiet;
                self.alone &= is_quiet && !self.manner.reserve;
                if moves_git(&first.text) {
                    around.place.lost = true;
                    self.place.lost |= rest.is_empty();
                }
                words = rest;
            } else if self.is_power() && first.text.starts_with('$') {
                return self.assigned(first, rest, input, around);
            } else if is(&RESERVED) {
                (self.certain, self.alone) = (false, false);
                around.certain = false;
                words = rest;
            } else if name == "git" {
                self.launches.other = true;
                self.alone &= first.text == "git";
                return self.git(words, input, &around);
            } else if is(&OWN_STARTERS) {
                (around.certain, self.alone) = (false, false);
                let options = rest.iter().take_while(|word| word.text.starts_with('-'));
                if self.manner.reserve
                    && name == "command"
                    && options
                        .clone()
                        .any(|word| matches!(word.text.as_str(), "-v" | "-V"))
                {
                    self.launches.other = true;
                    return;
                }
                words = &rest[options.count()..];
            } else if is(&STARTERS) {
                (around.certain, self.alone) = (false, false);
                if self.manner.reserve
                    && name == "env"
                    && let Some((option, args)) = rest.split_first()
                {
                    let text = &option.text;
                    if matches!(text.as_str(), "-S" | "--split-string") {
                        return self.lines_among(&args[..args.len().min(1)], &around);
                    }
                    if text.starts_with("-S") || text.starts_with("--split-string=") {
                        return self.lines_among(&rest[..1], &around);
                    }
                }
                let Some(start) = start_after(&name, rest, self.manner.reserve) else {
                    if self.manner.reserve && name != "watch" {
                        self.launches.other = true;
                        return;
                    }
                    return self.lines_among(rest, &around);
                };
                around.place.lost |= rest[..start].iter().any(|word| {
                    let text = &word.text;
                    moves_git(text) || text.starts_with("-C") || text.starts_with("--chdir")
                });
                words = &rest[start..];
            } else if is(&GOES) || is(&GOES_FOR_NOW) || is(&GOES_BACK) {
                self.alone &= !self.manner.reserve;
                self.launches.other = true;
                return self.go(&name, rest);
            } else {
                self.alone = false;
                return self.other(&name, rest, input, &around);
            }
        }
    }

    fn git(&mut self, words: &[Word], input: &Input, around: &Around) {
        let args: Vec<String> = words[1..].iter().map(|word| word.text.clone()).collect();
        let lost = around.place.lost || is_lost(&words[1..], &args);
        let command = InLine {
            args,
            input: None,
            folders: around.place.folders.clone(),
            certain: around.certain && !lost && words.iter().all(|word| !word.odd),
            lost,
        };
        self.commands.push((command, input.text));
    }

    /// `cd`, `pushd` and `popd`, in the words of all shells.
    fn go(&mut self, name: &str, rest: &[Word]) {
        if GOES_BACK.contains(&name) {
            let before = self
                .places
                .pop()
                .filter(|_| rest.is_empty() && self.certain);
            return match before {
                Some(place) => self.place = place,
                None => self.place.lost = true,
            };
        }
        let is_for_now = GOES_FOR_NOW.contains(&name);
        if is_for_now {
            self.places.push(self.place.clone());
        }
        let is_option = |word: &&Word| {
            !word.quoted && GOING.iter().any(|one| one.eq_ignore_ascii_case(&word.text))
        };
        let mut folders = rest.iter().filter(|word| !is_option(word));
        let folder = match (folders.next(), folders.next()) {
            (None, _) if !is_for_now => self.manner.home,
            (Some(word), None) if !word.odd && !word.text.starts_with(['-', '+']) => {
                Some(word.text.as_str())
            }
            _ => None,
        };
        let Some(folder) = folder else {
            self.place.lost = true;
            return;
        };
        self.place.enter(folder);
        // Nobody knows whether it goes there. Further in, it is the same project.
        let leads_out = self.place.folders.len() == 1 && self.place.is_whole();
        self.place.lost |= !self.certain && (leads_out || folder.contains(".."));
    }

    /// `$x = git push` in PowerShell.
    fn assigned(&mut self, first: &Word, rest: &[Word], input: &Input, mut around: Around) {
        (around.certain, self.alone) = (false, false);
        self.place.lost |= moves_git(&first.text);
        if let Some((_, value)) = first.text.split_once('=') {
            let line = format!("{value} {}", joined(rest));
            self.deeper(&line, self.manner.shell, &around);
        } else if let Some((sign, rest)) = rest.split_first()
            && sign.text == "="
        {
            self.deep(|own| own.run(rest, input, around));
        }
    }

    /// Programs of which only a few are known to start others.
    fn other(&mut self, name: &str, rest: &[Word], input: &Input, around: &Around) {
        let shell = self.manner.shell;
        let unsure = Around {
            certain: false,
            ..around.clone()
        };
        match name {
            "find" => {
                self.launches.other = true;
                let ends = |word: &Word| word.text == ";" || word.text == "+";
                for part in rest.split(ends) {
                    let runs = |word: &Word| FIND_RUNS.contains(&word.text.as_str());
                    let Some(at) = part.iter().position(runs) else {
                        continue;
                    };
                    let mut unsure = unsure.clone();
                    // Then it runs beside each file.
                    unsure.place.lost |= part[at].text.ends_with("dir");
                    self.deep(|own| own.run(&part[at + 1..], &Input::default(), unsure));
                }
            }
            "eval" | "iex" | "invoke-expression" => self.deeper(&joined(rest), shell, &unsure),
            "trap" => {
                self.launches.other = true;
                if let Some(line) = rest.first() {
                    self.deeper(&line.text, shell, &unsure);
                }
            }
            "cmd" => {
                let gets = |word: &Word| {
                    let sign = word.text.trim_start_matches('/');
                    sign.len() < word.text.len() && matches!(sign, "c" | "C" | "k" | "K")
                };
                if let Some(at) = rest.iter().position(gets) {
                    // Its signs are not those of a shell either.
                    let line = joined(&rest[at + 1..]);
                    self.deeper(&line, Shell::PowerShell, &unsure);
                }
            }
            "powershell" | "pwsh" => {
                let gets = |word: &Word| {
                    let option = word.text.to_ascii_lowercase();
                    option == "-c" || option.starts_with("-co")
                };
                match rest.iter().position(gets) {
                    Some(at) => {
                        let line = joined(&rest[at + 1..]);
                        self.deeper(&line, Shell::PowerShell, &unsure);
                    }
                    None => self.lines_among(rest, &unsure),
                }
            }
            _ if SHELLS.contains(&name) || LINE_TAKERS.contains(&name) => {
                self.shell(rest, input, around);
            }
            _ if SETTERS.contains(&name) => {
                self.launches.other = true;
                self.place.lost |= rest.iter().any(|word| moves_git(&word.text));
            }
            _ if self.manner.reserve => self.launches.command(name, rest),
            _ => {}
        }
    }

    /// A shell gets its line as a word, or from its input.
    fn shell(&mut self, rest: &[Word], input: &Input, around: &Around) {
        // `-c`, or together with others, such as `-lc`.
        let gets_line = |word: &Word| {
            let letters = word.text.strip_prefix('-');
            letters.is_some_and(|all| !all.starts_with('-') && all.ends_with('c'))
        };
        let shell = Shell::Posix;
        if let Some(at) = rest.iter().position(gets_line) {
            let is_line = |word: &&Word| !word.text.starts_with('-');
            if let Some(line) = rest[at + 1..].iter().find(is_line) {
                let certain = around.certain && !line.odd;
                let around = Around {
                    certain,
                    ..around.clone()
                };
                self.deeper(&line.text, shell, &around);
            }
            return;
        }
        let from_input = |word: &Word| matches!(word.text.as_str(), "-" | "-s" | "/dev/stdin");
        let has_script = rest.iter().any(|word| !word.text.starts_with(['-', '+']));
        if has_script && !rest.iter().any(from_input) {
            self.launches.other = true;
            // `script` and `su` can also get a program.
            if let Some(start) = rest.iter().position(|word| starts_something(word, false)) {
                let mut unsure = around.clone();
                unsure.certain = false;
                self.deep(|own| own.run(&rest[start..], &Input::default(), unsure));
            }
            return;
        }
        if let Some(line) = &input.said {
            return self.deeper(&line.text, shell, around);
        }
        // Its own text, or that of whoever hands it on.
        for mark in &mut self.marks {
            mark.runs = Some(around.clone());
        }
        if input.text.is_none() && names_git(&self.line[self.row..self.at]) {
            self.add_unread();
        }
    }

    /// Words that are a line by themselves, as in `watch 'git pull'`.
    fn lines_among(&mut self, words: &[Word], around: &Around) {
        for word in words {
            let text = word.text.as_str();
            let text = text.strip_prefix("--split-string=").unwrap_or(text);
            let text = text.strip_prefix("-S").unwrap_or(text);
            if self.manner.reserve || names_git(text) {
                self.deeper(text, self.manner.shell, around);
            }
        }
    }

    /// How deep a line inside of this one may go. `None` if nobody reads it.
    pub(super) fn one_less(&mut self, line: &str) -> Option<usize> {
        let depth = self.depth.checked_sub(1);
        if depth.is_none() && names_git(line) {
            self.add_unread();
        }
        depth
    }

    /// Another line inside of this one.
    pub(super) fn deeper(&mut self, line: &str, shell: Shell, around: &Around) {
        if let Some(depth) = self.one_less(line) {
            let found = read(
                line,
                Manner {
                    shell,
                    ..self.manner
                },
                depth,
            );
            let is_known = shell == Shell::Posix;
            let certain = around.certain && is_known;
            let around = Around {
                certain,
                ..around.clone()
            };
            self.adopt(found, &around);
        }
    }

    pub(super) fn adopt(&mut self, found: Found, around: &Around) {
        self.launches.include(found.launches);
        for mut command in found.commands {
            around.place.around(&mut command);
            command.certain &= around.certain && !command.lost;
            // Its input is known already, or it is not.
            let text = command.input.take().map(|input| {
                self.texts.push(Some(input));
                self.texts.len() - 1
            });
            self.commands.push((command, text));
        }
    }
}

fn joined(words: &[Word]) -> String {
    let words: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
    words.join(" ")
}

/// Whether only the shell knows where a command of Git runs: the words in front
/// of its name say so.
fn is_lost(words: &[Word], args: &[String]) -> bool {
    let options = parts(args).map_or(args.len(), |parts| parts.options.len() + 1);
    let mut before: Option<&Word> = None;
    words.iter().take(options).any(|word| {
        // `-c user.name="$NAME"` is one word, and says nothing about the place.
        let is_value = before.is_some_and(|option| {
            WITH_VALUE.contains(&option.text.as_str()) && !is_place(&option.text)
        });
        before = Some(word);
        word.odd && !(is_value && word.quoted)
    })
}

impl Place {
    fn is_whole(&self) -> bool {
        self.folders
            .first()
            .is_some_and(|first| super::pieces::is_whole(first))
    }
}
