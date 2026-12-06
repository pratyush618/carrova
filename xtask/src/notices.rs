//! `cargo xtask notices [--check]`: writes `THIRD_PARTY_NOTICES.md` for the
//! desktop app's Linux build from the local Cargo registry (offline).
//!
//! Crates: `cargo tree` (normal edges, x86_64 Linux, the app's own features)
//! picks them, `cargo metadata` describes them, and each crate's licence
//! files are copied verbatim, identical texts once. Statically linked C
//! libraries come from the hand-maintained `packaging/notices/`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use serde_json::Value;

/// The shipped package whose dependency tree the notices cover.
const PACKAGE: &str = "carrova-desktop";
const TARGET: &str = "x86_64-unknown-linux-gnu";
const OUT_FILE: &str = "THIRD_PARTY_NOTICES.md";
const STATIC_LIBRARIES: &str = include_str!("../../packaging/notices/static-libraries.md");

/// Generate (or check) the third-party notices file.
#[derive(Debug, clap::Args)]
pub(crate) struct NoticesCmd {
    /// Fail if the checked-in file is stale instead of writing it.
    #[arg(long)]
    check: bool,
}

impl NoticesCmd {
    pub(crate) fn run(self) -> anyhow::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .context("xtask has no parent dir")?;
        let fresh = render(&crates(root)?);
        let path = root.join(OUT_FILE);
        if self.check {
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            if current != fresh {
                bail!("{OUT_FILE} is stale: run `just notices` and commit the result");
            }
            return Ok(());
        }
        std::fs::write(&path, fresh).with_context(|| format!("write {}", path.display()))
    }
}

/// One third-party crate and its licence files (`(file name, text)`).
#[derive(Debug)]
struct Crate {
    name: String,
    version: String,
    license: String,
    repository: Option<String>,
    texts: Vec<(String, String)>,
}

fn cargo(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let manifest = root.join("Cargo.toml");
    let out = Command::new(cargo)
        .args(args)
        .arg("--manifest-path")
        .arg(&manifest)
        .args(["--offline", "--locked"])
        .output()
        .with_context(|| format!("run cargo {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "cargo {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    String::from_utf8(out.stdout).context("cargo output is not UTF-8")
}

/// Third-party (registry) crates in the desktop app's Linux build.
fn crates(root: &Path) -> anyhow::Result<Vec<Crate>> {
    let tree = cargo(
        root,
        &[
            "tree", "-p", PACKAGE, "-e", "normal", "--target", TARGET, "--prefix", "none", "-f",
            "{p}",
        ],
    )?;
    // Lines read `name vX.Y.Z [(path)] [(*)]`.
    let wanted: BTreeSet<(&str, &str)> = tree
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect();

    let meta: Value = serde_json::from_str(&cargo(
        root,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            TARGET,
        ],
    )?)?;
    let packages = meta["packages"]
        .as_array()
        .context("metadata has no packages")?;
    let mut out = Vec::new();
    for pkg in packages {
        let (Some(name), Some(version)) = (pkg["name"].as_str(), pkg["version"].as_str()) else {
            continue;
        };
        // `source` is null for workspace (path) crates: Carrova's own code.
        if pkg["source"].is_null() || !wanted.contains(&(name, version)) {
            continue;
        }
        let manifest = PathBuf::from(pkg["manifest_path"].as_str().context("no manifest_path")?);
        let dir = manifest.parent().context("manifest has no dir")?;
        out.push(Crate {
            name: name.to_owned(),
            version: version.to_owned(),
            license: pkg["license"]
                .as_str()
                .unwrap_or("(none declared)")
                .to_owned(),
            repository: pkg["repository"].as_str().map(str::to_owned),
            texts: licence_texts(dir, pkg["license_file"].as_str())
                .with_context(|| format!("read licence files of {name} {version}"))?,
        });
    }
    Ok(out)
}

/// Licence-like files at the crate root plus its `license-file`, sorted by
/// name, with line endings and trailing whitespace normalised.
fn licence_texts(dir: &Path, license_file: Option<&str>) -> std::io::Result<Vec<(String, String)>> {
    const PREFIXES: [&str; 5] = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"];
    let mut files = BTreeSet::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let upper = name.to_uppercase();
        if entry.file_type()?.is_file() && PREFIXES.iter().any(|p| upper.starts_with(p)) {
            files.insert(name);
        }
    }
    files.extend(license_file.map(str::to_owned));
    files
        .into_iter()
        .map(|file| {
            let raw = std::fs::read_to_string(dir.join(&file))?;
            let text = raw
                .lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n");
            Ok((file, text.trim().to_owned()))
        })
        .collect()
}

fn render(crates: &[Crate]) -> String {
    let mut sorted: Vec<&Crate> = crates.iter().collect();
    sorted.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));

    let mut out = String::from(
        "# Third-party notices\n\n\
         Generated by `cargo xtask notices` (`just notices`); do not edit by hand.\n\
         Carrova's desktop app (Linux x86_64) includes the third-party software below.\n\n\
         ## Statically linked C libraries\n\n",
    );
    out.push_str(STATIC_LIBRARIES.trim_end());
    out.push_str(
        "\n\n## Rust crates\n\n| Crate | Version | Licence | Repository |\n|---|---|---|---|\n",
    );
    for c in &sorted {
        let repo = c.repository.as_deref().unwrap_or("");
        let _ = writeln!(
            out,
            "| {} | {} | {} | {repo} |",
            c.name, c.version, c.license
        );
    }

    let bare: Vec<String> = sorted
        .iter()
        .filter(|c| c.texts.is_empty())
        .map(|c| format!("{} {} ({})", c.name, c.version, c.license))
        .collect();
    if !bare.is_empty() {
        let _ = write!(
            out,
            "\nThese crates ship no licence file; their declared licence applies: {}.\n",
            bare.join(", ")
        );
    }

    // Identical texts once, headed by every crate that ships them.
    let mut users: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut order = Vec::new();
    for c in &sorted {
        for (_, text) in &c.texts {
            let list = users.entry(text).or_default();
            if list.is_empty() {
                order.push(text.as_str());
            }
            let id = format!("{} {}", c.name, c.version);
            if !list.contains(&id) {
                list.push(id);
            }
        }
    }
    out.push_str("\n## Licence texts\n");
    for text in order {
        let _ = write!(
            out,
            "\n### {}\n\n````text\n{text}\n````\n",
            users[text].join(", ")
        );
    }
    out
}

#[cfg(test)]
#[path = "../tests/notices/unit.rs"]
mod tests;
