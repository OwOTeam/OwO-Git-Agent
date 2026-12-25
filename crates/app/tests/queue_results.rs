//! What the line makes of a result: when it counts again, when it says nothing
//! about the code, and what happens without space.
#![allow(clippy::unwrap_used)]

mod line;

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use line::{World, code, text};

/// Not a test, but what the others put into the line.
#[test]
#[ignore = "only started by the other tests"]
fn acts() {
    line::act_out();
}

/// More than any computer has.
const TOO_MUCH: [&str; 2] = ["--space", "1000000"];

fn git(folder: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.args(["-c", "user.name=a", "-c", "user.email=a@example.com"]);
    command.args(["-c", "commit.gpgsign=false"]).args(args);
    let done = command.current_dir(folder).output().unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
}

/// How it ended, and what the line has said.
fn ended(command: &mut Command) -> (i32, String) {
    let output = command.output().unwrap();
    (output.status.code().unwrap(), text(&output.stderr))
}

impl World {
    /// Something whose name says that it is only a check.
    fn check(&self, options: &[&str]) -> Command {
        self.act_as(&self.called("run-tests"), "check", options, Some(10))
    }

    fn times(&self) -> usize {
        let acts = self.acted();
        acts.iter().filter(|act| act.starts_with("start")).count()
    }
}

#[test]
fn a_check_does_not_run_twice_for_the_same_commit() {
    let world = World::new();
    let project = world.folder.path().join("shop");
    std::fs::create_dir(&project).unwrap();
    git(&project, &["init", "-q"]);
    git(&project, &["commit", "-q", "--allow-empty", "-m", "one"]);
    let mut wanted = 0;
    let mut run = |what: &str, command: &mut Command, runs: bool| {
        let (code, said) = ended(command);
        wanted += usize::from(runs);
        assert_eq!((code, world.times()), (0, wanted), "{what}: {said}");
        assert_eq!(said.contains("not run: it passed"), !runs, "{what}: {said}");
    };
    let here = |options: &[&str]| {
        let mut command = world.check(options);
        command.current_dir(&project);
        command
    };
    run("first", &mut here(&[]), true);
    run("the same", &mut here(&[]), false);
    run("on request", &mut here(&["--again"]), true);
    run("other variables", here(&[]).env("ROUNDS", "2"), true);

    // Another conversation works on the same commit.
    git(&project, &["worktree", "add", "-q", "--detach", "../other"]);
    let other = world.folder.path().join("other");
    run("elsewhere", here(&[]).current_dir(&other), false);

    std::fs::write(project.join("new.txt"), "").unwrap();
    run("not committed", &mut here(&[]), true);
    run("still not", &mut here(&[]), true);
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "two"]);
    run("a new commit", &mut here(&[]), true);
    run("and again", &mut here(&[]), false);
}

#[test]
fn whoever_waited_for_the_same_takes_over_its_result() {
    let world = World::new();
    git(world.folder.path(), &["init", "-q"]);
    let commit = ["commit", "-q", "--allow-empty", "-m", "one"];
    git(world.folder.path(), &commit);
    let program = world.called("run-tests");
    let start = || {
        let mut command = world.act_as(&program, "check", &[], None);
        command.spawn().unwrap()
    };
    let first = start();
    world.wait("it does not run", || world.times() == 1);
    let second = start();
    world.wait("it does not wait", || {
        world.list().contains("waits for 1 other")
    });
    // It does not even wait for its turn.
    let mut other = world.act("other", &["--importance", "blocking"], None);
    let other = other.spawn().unwrap();
    world.wait("it does not wait", || world.waits("other"));
    world.may_end("check");
    assert_eq!(code(first), 0);
    let output = second.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let said = text(&output.stderr);
    assert!(said.contains("not run: it passed"), "{said}");
    world.may_end("other");
    assert_eq!(code(other), 0);
    let checks = world.acted();
    let checks = checks.iter().filter(|act| *act == "start check");
    assert_eq!(checks.count(), 1);
}

