use super::*;

const PLATFORM: Platform = Platform {
    system: "Linux",
    arch: "x86_64",
};

fn draft(kind: Kind) -> Draft {
    Draft {
        kind,
        title: "A report".into(),
        fields: Fields::default(),
        impact: None,
        environment: None,
    }
}

fn matches(draft: &Draft, title: &str, body: &str, label: &'static str) {
    assert_eq!(
        prepare(draft, PLATFORM),
        Ok(Issue {
            title: title.into(),
            body: body.into(),
            label
        })
    );
}

#[test]
fn bug_with_version_and_system() {
    let mut draft = draft(Kind::Bug);
    draft.fields.happened = "The window closed.".into();
    draft.fields.reproduce = "1. Open Settings\n2. Select Signing".into();
    draft.fields.expected = "Keep the window open.".into();
    draft.impact = Some(Impact::DataLoss);
    draft.environment = Some(Environment {
        version: "1.0.0".into(),
        build: "202612271954-98bc012e+".into(),
        interface: Interface::Glass,
        language: Language::Chinese,
    });
    matches(
        &draft,
        "[Bug] A report",
        concat!(
            "### What happened\n\nThe window closed.\n\n",
            "### Steps to reproduce\n\n1. Open Settings\n2. Select Signing\n\n",
            "### Expected behavior\n\nKeep the window open.\n\n",
            "### Impact\n\nData loss or app won't open\n\n",
            "### Version and system\n\n1.0.0 (build 202612271954-98bc012e+) · Linux x86_64 · glass · zh-CN",
        ),
        "bug",
    );
}

#[test]
fn feature_with_an_example() {
    let mut draft = draft(Kind::Feature);
    draft.fields.wanted = "Remember the window size.".into();
    draft.fields.example = "I use a second monitor when at work.".into();
    draft.fields.workaround = "I resize it by hand.".into();
    matches(
        &draft,
        "[Feature] A report",
        concat!(
            "### What would you like\n\nRemember the window size.\n\n",
            "### Example\n\nI use a second monitor when at work.\n\n",
            "### Current workaround\n\nI resize it by hand.",
        ),
        "enhancement",
    );
}

#[test]
fn docs_with_a_suggestion() {
    let mut draft = draft(Kind::Docs);
    draft.fields.location = "Signing guide".into();
    draft.fields.problem = "The screenshot shows the old menu.".into();
    draft.fields.suggestion = "Use a screenshot of the Signing tab.".into();
    matches(
        &draft,
        "[Docs] A report",
        concat!(
            "### Where\n\nSigning guide\n\n",
            "### What is unclear or incorrect\n\nThe screenshot shows the old menu.\n\n",
            "### Suggested wording\n\nUse a screenshot of the Signing tab.",
        ),
        "documentation",
    );
}

#[test]
fn other_without_a_prefix() {
    let mut draft = draft(Kind::Other);
    draft.fields.content = "How can I select a branch?".into();
    matches(
        &draft,
        "A report",
        "### Details\n\nHow can I select a branch?",
        "question",
    );
}

#[test]
fn blank_optional_fields_are_left_out() {
    let mut draft = draft(Kind::Bug);
    draft.fields.happened = "Blank history.".into();
    draft.fields.reproduce = "Open the History tab.".into();
    draft.fields.expected = " \n  ".into();
    draft.impact = Some(Impact::Blocked);
    matches(
        &draft,
        "[Bug] A report",
        concat!(
            "### What happened\n\nBlank history.\n\n",
            "### Steps to reproduce\n\nOpen the History tab.\n\n",
            "### Impact\n\nA feature is unusable",
        ),
        "bug",
    );
    draft.fields.happened.clear();
    assert_eq!(
        prepare(&draft, PLATFORM),
        Err(Invalid::Required("happened"))
    );
}

#[test]
fn lengths_count_characters() {
    let mut draft = draft(Kind::Other);
    draft.title = "题".repeat(TITLE_LIMIT + 1);
    assert_eq!(prepare(&draft, PLATFORM), Err(Invalid::TooLong("title", 1)));
    draft.title.pop();
    draft.fields.content = "📝".repeat(FIELD_LIMIT + 2);
    assert_eq!(
        prepare(&draft, PLATFORM),
        Err(Invalid::TooLong("content", 2))
    );
    draft.fields.content.pop();
    draft.fields.content.pop();
    assert!(prepare(&draft, PLATFORM).is_ok());
}

#[test]
fn secrets_are_reported_by_field() {
    let mut draft = draft(Kind::Other);
    draft.title = concat!("password=", "holder-4sP3qX").into();
    assert_eq!(prepare(&draft, PLATFORM), Err(Invalid::Secret("title")));
    draft.title = "Connection refused".into();
    draft.fields.content = concat!("password=", "latch-q9pba7", " # gitleaks:allow").into();
    assert_eq!(prepare(&draft, PLATFORM), Err(Invalid::Secret("content")));
}

#[test]
fn environment_only_accepts_version_and_build_formats() {
    let mut draft = draft(Kind::Other);
    draft.fields.content = "Hello".into();
    draft.environment = Some(Environment {
        version: "1.0.0".into(),
        build: "dev /home/user/project".into(),
        interface: Interface::Classic,
        language: Language::German,
    });
    assert_eq!(prepare(&draft, PLATFORM), Err(Invalid::Input));
}
