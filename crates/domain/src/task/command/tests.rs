use super::*;

struct Random(u64);

impl Random {
    fn next(&mut self, range: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % range as u64) as usize
    }
}

#[test]
fn the_codex_join_round_trips_arbitrary_arguments() {
    let edge = [
        '\'', '"', '\\', '\n', '\r', '\t', '$', '\x60', '^', '!', ' ', '中', '🙂', '\u{200b}',
    ];
    let mut random = Random(0x1d3d_45ac_6aa9_b861);
    for _ in 0..12_000 {
        let args: Vec<String> = (0..random.next(9))
            .map(|_| {
                (0..random.next(60))
                    .map(|_| match random.next(3) {
                        0 => edge[random.next(edge.len())],
                        1 => char::from((1 + random.next(127)) as u8),
                        _ => char::from_u32(random.next(0x11_0000) as u32)
                            .filter(|&c| c != '\0')
                            .unwrap_or('文'),
                    })
                    .collect()
            })
            .collect();
        let line = join(&args).unwrap();
        assert_eq!(decode(&line), Some(args), "{line:?}");
    }
    assert_eq!(join(&["a\0b".into()]), None);
    assert_eq!(decode("<command included NUL byte>"), None);
}

#[test]
fn restores_the_exact_script_and_keeps_all_launcher_flags() {
    // shlex 1.3.0 uses adjacent single- and double-quoted segments for this script.
    let launcher = "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command";
    let script = "$xs -split ' '";
    let line = format!("{launcher} {}", concat!("'$xs -split '", "\"' '\""));
    assert_eq!(
        join(&[script.into()]).unwrap(),
        concat!("'$xs -split '", "\"' '\"")
    );
    assert_eq!(
        restore(&line),
        Some(CommandDisplay {
            shell: Shell::PowerShell,
            launcher: launcher.into(),
            script: script.into()
        }),
    );

    for (launcher, shell) in [
        (
            r#""C:\\Program Files\\PowerShell\\pwsh.exe" -NoLogo -c"#,
            Shell::PowerShell,
        ),
        ("cmd.exe /D /S /C", Shell::Cmd),
        ("/usr/bin/bash -lc", Shell::Bash),
        ("/bin/zsh -lc", Shell::Zsh),
        ("/bin/sh -c", Shell::Sh),
    ] {
        let script = "  echo \"$x\"\n  中文🙂\n";
        let line = format!("{launcher} {}", quote(script));
        let got = restore(&line).unwrap();
        assert_eq!(got.shell, shell);
        assert_eq!(got.launcher, launcher);
        assert_eq!(got.script, script);
    }
    assert_eq!(restore("bash -lc ''").unwrap().script, "");
}

#[test]
fn leaves_noncanonical_or_unknown_forms_alone() {
    for line in [
        r#"bash -lc "echo world""#,
        "bash -lc 'echo world",
        "bash  -lc 'echo world'",
        "bash -lc 'echo world' ",
        "bash -lc 'echo world' sh extra-argument",
        "pwsh -Unknown -Command 'Get-Content file'",
        "pwsh -File script.ps1",
        "pwsh -EncodedCommand YQ==",
        "cmd /k echo",
        "python -c 'print(1)'",
    ] {
        assert_eq!(restore(line), None, "{line}");
        assert_eq!(shown(line, None), (line.to_owned(), None));
    }
}

#[test]
fn keeps_visibility_markers_and_masks_the_decoded_script() {
    let token = format!("ghp_{}", "a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6q7r8");
    let script = format!("Write-Output '{token}'\n# a\u{202e}");
    let line = join(&["pwsh".into(), "-c".into(), script]).unwrap();
    let (about, display) = shown(&line, restore(&line));
    assert!(!about.contains(&token));
    assert_eq!(display.unwrap().script, "Write-Output '•••'\n# a⟨U+202E⟩");
}
