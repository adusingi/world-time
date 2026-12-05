//! Short-link storage: the port of the old Pages Function
//! `functions/_lib/shortLinks.js` (deleted; `git show 0d60289:functions/_lib/shortLinks.js`).
//!
//! The `SHARE_LINKS` KV namespace maps an id to a meeting link's `m` value.
//! Ids come from the value (see [`meet_core::short_link_ids`]), so the same
//! value always gets the same id, a write never overwrites a different link,
//! and ids are byte-identical to the ones the old Pages Function wrote.

use meet_core::{is_valid_short_id, short_link_ids};

use crate::host::{Host, HostError};

/// Why a value could not be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveError {
    /// KV failed.
    Host(HostError),
    /// Every id from 7 to 16 characters holds another value (never seen in practice).
    Exhausted,
}

impl From<HostError> for SaveError {
    fn from(err: HostError) -> Self {
        Self::Host(err)
    }
}

/// Store `value` and return its short id. Idempotent. The caller validates
/// `value` with [`meet_core::is_valid_share_value`] first.
///
/// # Errors
/// [`SaveError::Host`] when KV fails, [`SaveError::Exhausted`] when every
/// candidate id holds a different value.
pub async fn save_link(host: &dyn Host, value: &str) -> Result<String, SaveError> {
    for id in short_link_ids(value) {
        match host.kv_get(&id).await? {
            Some(existing) if existing == value => return Ok(id),
            Some(_) => {}
            None => {
                host.kv_put(&id, value).await?;
                return Ok(id);
            }
        }
    }
    Err(SaveError::Exhausted)
}

/// The stored value of a short id; `None` for a malformed or unknown id.
///
/// # Errors
/// [`HostError`] when KV fails.
pub async fn resolve_link(host: &dyn Host, id: &str) -> Result<Option<String>, HostError> {
    if !is_valid_short_id(id) {
        return Ok(None);
    }
    host.kv_get(id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::memory::MemoryHost;
    use pollster::block_on;

    // Printed by the old JS `saveLink` on an empty KV. That Pages Function
    // was deleted in ticket 05; read it with
    // `git show 0d60289:functions/_lib/shortLinks.js`. These ids pin old
    // links already shared in the wild (map decision D6): never change them.
    const TOKYO: &str = "Tokyo_Japan_Asia%2FTokyo_35.6895_139.6917";
    const JS_IDS: &[(&str, &str)] = &[
        (TOKYO, "gSABXdW"),
        (
            "Okayama_Japan_Asia%2FTokyo_34.66_133.93~Paris_France_Europe%2FParis_48.86_2.35~New%20York_USA_America%2FNew_York_40.71_-74.01",
            "zGDXHpP",
        ),
        (
            "Kathmandu_Nepal_Asia%2FKathmandu_27.717245000000002_85.3240",
            "r0CwTZF",
        ),
        (
            "S%C3%A3o%20Paulo_Brazil_America%2FSao_Paulo_-23.55_-46.63",
            "6xugI72",
        ),
    ];

    #[test]
    fn ids_match_the_old_js_function() {
        for (value, js_id) in JS_IDS {
            let host = MemoryHost::default();
            assert_eq!(block_on(save_link(&host, value)).as_deref(), Ok(*js_id));
            let found = block_on(resolve_link(&host, js_id));
            assert_eq!(found, Ok(Some((*value).to_owned())));
        }
        // The JS script's collision case: "gSABXdW" holds "other".
        let host = MemoryHost::default();
        host.kv
            .borrow_mut()
            .insert("gSABXdW".into(), "other".into());
        assert_eq!(block_on(save_link(&host, TOKYO)).as_deref(), Ok("gSABXdWl"));
    }

    #[test]
    fn a_link_written_by_the_js_function_resolves() {
        let host = MemoryHost::default();
        host.kv
            .borrow_mut()
            .insert("zGDXHpP".into(), JS_IDS[1].0.into());
        let found = block_on(resolve_link(&host, "zGDXHpP"));
        assert_eq!(found, Ok(Some(JS_IDS[1].0.to_owned())));
        assert_eq!(block_on(resolve_link(&host, "zGDXHpQ")), Ok(None));
    }

    #[test]
    fn same_value_same_id_and_collisions_grow_the_id() {
        let host = MemoryHost::default();
        let value = "A_B_UTC_1_2";
        let first = block_on(save_link(&host, value)).unwrap();
        assert_eq!(first.len(), 7);
        assert_eq!(block_on(save_link(&host, value)).unwrap(), first);
        // Someone else's value under the 7-char id: the id grows by one.
        host.kv.borrow_mut().insert(first.clone(), "other".into());
        let second = block_on(save_link(&host, value)).unwrap();
        assert_eq!(second.len(), 8);
        assert!(second.starts_with(&first));
        assert_eq!(
            host.kv.borrow().get(&first).map(String::as_str),
            Some("other")
        );
    }

    #[test]
    fn exhausted_and_broken_kv() {
        let host = MemoryHost::default();
        for id in short_link_ids("v") {
            host.kv.borrow_mut().insert(id, "taken".into());
        }
        assert_eq!(block_on(save_link(&host, "v")), Err(SaveError::Exhausted));
        let broken = MemoryHost {
            broken_kv: true,
            ..MemoryHost::default()
        };
        let err = block_on(save_link(&broken, "v"));
        assert_eq!(err, Err(SaveError::Host(HostError::Storage)));
    }

    #[test]
    fn malformed_ids_do_not_touch_kv() {
        let broken = MemoryHost {
            broken_kv: true,
            ..MemoryHost::default()
        };
        assert_eq!(block_on(resolve_link(&broken, "ab-cd!")), Ok(None));
        assert_eq!(block_on(resolve_link(&broken, "abc")), Ok(None));
    }
}
