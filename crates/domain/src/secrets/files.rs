//! What the name of a file says about secrets in it.

/// How closely a file is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Care {
    /// Settings: every password that is written out counts, also a weak one.
    Settings,
    /// Commands and workflows: values that look random, with or without quotes.
    Script,
    /// Programs: values that look random and are in quotes.
    Code,
    /// Tests, texts and translations: only known keys.
    Text,
    /// Made by programs and full of numbers that look like keys.
    Nothing,
}

const SETTINGS: &[&str] = &[
    "yaml",
    "yml",
    "ini",
    "toml",
    "json",
    "json5",
    "jsonc",
    "properties",
    "conf",
    "cfg",
    "cnf",
    "config",
    "xml",
    "plist",
    "tfvars",
    "tfstate",
    "hcl",
    "env",
    "envrc",
    "settings",
    "htaccess",
    "pgpass",
    "netrc",
    "npmrc",
    "pypirc",
    "yarnrc",
    "reg",
    "ovpn",
    "service",
    "credentials",
];
const TEXTS: &[&str] = &[
    "md", "markdown", "mdx", "txt", "rst", "adoc", "html", "htm", "svg", "csv", "po", "arb",
];
const SCRIPTS: &[&str] = &[
    "sh", "bash", "zsh", "fish", "ps1", "psm1", "bat", "cmd", "mk", "nix",
];
const LOCKS: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "deno.lock",
    "cargo.lock",
    "poetry.lock",
    "pipfile.lock",
    "uv.lock",
    "composer.lock",
    "gemfile.lock",
    "go.sum",
    "go.work.sum",
    "flake.lock",
    "pubspec.lock",
    "packages.lock.json",
    "gradle.lockfile",
    "verification-metadata.xml",
];

pub fn care_for(path: &str) -> Care {
    let path = path.replace('\\', "/").to_lowercase();
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let within = |names: &[&str]| folders.split('/').any(|folder| names.contains(&folder));
    if LOCKS.contains(&name)
        || [".min.js", ".min.css", ".map", ".snap"]
            .iter()
            .any(|end| name.ends_with(end))
        || within(&["node_modules", "vendor", "bower_components"])
    {
        return Care::Nothing;
    }
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let example = is_example(name);
    let test = within(&[
        "test",
        "tests",
        "spec",
        "specs",
        "e2e",
        "__tests__",
        "testdata",
        "conformance",
        "fixtures",
        "mocks",
        "examples",
        "docs",
    ]) || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.starts_with("test_");
    let words = within(&[
        "i18n",
        "locale",
        "locales",
        "lang",
        "langs",
        "translations",
        "l10n",
    ]);
    // The databases of a workflow live for a minute, and their passwords too.
    let workflow = path.starts_with(".github/workflows/")
        || path.contains("/.github/workflows/")
        || name == ".gitlab-ci.yml";
    if workflow {
        return Care::Script;
    }
    if test || words || example || TEXTS.contains(&ending) {
        Care::Text
    } else if SETTINGS.contains(&ending)
        || name.starts_with(".env")
        || name.starts_with("dockerfile")
    {
        Care::Settings
    } else if SCRIPTS.contains(&ending) || matches!(name, "makefile" | "justfile" | "jenkinsfile") {
        Care::Script
    } else {
        Care::Code
    }
}

/// `.env.example`, `settings.sample.yaml` and `config.dist` show others what to
/// fill in.
fn is_example(name: &str) -> bool {
    let words = [
        "example", "sample", "template", "tpl", "tmpl", "dist", "defaults", "schema",
    ];
    name.split('.').skip(1).any(|part| words.contains(&part)) || name.starts_with("example.")
}

/// Files that are not meant for a repository, whatever is in them.
pub fn is_private(path: &str) -> bool {
    let path = path.replace('\\', "/").to_lowercase();
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", &path));
    // Templates, as Helm has them, are filled in elsewhere.
    if is_example(name) || folders.split('/').any(|folder| folder == "templates") {
        return false;
    }
    let keys = ["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];
    let names = [
        ".netrc",
        "_netrc",
        ".git-credentials",
        ".pgpass",
        ".my.cnf",
        ".htpasswd",
        ".dockercfg",
        ".s3cfg",
        ".vault-token",
        "credentials.json",
        "client_secret.json",
        "service-account.json",
        "service_account.json",
        "secrets.json",
        "secrets.yaml",
        "secrets.yml",
        "secrets.toml",
        "kubeconfig",
        "terraform.tfstate",
    ];
    let endings = [
        ".pem",
        ".key",
        ".p12",
        ".pfx",
        ".jks",
        ".keystore",
        ".kdbx",
        ".ppk",
        ".ovpn",
        ".tfvars",
        ".mobileprovision",
    ];
    name == ".env"
        || name.starts_with(".env.")
        // `production.env`, as Docker uses it.
        || name.ends_with(".env")
        || keys.contains(&name)
        || names.contains(&name)
        || endings.iter().any(|end| name.ends_with(end))
}
