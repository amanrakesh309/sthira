//! Explicitly opt-in native OS check. Default test runs never touch a user's Keychain.
#![cfg(target_os = "macos")]
use sthira_core::credentials::{CredentialStore, PlatformCredentialStore};
const VALUE: &[u8] = b"synthetic-macos-keychain-verification";
const PREFIX: &str = "sthira-macos-qa-";
fn opted_in() {
    assert_eq!(
        std::env::var("STHIRA_MACOS_KEYCHAIN_TEST").as_deref(),
        Ok("1"),
        "Run only on an isolated Mac test account with explicit Keychain test opt-in."
    );
}
struct Cleanup(String);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = PlatformCredentialStore.delete(&self.0);
    }
}
#[test]
#[ignore = "requires explicit opt-in on a native Mac test account"]
fn native_keychain_persists_across_processes() {
    opted_in();
    let account = format!("{PREFIX}{}", uuid::Uuid::new_v4());
    let _cleanup = Cleanup(account.clone());
    assert!(PlatformCredentialStore.get(&account).unwrap().is_none());
    PlatformCredentialStore.put(&account, VALUE).unwrap();
    assert_eq!(
        PlatformCredentialStore.get(&account).unwrap().as_deref(),
        Some(VALUE)
    );
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "keychain_child_readback"])
        .env("STHIRA_TEST_KEYCHAIN_ACCOUNT", &account)
        .status()
        .unwrap();
    assert!(status.success());
    PlatformCredentialStore.delete(&account).unwrap();
    assert!(PlatformCredentialStore.get(&account).unwrap().is_none());
}
#[test]
#[ignore = "child helper for the isolated native persistence check"]
fn keychain_child_readback() {
    opted_in();
    let account = std::env::var("STHIRA_TEST_KEYCHAIN_ACCOUNT").unwrap();
    assert!(account.starts_with(PREFIX));
    uuid::Uuid::parse_str(account.strip_prefix(PREFIX).unwrap()).unwrap();
    assert_eq!(
        PlatformCredentialStore.get(&account).unwrap().as_deref(),
        Some(VALUE)
    );
}