/// Cargo looks only at the time of the files, so it can run the code of the
/// other work tree and say that it has passed.
#[test]
fn a_result_from_a_shared_build_folder_does_not_count() {
    let world = World::new();
    let project = world.folder.path().join("shop");
    let source = project.join("src");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("lib.rs"), "").unwrap();
    let about = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
    std::fs::write(project.join("Cargo.toml"), about).unwrap();
    git(&project, &["init", "-q"]);
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "one"]);
    git(&project, &["worktree", "add", "-q", "--detach", "../other"]);
    let other = world.folder.path().join("other");
    let built = world.folder.path().join("built");
    std::fs::create_dir(&built).unwrap();
    let check = |folder: &Path, options: &[&str]| {
        let mut command = world.check(options);
        command
            .current_dir(folder)
            .env("CARGO_TARGET_DIR", &built)
            .env("CARGO_BUILD_BUILD_DIR", &built);
        ended(&mut command)
    };
    let shared = "another work tree of this project builds in";
    assert_eq!(check(&project, &[]), (0, String::new()));
    // This result is from the time before, so it still counts.
    assert!(check(&other, &[]).1.contains("not run: it passed"));
    let (code, said) = check(&other, &["--again"]);
    assert_eq!((code, world.times()), (0, 2), "{said}");
    assert!(said.contains(shared), "{said}");

    git(&project, &["commit", "-q", "--allow-empty", "-m", "two"]);
    for times in 3..=4 {
        let (code, said) = check(&project, &[]);
        assert_eq!((code, world.times()), (0, times), "{said}");
        assert!(said.contains(shared), "{said}");
    }
    // Whoever deletes the folder starts anew.
    std::fs::remove_dir(&built).unwrap();
    assert_eq!(check(&project, &[]), (0, String::new()));
    assert!(check(&project, &[]).1.contains("not run: it passed"));
}

/// `rustup update` puts another compiler behind the same `cargo`.
#[cfg(unix)]
#[test]
fn a_new_compiler_can_say_something_else() {
    let world = World::new();
    let project = world.folder.path();
    std::fs::write(project.join("Cargo.toml"), "[workspace]\n").unwrap();
    git(project, &["init", "-q"]);
    git(project, &["add", "."]);
    git(project, &["commit", "-q", "-m", "one"]);
    let paths = world.stand_in("rustc", "echo rustc 1.0");
    let check = || ended(world.check(&[]).env("PATH", &paths));
    for (wanted, version) in [(1, "1.0"), (1, "1.0"), (2, "2.0"), (2, "2.0")] {
        world.stand_in("rustc", &format!("echo rustc {version}"));
        let (code, said) = check();
        assert_eq!((code, world.times()), (0, wanted), "{version}: {said}");
    }
    // Nobody can say which one it is.
    world.stand_in("rustc", "exit 1");
    assert_eq!((check().0, check().0, world.times()), (0, 0, 4));
}

/// Its files could be missing, although it has passed.
#[test]
fn anything_else_is_only_left_out_on_request() {
    let world = World::new();
    git(world.folder.path(), &["init", "-q"]);
    let commit = ["commit", "-q", "--allow-empty", "-m", "one"];
    git(world.folder.path(), &commit);
    for times in 1..=2 {
        assert_eq!(ended(&mut world.act("any", &[], Some(1))).0, 0);
        assert_eq!(world.times(), times);
    }
    let (code, said) = ended(&mut world.act("any", &["--reuse"], Some(1)));
    assert_eq!((code, world.times()), (0, 2), "{said}");
}

