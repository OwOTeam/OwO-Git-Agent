//! Names that end up in a command, a variable or a header. Each kind has an
//! allow list: what does not fit is refused, not repaired.

const LONGEST: usize = 214;

fn made_of(text: &str, others: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || others.contains(c))
}

fn begins_well(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric())
}

/// The owner and the own name of an entry, such as `io.github.ann/demo`.
pub fn entry_name(name: &str) -> Option<(&str, &str)> {
    let (owner, own) = name.split_once('/')?;
    let fits = |part: &str| made_of(part, ".-_") && begins_well(part);
    let whole = !owner.contains("..") && !owner.ends_with('.');
    (fits(owner) && fits(own) && whole).then_some((owner, own))
}

/// `name` or `@owner/name`.
pub fn is_npm(name: &str) -> bool {
    let fits = |part: &str| made_of(part, ".-_~") && begins_well(part);
    match name.strip_prefix('@') {
        Some(rest) => rest
            .split_once('/')
            .is_some_and(|(owner, own)| fits(owner) && fits(own)),
        None => fits(name),
    }
}

pub fn is_pypi(name: &str) -> bool {
    let ends_well = name.ends_with(|c: char| c.is_ascii_alphanumeric());
    made_of(name, ".-_") && begins_well(name) && ends_well
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit())
}

/// Exactly the grammar of <https://semver.org>. What npm does not take for a
/// version, it takes for a tag, and its owner can move that. npm also refuses
/// numbers that JavaScript cannot count to.
pub fn is_npm_version(version: &str) -> bool {
    const MOST: u64 = (1 << 53) - 1;
    let short = |number: &str| is_number(number) && (number == "0" || !number.starts_with('0'));
    let counts = |number: &str| short(number) && number.parse().is_ok_and(|it: u64| it <= MOST);
    let word = |part: &str| made_of(part, "-");
    let (rest, build) = match version.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (version, None),
    };
    let (numbers, before) = match rest.split_once('-') {
        Some((numbers, before)) => (numbers, Some(before)),
        None => (rest, None),
    };
    let numbers: Vec<&str> = numbers.split('.').collect();
    version.len() <= LONGEST
        && numbers.len() == 3
        && numbers.into_iter().all(counts)
        && before.is_none_or(|before| {
            let fits = |part: &str| word(part) && (!is_number(part) || short(part));
            before.split('.').all(fits)
        })
        && build.is_none_or(|build| build.split('.').all(word))
}

/// Python counts in more ways than npm, for example `2025.10` or `1.0rc1`.
/// This is the form in which versions are published:
/// <https://packaging.python.org/en/latest/specifications/version-specifiers/>.
pub fn is_pypi_version(version: &str) -> bool {
    let (rest, own) = match version.split_once('+') {
        Some((rest, own)) => (rest, Some(own)),
        None => (version, None),
    };
    let rest = match rest.split_once('!') {
        Some((epoch, rest)) if is_number(epoch) => rest,
        Some(_) => return false,
        None => rest,
    };
    // Each ending at most once, and in this order. A missing one is fine.
    let without = |text: &str, names: &[&str]| -> Option<String> {
        let Some((start, number)) = names.iter().find_map(|name| text.rsplit_once(name)) else {
            return Some(text.to_owned());
        };
        is_number(number).then(|| start.to_owned())
    };
    let release = without(rest, &[".dev"])
        .and_then(|rest| without(&rest, &[".post"]))
        .and_then(|rest| without(&rest, &["rc", "a", "b"]));
    let own_fits = |own: &str| own.split('.').all(|part| made_of(part, ""));
    version.len() <= LONGEST
        && release.is_some_and(|it| it.contains('.') && it.split('.').all(is_number))
        && own.is_none_or(own_fits)
}

/// An image of a container, taken apart.
#[derive(Debug, PartialEq, Eq)]
pub struct Image<'a> {
    pub host: &'a str,
    /// With the server in front of it, as it was written.
    pub name: &'a str,
    pub tag: Option<&'a str>,
    /// The number of its content. Behind it is always the same.
    pub digest: Option<&'a str>,
}

