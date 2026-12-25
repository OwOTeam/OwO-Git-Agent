//! Rules for ignored files, checked against real Git.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_engine::git::RulePlace;

fn shop() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("own-rules", "*.swp\n");
    let own = repo.path.join("own-rules");
    repo.git(&["config", "core.excludesFile", own.to_str().unwrap()]);
    repo.write("known.log", "1\n");
    repo.git(&["add", "known.log"]);
    repo.write(".gitignore", "build/\n*.log\n.env\n");
    repo.write("sub/.gitignore", "!keep/*.log\n");
    repo.commit("rules");
    repo.write(".env", "x\n");
    repo.write("build/deep/a.o", "x\n");
    repo.write("build/.gitignore", "nothing\n");
    repo.write("cache/.gitignore", "*\n");
    repo.write("cache/deep/b", "x\n");
    repo.write("sub/logs/1.log", "x\n");
    repo.write("sub/logs/deep/2.log", "x\n");
    repo.write("sub/keep/3.log", "x\n");
    repo.write("sub/mixed/4.log", "x\n");
    repo.write("sub/mixed/new.txt", "x\n");
    repo
}

#[tokio::test]
async fn finds_all_files_with_rules() {
    let repo = shop();
    let rules = repo.engine().ignore_rules(10).await.unwrap();
    let paths: Vec<_> = rules
        .files
        .iter()
        .filter(|file| file.place == RulePlace::Project)
        .map(|file| file.path.as_str())
        .collect();
    // The one in `cache` ignores itself. The one in `build` has no effect.
    assert_eq!(paths, [".gitignore", "cache/.gitignore", "sub/.gitignore"]);
    assert_eq!(rules.files[0].text, "build/\n*.log\n.env\n");
    let of = |place| rules.files.iter().find(|file| file.place == place).unwrap();
    assert!(of(RulePlace::Copy).path.ends_with("exclude"));
    assert_eq!(of(RulePlace::User).text, "*.swp\n");
    assert_eq!(rules.without_effect, ["known.log"]);
    assert!(!rules.more);
}

#[tokio::test]
async fn lists_what_is_ignored_folder_by_folder() {
    let repo = shop();
    let git = repo.engine();
    let all = git.ignored(100).await.unwrap();
    assert_eq!(
        all.paths,
        [".env", "build/", "cache/", "sub/logs/", "sub/mixed/4.log"]
    );
    assert!(git.ignored(2).await.unwrap().more);
    let inside = async |folder: &str| git.ignored_in(folder, 100).await.unwrap().paths;
    assert_eq!(
        inside("build").await,
        ["build/deep/", "build/.gitignore"].map(str::to_owned)
    );
    assert_eq!(inside("build/deep/").await, ["build/deep/a.o"]);
    // No rule names this folder, but everything in it is ignored.
    assert_eq!(
        inside("sub/logs").await,
        ["sub/logs/deep/", "sub/logs/1.log"]
    );
    assert_eq!(inside("sub/mixed").await, ["sub/mixed/4.log"]);
    assert!(git.ignored_in("../repo/build", 100).await.is_err());
    assert!(git.ignored_in(".git", 100).await.is_err());
}

#[tokio::test]
async fn names_the_rule_behind_it() {
    let repo = shop();
    let git = repo.engine();
    let reason = git.ignore_reason("build/deep/a.o").await.unwrap().unwrap();
    assert_eq!((reason.source.as_str(), reason.line), (".gitignore", 1));
    assert_eq!(reason.rule, "build/");
    let reason = git.ignore_reason("cache/deep/b").await.unwrap().unwrap();
    assert_eq!(reason.source, "cache/.gitignore");
    // Taken back in, not ignored at all, known already, and only its files.
    for path in ["sub/keep/3.log", "file.txt", "known.log", "sub/logs/"] {
        assert_eq!(git.ignore_reason(path).await.unwrap(), None, "{path}");
    }
    // Windows allows no such name.
    let odd = if cfg!(windows) {
        "a b c.swp"
    } else {
        "a b\n c.swp"
    };
    repo.write(odd, "x\n");
    let reason = git.ignore_reason(odd).await.unwrap().unwrap();
    assert!(reason.source.ends_with("own-rules"));
}