#[test]
fn an_interruption_is_not_the_result() {
    let world = World::new();
    let (code, said) = ended(world.check(&[]).env("ACT_CODES", "137,0"));
    assert_eq!((code, world.times()), (0, 2), "{said}");
    assert!(said.contains("says nothing about the code"), "{said}");
    assert!(said.contains("Trying once more"), "{said}");

    // Only once.
    let world = World::new();
    let (code, said) = ended(world.check(&[]).env("ACT_CODES", "137"));
    assert_eq!((code, world.times()), (137, 2), "{said}");

    let world = World::new();
    let (code, said) = ended(world.check(&["--once"]).env("ACT_CODES", "137,0"));
    assert_eq!((code, world.times()), (137, 1), "{said}");
    assert!(!said.contains("Trying"), "{said}");

    // Nobody knows what harm it does the second time.
    let world = World::new();
    let mut any = world.act("any", &[], Some(1));
    let (code, said) = ended(any.env("ACT_CODES", "137,0"));
    assert_eq!((code, world.times()), (137, 1), "{said}");
    assert!(said.contains("says nothing about the code"), "{said}");
}

#[test]
fn a_failed_test_is_the_result() {
    let world = World::new();
    let (code, said) = ended(world.check(&[]).env("ACT_CODES", "1,0"));
    assert_eq!((code, world.times()), (1, 1), "{said}");
    assert_eq!(said, "");
}

#[test]
fn a_check_that_hangs_gets_a_second_chance() {
    let world = World::new();
    let program = world.called("run-tests");
    let mut hangs = world.act_as(&program, "check", &["--limit", "0.01"], None);
    let (code, said) = ended(&mut hangs);
    assert_eq!((code, world.times()), (124, 2), "{said}");
    assert_eq!(said.matches("it took too long").count(), 2, "{said}");
}

#[test]
fn light_work_does_not_wait() {
    let world = World::new();
    let first = world.hold("first");
    let lint = world.called("lint");
    let (light, said) = ended(&mut world.act_as(&lint, "light", &[], Some(1)));
    assert_eq!((light, said.as_str()), (0, ""));
    world.may_end("first");
    assert_eq!(code(first), 0);
}

#[test]
fn lets_others_go_first_while_there_is_no_space() {
    let world = World::new();
    let large = world.act("large", &TOO_MUCH, Some(1)).spawn().unwrap();
    world.wait("it does not notice", || {
        world.list().contains("waits for space on the disk")
    });
    assert_eq!(ended(&mut world.act("small", &[], Some(1))).0, 0);
    assert_eq!(world.acted(), ["start small", "end small"]);
    assert!(world.queue(&["cancel"]).status().unwrap().success());
    let output = large.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(125));
    let said = text(&output.stderr);
    assert!(said.contains("it needs about 1000000.0 GB"), "{said}");
}

#[test]
fn makes_room_with_its_own_old_files_only() {
    let world = World::new();
    let project = world.folder.path().join("shop");
    let other = world.folder.path().join("other");
    for at in [&project, &other] {
        for file in [
            "target/CACHEDIR.TAG",
            "target/debug/.cargo-lock",
            "target/debug/deps/shop",
            "target/debug/incremental/shop/state",
            "src/lib.rs",
        ] {
            let file = at.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        std::fs::write(
            at.join("target/debug/incremental/large"),
            vec![0; 9_000_000],
        )
        .unwrap();
        let about = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
        std::fs::write(at.join("Cargo.toml"), about).unwrap();
    }
    let mut command = world.act("large", &TOO_MUCH, Some(1));
    command.current_dir(&project);
    command.env("CARGO_TARGET_DIR", project.join("target"));
    command.env_remove("CARGO_BUILD_BUILD_DIR");
    let waits = command.stdout(Stdio::null()).spawn().unwrap();
    world.wait("it does not notice", || {
        world.list().contains("waits for space on the disk")
    });
    assert!(!project.join("target/debug/incremental").exists());
    assert!(project.join("target/debug/deps/shop").exists());
    assert!(other.join("target/debug/incremental/large").exists());
    std::thread::sleep(Duration::from_millis(100));
    let mut cancel = world.queue(&["cancel"]);
    assert!(cancel.current_dir(&project).status().unwrap().success());
    let output = waits.wait_with_output().unwrap();
    let said = text(&output.stderr);
    assert!(said.contains("9 MB of old build files"), "{said}");
}
