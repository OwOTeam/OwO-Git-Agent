//! A package to run on this computer. An entry only gives the name, the version
//! and arguments: which program runs it, and how, is decided here.

use super::filling::{Answers, Form, Part, Piece, Text, asked, shown};
use super::text::is_plain;
use super::{Argument, Input, Package, Refusal, Runner, Setting, Way, names};
use crate::words;

pub(super) fn way(package: &Package) -> Result<Way, Refusal> {
    let runner = match package.kind.as_str() {
        "npm" => Runner::Npx,
        "pypi" => Runner::Uvx,
        "oci" => Runner::Docker,
        _ => return Err(Refusal::OtherKind),
    };
    if package.transport != "stdio" {
        return Err(Refusal::OtherKind);
    }
    let what = match runner {
        Runner::Npx => from_npm(package)?,
        Runner::Uvx => from_pypi(package)?,
        Runner::Docker => image(package)?,
    };
    let mut form = Form::default();
    let mut variables = Variables::default();
    for input in &package.variables {
        variables.add(input, &input.name, &mut form)?;
    }
    before(runner, &package.before, &mut form, &mut variables)?;
    let mut parts = vec![Part::fixed(match runner {
        Runner::Npx => &["npx", "-y"],
        Runner::Uvx => &["uvx"],
        Runner::Docker => &["docker", "run", "-i", "--rm"],
    })];
    if runner == Runner::Docker {
        // Only the name: the value would stand in the command line.
        parts.extend(variables.all.iter().map(|(name, text)| Part {
            needs: asked(text).into_iter().map(str::to_owned).collect(),
            ..Part::fixed(&["-e", name])
        }));
    }
    parts.push(Part::fixed(&[&what.package]));
    for (at, argument) in package.after.iter().enumerate() {
        parts.extend(self::argument(argument, at, &mut form)?);
    }
    let settings = form.done()?;
    let line = shown_line(&parts, &settings, &Answers::new()).ok_or(Refusal::Arguments)?;
    Ok(Way::Program {
        runner,
        line,
        host: what.host,
        moving: what.moving,
        fixed: variables.fixed(),
        variables: variables.all,
        settings,
        parts,
    })
}

struct What {
    /// With its version, as one word of the command.
    package: String,
    host: String,
    moving: bool,
}

/// An address of a registry that is not the usual one means other packages
/// under the same names.
fn is_usual(package: &Package, hosts: &[&str]) -> bool {
    let place = package.registry.trim_end_matches('/');
    let host = place.strip_prefix("https://").unwrap_or(place);
    place.is_empty() || hosts.contains(&host)
}

fn from_npm(package: &Package) -> Result<What, Refusal> {
    if !is_usual(package, &["registry.npmjs.org"]) {
        return Err(Refusal::ElsewhereFrom);
    }
    if !names::is_npm(&package.name) {
        return Err(Refusal::BadName);
    }
    if !names::is_npm_version(&package.version) {
        return Err(Refusal::NoVersion);
    }
    Ok(What {
        package: format!("{}@{}", package.name, package.version),
        host: "npmjs.org".to_owned(),
        moving: false,
    })
}

fn from_pypi(package: &Package) -> Result<What, Refusal> {
    if !is_usual(package, &["pypi.org", "files.pythonhosted.org"]) {
        return Err(Refusal::ElsewhereFrom);
    }
    if !names::is_pypi(&package.name) {
        return Err(Refusal::BadName);
    }
    if !names::is_pypi_version(&package.version) {
        return Err(Refusal::NoVersion);
    }
    Ok(What {
        package: format!("{}@{}", package.name, package.version),
        host: "pypi.org".to_owned(),
        moving: false,
    })
}

fn image(package: &Package) -> Result<What, Refusal> {
    let image = names::image(&package.name).ok_or(Refusal::BadName)?;
    if !names::is_public_registry(image.host) || !is_usual(package, &[image.host]) {
        return Err(Refusal::ElsewhereFrom);
    }
    // Older entries give the version beside the name.
    let beside = Some(package.version.as_str()).filter(|it| !it.is_empty());
    let tag = image.tag.or(beside).filter(|tag| names::is_exact_tag(tag));
    let whole = match (image.digest, tag) {
        (Some(digest), Some(tag)) => format!("{}:{tag}@{digest}", image.name),
        (Some(digest), None) => format!("{}@{digest}", image.name),
        (None, Some(tag)) => format!("{}:{tag}", image.name),
        (None, None) => return Err(Refusal::NoVersion),
    };
    // Together they have to be a proper name again.
    names::image(&whole).ok_or(Refusal::NoVersion)?;
    Ok(What {
        host: image.host.to_owned(),
        moving: image.digest.is_none(),
        package: whole,
    })
}

#[derive(Default)]
struct Variables {
    all: Vec<(String, Text)>,
}

