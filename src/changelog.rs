const RAW_CHANGELOG: &str = include_str!("../CHANGELOG.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangelogEntry {
    pub version: String,
    pub items: Vec<String>,
}

pub fn parse_entries(markdown: &str) -> Vec<ChangelogEntry> {
    let mut entries: Vec<ChangelogEntry> = Vec::new();
    let mut current: Option<ChangelogEntry> = None;

    for raw in markdown.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("## ") {
            if let Some(done) = current.take() {
                entries.push(done);
            }
            let version = rest
                .trim()
                .trim_start_matches('v')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_owned();
            if !version.is_empty() {
                current = Some(ChangelogEntry {
                    version,
                    items: Vec::new(),
                });
            }
        } else if let Some(entry) = current.as_mut()
            && let Some(item) = line.strip_prefix("- ")
        {
            let text = item.trim();
            if !text.is_empty() {
                entry.items.push(text.to_owned());
            }
        }
    }

    if let Some(done) = current {
        entries.push(done);
    }

    entries
}

pub fn current_entry() -> ChangelogEntry {
    let current = crate::updater::CURRENT_VERSION.trim_start_matches('v');
    let entries = parse_entries(RAW_CHANGELOG);
    entries
        .iter()
        .find(|e| e.version == current)
        .cloned()
        .or_else(|| entries.into_iter().next())
        .unwrap_or_else(|| ChangelogEntry {
            version: current.to_owned(),
            items: vec!["Minor fixes and improvements.".to_owned()],
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_entries_should_extract_versions_and_bullets() {
        let md = "# Changelog\n\n## v0.2.0 - 2026-12-20\n- Added update check\n- Faster scroll\n\n## 0.1.0\n- Initial release\n";
        let entries = parse_entries(md);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].version, "0.2.0");
        assert_eq!(
            entries[0].items,
            vec!["Added update check", "Faster scroll"]
        );
        assert_eq!(entries[1].version, "0.1.0");
        assert_eq!(entries[1].items, vec!["Initial release"]);
    }

    #[test]
    fn current_entry_should_match_package_version() {
        let entry = current_entry();
        assert_eq!(entry.version, crate::updater::CURRENT_VERSION);
        assert!(!entry.items.is_empty());
    }
}
