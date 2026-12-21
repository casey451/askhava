//! Process environment pairs for start-up, without panicking on non-Unicode entries.
//! Requirements: SEC-001, SEC-002.
//!
//! Unix environment blocks may hold arbitrary bytes. [`env_pairs`] reads
//! [`std::env::vars_os`], skips unrelated entries that are not Unicode, and refuses a
//! recognized setting whose value is not Unicode. The error names the key and never
//! the raw value.

use std::ffi::OsString;
use std::io;

/// Vault seal key, read at start beside the `ASKHAVA_*` settings (D-1302).
const VAULT_KEY: &str = "VAULT_KEY";
/// Vault index key, read at start beside the `ASKHAVA_*` settings (D-1302).
const VAULT_INDEX_KEY: &str = "VAULT_INDEX_KEY";

/// Reads the process environment as Unicode pairs for start-up and router construction.
///
/// Unrelated non-Unicode names and values are ignored. A recognized `ASKHAVA_*`,
/// [`VAULT_KEY`] or [`VAULT_INDEX_KEY`] value that is not Unicode is an error.
///
/// # Errors
///
/// A recognized setting whose value is not Unicode; the message names the key, never a value.
pub fn env_pairs() -> io::Result<Vec<(String, String)>> {
    pairs_from(std::env::vars_os())
}

/// Converts `vars_os` pairs, used by [`env_pairs`] and the Unix regression tests.
pub(crate) fn pairs_from<I>(vars: I) -> io::Result<Vec<(String, String)>>
where
    I: IntoIterator<Item = (OsString, OsString)>,
{
    let mut pairs = Vec::new();
    for (name, value) in vars {
        push_pair(&mut pairs, name, value)?;
    }
    Ok(pairs)
}

fn recognized(name: &str) -> bool {
    name.starts_with("ASKHAVA_") || name == VAULT_KEY || name == VAULT_INDEX_KEY
}

fn push_pair(pairs: &mut Vec<(String, String)>, name: OsString, value: OsString) -> io::Result<()> {
    let Ok(name) = name.into_string() else {
        return Ok(());
    };
    match value.into_string() {
        Ok(value) => {
            pairs.push((name, value));
            Ok(())
        }
        Err(_) if recognized(&name) => Err(io::Error::other(format!(
            "setting {name} has an invalid value"
        ))),
        Err(_) => Ok(()),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    use super::pairs_from;

    #[test]
    fn unrelated_non_unicode_entries_are_skipped() {
        let pairs = pairs_from([
            (
                OsString::from_vec(b"ZZ_UNRELATED_\xff".to_vec()),
                OsString::from("ignored"),
            ),
            (
                OsString::from("HOME"),
                OsString::from_vec(b"value_\xfeSECRET".to_vec()),
            ),
            (OsString::from("ASKHAVA_APP_ENV"), OsString::from("ci")),
        ])
        .expect("unrelated skipped");
        assert_eq!(pairs, vec![("ASKHAVA_APP_ENV".to_owned(), "ci".to_owned())]);
    }

    #[test]
    fn recognized_non_unicode_value_names_the_key_only() {
        let err = pairs_from([(
            OsString::from("ASKHAVA_BIZ_REVIEW_TARGET_DAYS"),
            OsString::from_vec(vec![0xff, 0xfe, b'S', b'E', b'C']),
        )])
        .expect_err("recognized");
        let text = err.to_string();
        assert_eq!(
            text,
            "setting ASKHAVA_BIZ_REVIEW_TARGET_DAYS has an invalid value"
        );
        assert!(!text.contains("SEC"), "{text}");
    }
}
