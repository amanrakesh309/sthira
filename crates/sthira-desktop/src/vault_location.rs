//! Stable startup paths. Choosing a platform location never moves an existing vault or keys.
use std::path::{Path, PathBuf};

pub fn resolve_vault_path() -> Result<PathBuf, String> {
    let override_path = std::env::var_os("STHIRA_VAULT_DIR").map(PathBuf::from);
    let home = dirs::home_dir();
    choose_vault_path(
        home.as_deref(),
        override_path.as_deref(),
        cfg!(target_os = "macos"),
    )
}

fn choose_vault_path(
    home: Option<&Path>,
    explicit: Option<&Path>,
    macos: bool,
) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        if path.as_os_str().is_empty() {
            return Err(
                "STHIRA_VAULT_DIR is empty. Choose a vault folder before starting Sthira.".into(),
            );
        }
        return Ok(path.to_owned());
    }
    let home = home.filter(|p| p.is_absolute()).ok_or(
        "Could not locate your home folder. Set STHIRA_VAULT_DIR to an explicit vault folder.",
    )?;
    let legacy = home.join(".sthira/vault");
    if !macos {
        return Ok(legacy);
    }
    // Keep the exact legacy path: secure credential references are bound to the database path.
    match std::fs::symlink_metadata(&legacy) {
        Ok(_) if legacy.is_dir() => Ok(legacy),
        Ok(_) => Err("The existing Sthira vault path is not a folder. Repair it or select your existing vault explicitly; no new vault was created.".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = home.join(".sthira");
            if std::fs::symlink_metadata(&parent).is_ok() && !parent.is_dir() {
                return Err("The existing Sthira storage path is unavailable. Repair it or select your vault explicitly; no new vault was created.".into());
            }
            Ok(home.join("Library/Application Support/app.sthira.desktop/vault"))
        },
        Err(_) => Err("Could not inspect the existing Sthira vault. Check its permissions or select your vault explicitly; no new vault was created.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_mac_uses_application_support_without_creating_files() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            choose_vault_path(Some(home.path()), None, true).unwrap(),
            home.path()
                .join("Library/Application Support/app.sthira.desktop/vault")
        );
        assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
    }
    #[test]
    fn mac_keeps_legacy_vault_even_when_application_support_also_exists() {
        let home = tempfile::tempdir().unwrap();
        let legacy = home.path().join(".sthira/vault");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("sthira.db"), b"existing database fixture").unwrap();
        std::fs::create_dir_all(
            home.path()
                .join("Library/Application Support/app.sthira.desktop/vault"),
        )
        .unwrap();
        assert_eq!(
            choose_vault_path(Some(home.path()), None, true).unwrap(),
            legacy
        );
        assert_eq!(
            std::fs::read(legacy.join("sthira.db")).unwrap(),
            b"existing database fixture"
        );
    }
    #[test]
    fn broken_legacy_path_cannot_silently_start_an_empty_mac_vault() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir(home.path().join(".sthira")).unwrap();
        std::fs::write(home.path().join(".sthira/vault"), b"not a directory").unwrap();
        assert!(choose_vault_path(Some(home.path()), None, true).is_err());
        assert!(!home.path().join("Library").exists());
    }
    #[test]
    fn explicit_restore_or_qa_path_wins_without_needing_home() {
        let explicit = Path::new("isolated-restore/vault");
        assert_eq!(
            choose_vault_path(None, Some(explicit), true).unwrap(),
            explicit
        );
        assert!(choose_vault_path(None, Some(Path::new("")), true).is_err());
    }
    #[test]
    fn missing_or_relative_home_never_falls_back_to_the_working_directory() {
        assert!(choose_vault_path(None, None, true).is_err());
        assert!(choose_vault_path(Some(Path::new("relative")), None, true).is_err());
    }
    #[test]
    fn linux_default_is_unchanged() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            choose_vault_path(Some(home.path()), None, false).unwrap(),
            home.path().join(".sthira/vault")
        );
    }
    #[cfg(unix)]
    #[test]
    fn dangling_legacy_symlinks_cannot_redirect_startup_to_an_empty_vault() {
        for parent_link in [false, true] {
            let home = tempfile::tempdir().unwrap();
            let link = if parent_link {
                home.path().join(".sthira")
            } else {
                std::fs::create_dir(home.path().join(".sthira")).unwrap();
                home.path().join(".sthira/vault")
            };
            std::os::unix::fs::symlink(home.path().join("missing-disk"), link).unwrap();
            assert!(choose_vault_path(Some(home.path()), None, true).is_err());
            assert!(!home.path().join("Library").exists());
        }
    }
}
