use super::*;

fn krate(name: &str, license: &str, texts: &[(&str, &str)]) -> Crate {
    Crate {
        name: name.into(),
        version: "1.0.0".into(),
        license: license.into(),
        repository: Some(format!("https://example.org/{name}")),
        texts: texts
            .iter()
            .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
            .collect(),
    }
}

#[test]
fn licence_texts_reads_licence_like_files_and_license_file() {
    let tmp = tempfile::tempdir().unwrap();
    for (file, body) in [
        ("LICENSE-MIT", "mit\r\ntext  \n"),
        ("COPYING", "copying"),
        ("NOTICE", "notice"),
        ("custom.txt", "custom"),
        ("README.md", "readme"),
    ] {
        std::fs::write(tmp.path().join(file), body).unwrap();
    }
    std::fs::create_dir(tmp.path().join("LICENSES")).unwrap();

    let texts = licence_texts(tmp.path(), Some("custom.txt")).unwrap();
    let names: Vec<_> = texts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["COPYING", "LICENSE-MIT", "NOTICE", "custom.txt"]);
    assert_eq!(
        texts[1].1, "mit\ntext",
        "line endings and trailing space normalised"
    );
}

#[test]
fn render_lists_crates_and_dedups_identical_texts() {
    let crates = [
        krate("zeta", "MIT", &[("LICENSE", "same")]),
        krate("alpha", "MIT OR Apache-2.0", &[("LICENSE-MIT", "same")]),
        krate("mid", "ISC", &[("LICENSE", "other")]),
        krate("bare", "MIT", &[]),
    ];
    let out = render(&crates);

    assert!(out.contains("### libvpx"), "static C libraries included");
    assert!(out.contains("| alpha | 1.0.0 | MIT OR Apache-2.0 | https://example.org/alpha |"));
    assert!(
        out.find("| alpha |") < out.find("| zeta |"),
        "sorted by name"
    );
    assert_eq!(out.matches("\nsame\n").count(), 1, "identical text once");
    assert!(out.contains("### alpha 1.0.0, zeta 1.0.0\n"));
    assert!(out.contains("### mid 1.0.0\n"));
    assert!(
        out.contains("bare 1.0.0"),
        "crates without a licence file are listed"
    );
}
