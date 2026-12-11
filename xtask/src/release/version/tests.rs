use super::*;

fn commits(messages: &[&str]) -> Vec<ReleaseCommit> {
    messages
        .iter()
        .filter_map(|message| ReleaseCommit::parse(message))
        .collect()
}

fn next_after(tag: Option<&str>, messages: &[&str]) -> Option<String> {
    let last = tag.and_then(ReleaseVersion::from_tag);
    next_release(last, &commits(messages)).map(|version| version.to_string())
}

/// Última tag, mensagem do commit e a versão esperada.
const CASES: &[(Option<&str>, &str, &str)] = &[
    (None, "feat: pincel", "0.1.0"),
    (None, "fix(editor): borda", "0.1.0"),
    (None, "perf: render", "0.1.0"),
    (Some("v0.2.0"), "fix(editor): borda", "0.2.1"),
    (Some("v0.2.0"), "perf: render", "0.2.1"),
    (Some("v0.2.5"), "feat(app): aviso", "0.3.0"),
    (Some("v0.2.5"), "feat!: documento novo", "0.3.0"),
    (Some("v0.2.5"), "refactor!: banco novo", "0.3.0"),
    (
        Some("v0.2.5"),
        "fix: x\n\nBREAKING CHANGE: formato",
        "0.3.0",
    ),
    (Some("v1.4.2"), "feat!: documento novo", "2.0.0"),
];
#[test]
fn next_release_follows_the_commit_kinds() {
    for (tag, message, expected) in CASES {
        assert_eq!(
            next_after(*tag, &[message]).as_deref(),
            Some(*expected),
            "tag {tag:?}, commit {message:?}"
        );
    }
}

#[test]
fn a_feature_among_fixes_raises_the_minor() {
    let next = next_after(Some("v0.2.0"), &["fix: a", "feat: b", "fix: c"]);
    assert_eq!(next.as_deref(), Some("0.3.0"));
}

#[test]
fn only_docs_chore_and_test_commits_ask_for_no_release() {
    let next = next_after(Some("v0.2.0"), &["docs: a", "chore(ci): b", "test: c"]);
    assert_eq!(next, None);
}

#[test]
fn the_last_release_is_the_highest_tag_in_the_expected_shape() {
    let tags = [
        "v0.9.0",
        "v0.10.0",
        "v1",
        "0.11.0",
        "v0.12.0-rc1",
        "v0.13.+1",
        "backup",
    ]
    .map(String::from);
    let last = last_release(&tags).map(ReleaseVersion::tag);
    assert_eq!(last.as_deref(), Some("v0.10.0"));
}

#[test]
fn a_version_outside_the_shape_is_refused_naming_it() {
    for text in ["v1.2.3", "1.2", "1.2.3.4", "1.2.x", ""] {
        let error = ReleaseVersion::parse(text).unwrap_err().to_string();
        assert!(
            error.contains(&format!("{text:?}")) && error.contains("X.Y.Z"),
            "{text:?}: {error}"
        );
    }
}

#[test]
fn a_parsed_version_keeps_its_three_numbers() {
    let version = ReleaseVersion::parse("12.0.7").unwrap();
    assert_eq!(version.to_string(), "12.0.7");
}
