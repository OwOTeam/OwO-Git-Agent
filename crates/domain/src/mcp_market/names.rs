//! Names that end up in a command, a variable or a header. Each kind has an
//! allow list: what does not fit is refused, not repaired.

use crate::packages::version::Version;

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

/// Three numbers with an optional ending: a range or `latest` is not a version.
pub fn is_npm_version(version: &str) -> bool {
    made_of(version, ".-+") && begins_well(version) && Version::parse(version).is_some()
}

/// Python counts in more ways than npm, for example `2025.10` or `1.0rc1`.
pub fn is_pypi_version(version: &str) -> bool {
    let starts = version.starts_with(|c: char| c.is_ascii_digit());
    starts && version.contains('.') && made_of(version, ".+!") && !version.ends_with('.')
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
    let named = parts.len() > 1 && (parts[0].contains('.') || parts[0].contains(':'));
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