/// The trial says the same as Git after the rules were really written.
#[tokio::test]
async fn a_trial_foretells_what_new_rules_do() {
    let repo = shop();
    // Tracked files, a repository inside and rules inside of an ignored folder.
    repo.write("inner/.git/HEAD", "ref: refs/heads/main\n");
    repo.git(&["init", "-q", "inner"]);
    repo.write("build/.gitignore", "*.o\n");
    let git = repo.engine();
    let ignored = || {
        let list = repo.git(&["ls-files", "--others", "--ignored", "--exclude-standard"]);
        let names = list.lines().map(str::to_owned);
        names.collect::<std::collections::BTreeSet<_>>()
    };
    let before = ignored();
    let status = repo.git(&["status", "--porcelain"]);
    let old = repo.read(".gitignore");
    let new = "*.log\n*.txt\ninner/\n";
    let trial = git.try_rules(RulePlace::Project, ".gitignore", new, 100);
    let trial = trial.await.unwrap();
    // Nothing has happened yet.
    assert_eq!(repo.read(".gitignore"), old);
    assert_eq!(repo.git(&["status", "--porcelain"]), status);

    let save = git.save_rules(RulePlace::Project, ".gitignore", &old, new);
    save.await.unwrap();
    let after = ignored();
    let difference = |a: &std::collections::BTreeSet<String>, b| -> Vec<String> {
        a.difference(b).cloned().collect()
    };
    assert_eq!(trial.more.paths, difference(&after, &before));
    assert_eq!(trial.less.paths, difference(&before, &after));
    assert_eq!(trial.more.paths, ["inner/", "sub/mixed/new.txt"]);
    // `build/deep/a.o` stays ignored because of the rules in `build`.
    assert_eq!(trial.less.paths, [".env", "build/.gitignore"]);
    assert_eq!(trial.less.count, 2);
    // Named from now on as well, but Git knows it already.
    assert_eq!(trial.kept.paths, ["file.txt"]);

    // An old view must not overwrite it. Exchanged, the change is taken back.
    let again = git.save_rules(RulePlace::Project, ".gitignore", &old, "");
    assert_eq!(again.await.unwrap_err().code, "file_changed");
    let back = git.save_rules(RulePlace::Project, ".gitignore", new, &old);
    back.await.unwrap();
    assert_eq!(ignored(), before);
}

#[tokio::test]
async fn rules_for_this_copy_stay_out_of_the_project() {
    let repo = shop();
    let git = repo.engine();
    let trial = git.try_rules(RulePlace::Copy, "", "/sub/mixed/\n", 100);
    assert_eq!(trial.await.unwrap().more.paths, ["sub/mixed/new.txt"]);
    let old = repo.read(".git/info/exclude");
    let save = git.save_rules(RulePlace::Copy, "", &old, "/sub/mixed/\n");
    save.await.unwrap();
    // Only what the rules take back in is still new.
    assert_eq!(repo.git(&["status", "--porcelain"]).trim(), "?? sub/keep/");

    for (place, path) in [
        (RulePlace::User, ""),
        (RulePlace::Project, "file.txt"),
        (RulePlace::Project, "../.gitignore"),
        (RulePlace::Project, ".git/.gitignore"),
    ] {
        let error = git.save_rules(place, path, "", "x\n").await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{path}");
        assert!(git.try_rules(place, path, "x\n", 1).await.is_err());
    }
}