impl Variables {
    fn add(&mut self, input: &Input, name: &str, form: &mut Form) -> Result<(), Refusal> {
        if !names::is_own_variable(name) || !input.value.as_deref().is_none_or(is_plain) {
            return match input.required || input.value.is_some() {
                true => Err(Refusal::Arguments),
                false => Ok(()),
            };
        }
        // Some entries name a variable here and again among the arguments.
        if !self.all.iter().any(|(known, _)| known == name) {
            let text = form.text("variable", input, name);
            self.all.push((name.to_owned(), text));
        }
        Ok(())
    }

    /// The values nobody is asked about.
    fn fixed(&self) -> Vec<String> {
        let fixed = self.all.iter().filter(|(_, text)| asked(text).is_empty());
        fixed
            .map(|(name, text)| format!("{name}={}", shown(text, &[], &Answers::new())))
            .collect()
    }
}

/// Arguments for the runner itself can give away more rights, or lead to
/// another package. Only what the command contains anyway is let through.
fn before(
    runner: Runner,
    arguments: &[Argument],
    form: &mut Form,
    variables: &mut Variables,
) -> Result<(), Refusal> {
    for argument in arguments {
        let Argument { named, input, .. } = argument;
        let value = input.value.as_deref().unwrap_or_default();
        let word = if *named { input.name.as_str() } else { value };
        let alone = !named || value.is_empty();
        match (runner, word) {
            // Optional, and nobody is asked about it.
            _ if input.value.is_none() && !input.required && !is_own_flag(runner, word) => {}
            _ if alone && is_own_flag(runner, word) => {}
            (Runner::Docker, "-e" | "--env") if *named => {
                let (name, value) = match value.split_once('=') {
                    Some((name, value)) => (name, Some(value.to_owned())),
                    None => (value, None),
                };
                let own = Input {
                    value,
                    ..input.clone()
                };
                variables.add(&own, name, form)?;
            }
            _ => return Err(Refusal::Arguments),
        }
    }
    Ok(())
}

fn is_own_flag(runner: Runner, word: &str) -> bool {
    match runner {
        Runner::Npx => matches!(word, "-y" | "--yes"),
        Runner::Uvx => false,
        Runner::Docker => matches!(word, "run" | "-i" | "--interactive" | "--rm"),
    }
}

/// An argument of the package. `None` if it is optional and has no value: the
/// package then decides by itself.
fn argument(argument: &Argument, at: usize, form: &mut Form) -> Result<Option<Part>, Refusal> {
    let Argument { named, hint, input } = argument;
    let flag = Piece::Fixed(input.name.clone());
    if *named
        && (!input.name.starts_with('-')
            || !is_plain(&input.name)
            || input.name.contains(char::is_whitespace))
    {
        return match input.required || input.value.is_some() {
            true => Err(Refusal::Arguments),
            false => Ok(None),
        };
    }
    if input.value.is_none() && !input.required {
        return Ok(None);
    }
    if *named && input.switch && input.value.is_none() {
        return Ok(Some(Part {
            words: vec![vec![flag]],
            needs: Vec::new(),
        }));
    }
    if !input.value.as_deref().is_none_or(is_plain) {
        return Err(Refusal::Arguments);
    }
    let name = match (&input.value, *named, hint.is_empty()) {
        // The names in the braces say more.
        (Some(_), _, _) => String::new(),
        (None, true, _) => input.name.clone(),
        (None, false, false) => hint.clone(),
        (None, false, true) => format!("{}", at + 1),
    };
    // Looked at on its own first: what is left out must not ask anything.
    let mut own = Form::default();
    let text = own.text("argument", input, &name);
    if own.is_secret(&text) {
        return match own.is_required(&text) {
            true => Err(Refusal::SecretInSight),
            false => Ok(None),
        };
    }
    let text = form.text("argument", input, &name);
    let needs = asked(&text).into_iter().map(str::to_owned).collect();
    let words = if *named {
        vec![vec![flag], text]
    } else {
        vec![text]
    };
    Ok(Some(Part { words, needs }))
}

/// The command as far as it is known. Optional parts come when they are filled in.
pub(super) fn shown_line(
    parts: &[Part],
    settings: &[Setting],
    answers: &Answers,
) -> Option<String> {
    let sure = |id: &String| {
        let needed = |setting: &Setting| setting.id == *id && setting.required;
        answers.contains_key(id) || settings.iter().any(needed)
    };
    let known = parts.iter().filter(|part| part.needs.iter().all(sure));
    let words = known.flat_map(|part| part.words.iter());
    let words = words.map(|word| shown(word, settings, answers));
    line(&words.collect::<Vec<_>>())
}

/// One line for all words. `None` if it could be read in another way.
pub(super) fn line(words: &[String]) -> Option<String> {
    let quoted = words.iter().map(|word| {
        let plain =
            !word.is_empty() && !word.contains(|c: char| c.is_whitespace() || "\"'".contains(c));
        match (plain, word.contains('"'), word.contains('\'')) {
            (true, _, _) => Some(word.clone()),
            (false, false, _) => Some(format!("\"{word}\"")),
            (false, true, false) => Some(format!("'{word}'")),
            (false, true, true) => None,
        }
    });
    let line = quoted.collect::<Option<Vec<_>>>()?.join(" ");
    (words::split(&line).as_deref() == Some(words)).then_some(line)
}
