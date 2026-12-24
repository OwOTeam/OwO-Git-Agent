use super::*;

fn scan(care: Care, text: &str) -> Vec<(Level, Kind, String)> {
    let mut scanner = Scanner::new(care);
    text.lines()
        .flat_map(|line| {
            let hits = scanner.line(line);
            hits.into_iter()
                .map(|hit| (hit.level, hit.kind, line[hit.start..hit.end].to_owned()))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn values(care: Care, text: &str) -> Vec<String> {
    scan(care, text)
        .into_iter()
        .map(|(.., value)| value)
        .collect()
}

/// Put together here, so that no other scanner stops at this file.
fn key(start: &str, length: usize) -> String {
    let letters = "q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQeUiO0";
    let rest: String = letters.chars().cycle().take(length).collect();
    format!("{start}{rest}")
}

#[test]
fn knows_the_keys_of_services_everywhere() {
    for (start, length, service) in [
        ("ghp_", 36, "GitHub"),
        ("glpat-", 20, "GitLab"),
        ("AKIA", 16, "AWS"),
        ("AIza", 35, "Google"),
        ("sk-ant-api03-", 95, "Anthropic"),
        ("sk-", 32, "AI"),
        ("sk_live_", 24, "Stripe"),
        ("npm_", 36, "npm"),
    ] {
        let secret = key(start, length);
        for line in [
            format!("x = {secret}"),
            format!("\"{secret}\","),
            format!("see {secret}."),
            format!("?k={secret}&a=1"),
        ] {
            let hits = Scanner::new(Care::Text).line(&line);
            assert_eq!(hits.len(), 1, "{line}");
            assert_eq!(
                (hits[0].level, hits[0].service),
                (Level::Stop, Some(service)),
                "{line}"
            );
            assert_eq!(line[hits[0].start..hits[0].end], secret);
        }
    }
    for line in [
        "sk-learn-is-a-library-for-machines-and-people",
        "risk-aversionaversionaversionaversionaversion",
        "AKIAIOSFODNN7EXAMPLE",
        "ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        "ghp_0123456789abcdefghij",
        "MYAKIA2345",
        "npm_config_registry",
    ] {
        assert_eq!(scan(Care::Text, line), [], "{line}");
    }
}

#[test]
fn finds_passwords_in_all_kinds_of_settings() {
    for (line, value) in [
        ("DB_PASSWORD=hunter2", "hunter2"),
        ("export DB_PASSWORD='hunter2'", "hunter2"),
        ("password: hunter2", "hunter2"),
        ("  password: hunter2 # for the test server", "hunter2"),
        ("db_password = \"hunter2\"", "hunter2"),
        ("\"dbPassword\": \"hunter2\",", "hunter2"),
        ("spring.datasource.password=hunter2", "hunter2"),
        ("requirepass=hunter2", ""),
        ("smtp_pass: 123456", "123456"),
        ("apiKey: a1b2c3", "a1b2c3"),
        ("AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI", "wJalrXUtnFEMI"),
        ("<password>hunter2</password>", "hunter2"),
        ("<user name=\"a\" password=\"hunter2\"/>", "hunter2"),
        ("<add key=\"DbPassword\" value=\"hunter2\"/>", "hunter2"),
        (
            "Server=db;User Id=sa;Password=hunter2;Encrypt=true",
            "hunter2",
        ),
        ("\"Default\": \"Server=db;Pwd=hunter2;\"", "hunter2"),
        (
            "\"auth\": \"dXNlcjpodW50ZXIyaHVudGVyMg==\"",
            "dXNlcjpodW50ZXIyaHVudGVyMg==",
        ),
        ("//registry.example.org/:_authToken=abc123", "abc123"),
        (
            "machine git.example.org login me password hunter2",
            "hunter2",
        ),
        ("command: server --password hunter2 --port 1", "hunter2"),
        ("define('DB_PASSWORD', 'hunter2');", "hunter2"),
        ("'password' => 'hunter2',", "hunter2"),
        ("DATABASE_URL=postgres://me:hunter2@db:5432/x", "hunter2"),
        ("PASSWORD_2=hunter2", "hunter2"),
        ("password: ${DB_PASSWORD:-hunter2}", "hunter2"),
        ("client-secret: hunter2", "hunter2"),
        ("- name: DB_PASSWORD\n  value: hunter2", "hunter2"),
        ("- name: DB_PASSWORD\n  value: \"hunter2\"", "hunter2"),
        ("<key>Password</key>\n<string>hunter2</string>", "hunter2"),
    ] {
        let found = values(Care::Settings, line);
        let wanted: Vec<&str> = if value.is_empty() {
            vec![]
        } else {
            vec![value]
        };
        assert_eq!(found, wanted, "{line}");
    }
}

#[test]
fn leaves_ordinary_settings_alone() {
    for line in [
        "DB_PASSWORD=",
        "DB_PASSWORD=${DB_PASSWORD}",
        "password: \"{{ vault_password }}\"",
        "password: $PASSWORD",
        "password: change-me",
        "password: <your password>",
        "password_policy: strict",
        "passwordFile: /etc/x",
        "tokenLifetime: 3600",
        "secretName: web-tls",
        "secretKeyRef:",
        "password: null",
        "password: ~",
        "password: ********",
        "password: !vault |",
        "password: ENC[AES256_GCM,data:x]",
        "password: %DB_PASSWORD%",
        "token: ${{ secrets.TOKEN }}",
        "# password is set elsewhere",
        "password: is asked at the start",
        "password: {",
        "\"password\": {\"type\": \"string\"}",
        "\"settings.password\": \"Password\"",
        "\"password\": \"密码\"",
        "bypass: on",
        "max_tokens: 4096",
        "key: value",
        "primaryKey: id",
        "tokens: 5",
        "compass: north",
        "password: [",
        "PASSWORD_FILE=/run/secrets/db",
        "https://user:password@example.com",
        "keyboard: de",
        "authors: a",
        "- name: DB_USER\n  value: me",
        "id-token: write",
        "db_password: /run/secrets/db:ro",
        "secret: ./secrets/db.txt",
        "password: ${DB_PASSWORD:?missing}",
        "password: ${DB_PASSWORD:-}",
        "password: ${DB_PASSWORD:-postgres}",
        "url: postgres://postgres:postgres@localhost:5432/x",
        "url: postgres://me:dev-only@db:5432/x",
        "- name: DB_PASSWORD\n  valueFrom:\n    secretKeyRef: x\n  value: x",
    ] {
        assert_eq!(scan(Care::Settings, line), [], "{line}");
    }
}

#[test]
fn asks_about_random_values_in_programs() {
    let secret = key("", 32);
    for line in [
        format!("const apiKey = \"{secret}\";"),
        format!("password: string = '{secret}';"),
        format!("API_TOKEN = '{secret}'"),
        format!("client.set_secret(token=\"{secret}\")"),
    ] {
        assert_eq!(
            scan(Care::Code, &line),
            [(Level::Ask, Kind::Random, secret.clone())],
            "{line}"
        );
        assert_eq!(scan(Care::Text, &line), [], "{line}");
    }
    for line in [
        "let token = parse(\"x\");",
        "password = input(\"Your password\")",
        "const token = 'session-token-name';",
        "\"\"\"Authorization, token revocation.\"\"\"",
        "secret == \"a1b2c3d4e5f6g7h8i9\"",
        "password: string;",
        "if password == other {",
        "const PASSWORD = 'password';",
        "token: &str,",
        "key(\"a1b2\", token, 3)",
    ] {
        assert_eq!(scan(Care::Code, line), [], "{line}");
    }
}

#[test]
fn stops_at_private_keys_and_addresses_with_passwords() {
    let body = key("", 64);
    let whole = format!(
        "a\n-----BEGIN RSA PRIVATE KEY-----\n{body}\npassword=hunter2\n-----END RSA PRIVATE KEY-----\npassword=hunter3\n"
    );
    let found = scan(Care::Settings, &whole);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].0, found[0].1), (Level::Stop, Kind::PrivateKey));
    assert_eq!(found[1].2, "hunter3");
    let line =
        format!("key = \"-----BEGIN PRIVATE KEY-----\\n{body}\\n-----END PRIVATE KEY-----\"");
    assert_eq!(scan(Care::Text, &line).len(), 1);
    for text in [
        "-----BEGIN PUBLIC KEY-----",
        "-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----",
        "re.compile(r\"-----BEGIN [A-Z ]*PRIVATE KEY-----\")",
        "line.contains(\"-----BEGIN \") && line.contains(\"PRIVATE KEY-----\")",
    ] {
        assert_eq!(scan(Care::Settings, text), [], "{text}");
    }
    // A name of a key without the key does not hide what comes below.
    let named = "a: \"-----BEGIN PRIVATE KEY-----\"\npassword: hunter2";
    assert_eq!(values(Care::Settings, named), ["hunter2"]);

    let of = |line| {
        scan(Care::Code, line)
            .into_iter()
            .map(|(level, kind, _)| (level, kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        of("url = 'https://me:hunter2@git.example.org/x'"),
        [(Level::Stop, Kind::Address)]
    );
    assert_eq!(
        of("url = 'postgres://me:hunter2@localhost/x'"),
        [(Level::Ask, Kind::Address)]
    );
    assert_eq!(of("url = 'https://git.example.org/a:b@c'"), []);
    assert_eq!(
        of(concat!(
            "curl -H 'Authorization: Bearer ",
            "9f8e7d6c5b4a3f2e1d'"
        )),
        [(Level::Ask, Kind::Login)]
    );
    assert_eq!(of("curl -H \"Authorization: Bearer $TOKEN\""), []);
    assert_eq!(of("Authorization: `Bearer ${token}`"), []);
    assert_eq!(of("password = 'hunter2' # gitleaks:allow"), []);
}

#[test]
fn looks_closer_at_settings_than_at_tests() {
    for path in [
        "config.yaml",
        "a/b/config.ini",
        ".env",
        ".env.local",
        "deploy/prod.env",
        "app.config",
        "appsettings.json",
        "Dockerfile",
        "x.tfvars",
        ".npmrc",
    ] {
        assert_eq!(care_for(path), Care::Settings, "{path}");
    }
    for path in ["build.sh", "Makefile", ".github/workflows/ci.yml"] {
        assert_eq!(care_for(path), Care::Script, "{path}");
    }
    for path in ["src/main.rs", "a.py", "a.tsx"] {
        assert_eq!(care_for(path), Care::Code, "{path}");
    }
    for path in [
        ".env.example",
        "tests/config.yaml",
        "README.md",
        "src/i18n/de.json",
        "a/x.spec.ts",
        "docs/a.yaml",
    ] {
        assert_eq!(care_for(path), Care::Text, "{path}");
    }
    for path in [
        "package-lock.json",
        "a/Cargo.lock",
        "web/node_modules/x/a.json",
        "x.min.js",
    ] {
        assert_eq!(care_for(path), Care::Nothing, "{path}");
    }
    for path in [
        ".env",
        "a/.env.production",
        "prod.env",
        "server.PEM",
        "a\\id_ed25519",
        "x/credentials.json",
        "a.tfvars",
    ] {
        assert!(is_private(path), "{path}");
    }
    for path in [
        ".npmrc",
        "settings.example.env",
        "helm/templates/secrets.yaml",
        ".env.example",
        "id_ed25519.pub",
        "environment.ts",
        "keys.md",
        "src/main.rs",
        "config.yaml",
    ] {
        assert!(!is_private(path), "{path}");
    }
}

#[test]
fn never_shows_a_short_password() {
    assert_eq!(hint("hunter2"), "•••");
    assert_eq!(hint(&key("ghp_", 36)), "ghp_…");
}

#[test]
fn asks_about_random_values_in_commands() {
    let secret = key("", 32);
    for line in [
        format!("export API_TOKEN={secret}"),
        format!("API_KEY: {secret}"),
    ] {
        assert_eq!(values(Care::Script, &line), std::slice::from_ref(&secret));
        assert_eq!(scan(Care::Code, &line), [], "{line}");
    }
    for line in [
        "POSTGRES_PASSWORD: postgres",
        "TOKEN=$(cat token.txt)",
        "API_KEY=\"$1\"",
    ] {
        assert_eq!(scan(Care::Script, line), [], "{line}");
    }
}