#[cfg(unix)]
#[tokio::test]
async fn does_not_look_through_links() {
    use std::os::unix::fs::symlink;
    let repo = shop();
    let outside = repo.path.with_file_name("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("secret.log"), "x").unwrap();
    symlink(&outside, repo.path.join("away")).unwrap();
    symlink(&outside, repo.path.join("build/away")).unwrap();
    let git = repo.engine();
    for folder in ["away", "build/away"] {
        let error = git.ignored_in(folder, 100).await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{folder}");
    }
}

#[tokio::test]
async fn offers_rules_for_a_new_file() {
    let repo = shop();
    let git = repo.engine();
    let path = "sub/mixed/new.txt";
    let choices = git.rule_choices(path).await.unwrap();
    let found: Vec<_> = choices
        .iter()
        .map(|choice| (choice.place, choice.rules[0].rule.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (RulePlace::Project, "/sub/mixed/new.txt"),
            (RulePlace::Project, "/mixed/new.txt"),
            (RulePlace::Copy, "/sub/mixed/new.txt"),
        ]
    );
    // Each of them does what it says.
    for choice in &choices {
        for rule in &choice.rules {
            let trial = git.try_rules(choice.place, &choice.path, &rule.text, 10);
            let more = trial.await.unwrap().more.paths;
            let expected: &[&str] = match rule.folder.as_deref() {
                Some("sub/") => &["sub/keep/3.log", path],
                _ => &[path],
            };
            assert_eq!(more, expected, "{} in {}", rule.rule, choice.path);
        }
    }
    let error = git.rule_choices("known.log").await.unwrap_err();
    assert_eq!(error.code, "git_already_tracked");

    // Without any rules, the file at the top is offered and can be made.
    let bare = TestRepo::new();
    bare.write("a [1].txt", "x\n");
    let git = bare.engine();
    let choice = git.rule_choices("a [1].txt").await.unwrap().remove(0);
    let rule = &choice.rules[0];
    let save = git.save_rules(choice.place, &choice.path, &choice.text, &rule.text);
    save.await.unwrap();
    assert_eq!(bare.git(&["status", "--porcelain"]).trim(), "?? .gitignore");
}

#[tokio::test]
async fn offers_rules_for_a_folder_and_those_around_it() {
    let repo = shop();
    repo.write("web/kept/known.js", "x\n");
    repo.write("web/.gitignore", "*.map\n");
    repo.commit("web");
    for file in ["web/kept/new.js", "web/lib/x/a.js", "web/lib/b.js"] {
        repo.write(file, "x\n");
    }
    let git = repo.engine();
    let rules = async |path: &str| -> Vec<String> {
        let choices = git.rule_choices(path).await.unwrap();
        let of = |choice: &owo_git_engine::git::RuleChoice| {
            let rules: Vec<_> = choice.rules.iter().map(|rule| rule.rule.as_str()).collect();
            rules.join(" ")
        };
        choices.iter().map(of).collect()
    };
    let all = "/web/ /web/lib/ /web/lib/x/";
    assert_eq!(rules("web/lib/x/").await, [all, "/lib/ /lib/x/", all]);
    // The file with rules in `web` cannot ignore `web`.
    assert_eq!(rules("web/").await, ["/web/", "/web/"]);

    // Files that Git knows stay, and the trial says so.
    let choice = git.rule_choices("web/").await.unwrap().remove(0);
    let text = &choice.rules[0].text;
    let trial = git.try_rules(choice.place, &choice.path, text, 10);
    let trial = trial.await.unwrap();
    let new = ["web/kept/new.js", "web/lib/b.js", "web/lib/x/a.js"];
    assert_eq!(trial.more.paths, new);
    assert_eq!(trial.kept.paths, ["web/.gitignore", "web/kept/known.js"]);
    let save = git.save_rules(choice.place, &choice.path, &choice.text, text);
    save.await.unwrap();
    let ignored = git.ignored(100).await.unwrap().paths;
    assert!(new.iter().all(|path| {
        let covers = |outer: &String| path.starts_with(outer.as_str());
        ignored.iter().any(covers)
    }));

    // Nothing in it is new, so a rule would have no effect.
    repo.write("done/a", "x\n");
    repo.commit("done");
    let error = git.rule_choices("done/").await.unwrap_err();
    assert_eq!(error.code, "git_already_tracked");
    assert!(git.rule_choices("../repo/").await.is_err());
}

#[tokio::test]
async fn folders_may_have_any_name() {
    let repo = TestRepo::new();
    // Windows allows few of these letters, and no space at the end. The other
    // one would fit as well if a letter of the names counted as a pattern.
    let (path, other) = if cfg!(windows) {
        ("#a [1]/!b/", "#a 1/!b/other")
    } else {
        ("#a* [1]/!b?\n\\/ c /", "#ab 1/!bcde/ c /other")
    };
    repo.write(&format!("{path}new"), "x\n");
    repo.write(other, "x\n");
    let git = repo.engine();
    let choice = git.rule_choices(path).await.unwrap().remove(0);
    assert_eq!(choice.rules.len(), path.matches('/').count());
    for rule in &choice.rules {
        let trial = git.try_rules(choice.place, &choice.path, &rule.text, 10);
        let more = trial.await.unwrap().more.paths;
        assert_eq!(more, [format!("{path}new")], "{}", rule.rule);
    }
}

#[tokio::test]
async fn rules_keep_their_line_ends_and_their_bytes() {
    let repo = TestRepo::new();
    let git = repo.engine();
    repo.write(".gitignore", "a\r\nb\r\n");
    let save = git.save_rules(RulePlace::Project, ".gitignore", "a\nb\n", "a\nc\n");
    save.await.unwrap();
    assert_eq!(repo.read(".gitignore"), "a\r\nc\r\n");

    let file = repo.path.join(".gitignore");
    std::fs::write(&file, b"caf\xe9\n").unwrap();
    let shown = git.ignore_rules(1).await.unwrap().files[0].text.clone();
    let save = git.save_rules(RulePlace::Project, ".gitignore", &shown, "x\n");
    assert_eq!(save.await.unwrap_err().code, "not_text");
    assert_eq!(std::fs::read(&file).unwrap(), b"caf\xe9\n");
}

#[tokio::test]
async fn forgets_files_that_a_rule_names() {
    let repo = shop();
    let git = repo.engine();
    let list = |names: &[&str]| -> Vec<String> { names.iter().map(|&name| name.into()).collect() };
    let known = list(&["known.log"]);
    let status = repo.git(&["status", "--porcelain"]);
    assert_eq!(git.stop_tracking(&known, true).await.unwrap(), known);
    // Only a trial.
    assert_eq!(repo.git(&["status", "--porcelain"]), status);
    // No rule names the second one, so it would come back as a new file.
    for wrong in [list(&["known.log", "file.txt"]), list(&["sub"]), list(&[])] {
        let error = git.stop_tracking(&wrong, false).await.unwrap_err();
        assert_eq!(error.code, "git_outdated_view", "{wrong:?}");
    }
    git.stop_tracking(&known, false).await.unwrap();
    assert_eq!(repo.read("known.log"), "1\n");
    assert!(
        repo.git(&["status", "--porcelain"])
            .contains("D  known.log")
    );
    git.unstage(&known).await.unwrap();
    assert_eq!(repo.git(&["status", "--porcelain"]), status);
}
