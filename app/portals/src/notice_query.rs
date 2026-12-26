//! Reads the query of the sign-in pages without refusing a malformed one.
//!
//! A mail app may change a link. A field that can't be read counts as missing, and the person gets
//! plain sign-in instead of an error.
//! Requirements: PICK-024, SEC-004, SEC-010.

/// The sign-in routes' query: a notice link's `p`, `j`, `e` and `t`, or the next `job` an emailed
/// link carries. Read leniently from the raw query ([`NoticeQuery::from_raw`]): an
/// unknown field is ignored and a repeated or bad value counts as absent, so a bad value is plain
/// sign-in, never a 400.
#[derive(Default)]
pub struct NoticeQuery {
    pub(crate) p: Option<String>,
    pub(crate) j: Option<String>,
    pub(crate) e: Option<String>,
    pub(crate) t: Option<String>,
    pub(crate) job: Option<String>,
}

impl NoticeQuery {
    /// The fields of a raw query string (no percent-decoding: every value the routes accept is
    /// digits, hex or a UUID, so an encoded one is a bad value). A field given twice is absent.
    #[must_use]
    pub fn from_raw(raw: Option<&str>) -> Self {
        let mut q = Self::default();
        let mut seen = [false; 5];
        for (key, value) in raw
            .unwrap_or("")
            .split('&')
            .filter_map(|kv| kv.split_once('='))
        {
            let (slot, seen) = match key {
                "p" => (&mut q.p, &mut seen[0]),
                "j" => (&mut q.j, &mut seen[1]),
                "e" => (&mut q.e, &mut seen[2]),
                "t" => (&mut q.t, &mut seen[3]),
                "job" => (&mut q.job, &mut seen[4]),
                _ => continue,
            };
            *slot = (!std::mem::replace(seen, true)).then(|| value.to_owned());
        }
        q
    }
}

#[cfg(test)]
mod tests {
    //! A repeated field is absent and the rest are read.

    use super::NoticeQuery;

    /// SEC-010: a field given twice is absent, however often it comes and
    /// whatever its neighbours; every other field is read, and an unknown one is ignored.
    #[test]
    fn l0277_a_repeated_field_is_absent_and_the_rest_are_read() {
        let raw = format!("{}j=7&x=1&e=2&job=9&e=3&t", "p=1&".repeat(10_000));
        let q = NoticeQuery::from_raw(Some(&raw));
        assert_eq!((q.p, q.e, q.t), (None, None, None));
        assert_eq!((q.j.as_deref(), q.job.as_deref()), (Some("7"), Some("9")));
    }
}
