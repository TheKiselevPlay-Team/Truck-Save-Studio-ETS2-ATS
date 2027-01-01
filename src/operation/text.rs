use super::*;
use std::path::Component;

pub const OPERATION: &str = "gameText";
pub fn is_game_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("game.sii"))
}

impl Store {
    // Select the backup scope from the actual input, never from a manifest.
    pub fn for_game_file(&self, path: &Path) -> Result<Self> {
        ensure!(
            path.is_absolute() && is_game_file(path) && !self.root.as_os_str().is_empty(),
            "Unsafe path"
        );
        for part in path.components() {
            ensure!(!matches!(part, Component::ParentDir), "Unsafe path");
            if let Component::Normal(segment) = part {
                let name = segment.to_string_lossy().to_ascii_lowercase();
                ensure!(
                    !name.contains(':')
                        && !name.ends_with([' ', '.'])
                        && !name.ends_with(".bak")
                        && !name.starts_with("tss-")
                        && !name.starts_with("trash-"),
                    "Unsafe path"
                );
            }
        }
        ensure!(
            !path.starts_with(&self.base)
                && (!self.base.try_exists()?
                    || !path.canonicalize()?.starts_with(self.base.canonicalize()?)),
            "Unsafe path"
        );
        let mut result = self.clone();
        if let Ok(relative) = path.strip_prefix(&self.root) {
            let parts = relative.iter().collect::<Vec<_>>();
            ensure!(
                parts.len() == 5
                    && (parts[0] == "profiles" || parts[0] == "steam_profiles")
                    && parts[2] == "save",
                "Unsafe path"
            );
        } else {
            // Refuse aliases of a slot under the configured root.
            if self.root.try_exists()? {
                ensure!(
                    !path.canonicalize()?.starts_with(self.root.canonicalize()?),
                    "Unsafe path"
                );
            }
            result.root = path.parent().context("Unsafe path")?.to_owned();
        }
        Ok(result)
    }
}

// Only the storage format changes. No profile fields are added or edited.
pub fn plan(
    store: &Store,
    path: &Path,
    format: Format,
    hash: &str,
    text: &str,
) -> Result<ChangePlan> {
    let target = store.for_game_file(path)?;
    ensure!(
        matches!(format, Format::ScsC | Format::Bsii | Format::ThreeNk),
        "Unknown format"
    );
    {
        let source = read(path)?;
        ensure!(
            digest(&source) == hash && Format::detect(&source) == format,
            "Source changed"
        );
    }
    ensure!(
        text.len() as u64 <= crate::backup::LIMIT
            && Format::detect(text.as_bytes()) == Format::Text,
        "invalidText"
    );
    let doc = parse_sii(text.to_owned())?;
    ensure!(
        has_game_links(&doc) && doc.serialize_sii() == text.as_bytes(),
        "schema"
    );
    let profile = if path.parent() == Some(&target.root) {
        target.root.clone()
    } else {
        path.ancestors().nth(3).context("Unsafe path")?.to_owned()
    };
    let mut warnings = vec!["offline".into(), "replaceNotice".into()];
    if profile
        .parent()
        .is_some_and(|p| leaf(p) == "steam_profiles")
    {
        warnings.push("cloud".into());
    }
    Ok(ChangePlan {
        operation_name: OPERATION.into(),
        game: store.game,
        path: path.to_owned(),
        profile,
        added_cities: Vec::new(),
        map_source: None,
        tuning_source: None,
        road_archives: Vec::new(),
        metadata: Vec::new(),
        skipped: Vec::new(),
        warnings,
        hash: hash.into(),
        bytes: Arc::new(doc.into_bytes()),
        changes: vec![ChangeItem {
            object_id: leaf(path),
            field: "format".into(),
            old_value: format.label().into(),
            new_value: Format::Text.label().into(),
            reason: OPERATION.into(),
        }],
    })
}