/// `docker.io/ann/demo:1.2.0@sha256:…`. Without a server it is Docker Hub.
pub fn image(text: &str) -> Option<Image<'_>> {
    let (rest, digest) = match text.split_once('@') {
        Some((rest, digest)) => (rest, Some(digest)),
        None => (text, None),
    };
    let last = rest.rfind('/').map_or(0, |at| at + 1);
    let (name, tag) = match rest[last..].split_once(':') {
        Some((own, tag)) => (&rest[..last + own.len()], Some(tag)),
        None => (rest, None),
    };
    let parts: Vec<&str> = name.split('/').collect();
    // As Docker decides it: `localhost/box` is on this computer.
    let is_host = |part: &str| part.contains(['.', ':']) || part == "localhost";
    let named = parts.len() > 1 && is_host(parts[0]);
    let host = if named { parts[0] } else { "docker.io" };
    let path = &parts[usize::from(named)..];
    let fits = !path.is_empty()
        && made_of(host, ".-:")
        && begins_well(host)
        && path.iter().all(|part| {
            made_of(part, ".-_")
                && begins_well(part)
                && !part.chars().any(|c| c.is_ascii_uppercase())
        });
    let tag_fits = tag.is_none_or(|tag| made_of(tag, ".-_") && tag.len() <= 128);
    let digest_fits = digest.is_none_or(|digest| {
        digest.strip_prefix("sha256:").is_some_and(|number| {
            number.len() == 64 && number.chars().all(|c| c.is_ascii_hexdigit())
        })
    });
    (fits && tag_fits && digest_fits).then_some(Image {
        host,
        name,
        tag,
        digest,
    })
}

/// Names a version and not a line of versions, such as `latest`, `main` or `3`.
pub fn is_exact_tag(tag: &str) -> bool {
    let start = tag.strip_prefix('v').unwrap_or(tag);
    start.starts_with(|c: char| c.is_ascii_digit()) && start.contains(['.', '-'])
}

/// Everybody can look at what is there.
pub fn is_public_registry(host: &str) -> bool {
    const HOSTS: [&str; 7] = [
        "docker.io",
        "ghcr.io",
        "quay.io",
        "gcr.io",
        "mcr.microsoft.com",
        "public.ecr.aws",
        "registry.gitlab.com",
    ];
    HOSTS.contains(&host)
        || host
            .strip_suffix(".pkg.dev")
            .is_some_and(|it| made_of(it, "-"))
}

/// A variable that belongs to the package. Many others change the runner: where
/// it downloads from, what it loads first, or which programs it finds.
pub fn is_own_variable(name: &str) -> bool {
    const HARMLESS: [&str; 4] = [
        "NODE_ENV",
        "PYTHONUNBUFFERED",
        "PYTHONIOENCODING",
        "PYTHONUTF8",
    ];
    const BEGINNINGS: [&str; 17] = [
        "NPM_",
        "NODE_",
        "YARN_",
        "PNPM_",
        "COREPACK_",
        "BUN_",
        "UV_",
        "PIP_",
        "PYTHON",
        "VIRTUAL_ENV",
        "DOCKER_",
        "BUILDKIT_",
        "LD_",
        "DYLD_",
        "GIT_",
        "SSL_",
        "XDG_",
    ];
    const WHOLE: [&str; 26] = [
        "PATH",
        "PATHEXT",
        "HOME",
        "USER",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "PROGRAMDATA",
        "SHELL",
        "COMSPEC",
        "SYSTEMROOT",
        "WINDIR",
        "TMP",
        "TEMP",
        "TMPDIR",
        "IFS",
        "ENV",
        "BASH_ENV",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "OPENSSL_CONF",
        "GCONV_PATH",
        "PERL5OPT",
        "RUBYOPT",
    ];
    // Neither npm nor Windows tells small letters from large ones.
    let large = name.to_ascii_uppercase();
    let fits = made_of(name, "_") && !name.starts_with(|c: char| c.is_ascii_digit());
    let steers =
        BEGINNINGS.iter().any(|start| large.starts_with(start)) || WHOLE.contains(&large.as_str());
    fits && (!steers || HARMLESS.contains(&large.as_str()))
}

/// A header that belongs to the service, and not to the connection.
pub fn is_own_header(name: &str) -> bool {
    const TAKEN: [&str; 16] = [
        "accept",
        "accept-encoding",
        "connection",
        "content-encoding",
        "content-length",
        "content-type",
        "cookie",
        "expect",
        "host",
        "keep-alive",
        "origin",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "user-agent",
    ];
    let small = name.to_ascii_lowercase();
    let taken =
        TAKEN.contains(&small.as_str()) || small.starts_with("mcp-") || small.starts_with("proxy-");
    made_of(name, "-_") && !taken
}

/// What stands in the braces of a value, such as `{token}`.
pub fn is_blank(name: &str) -> bool {
    made_of(name, "_-")
}
