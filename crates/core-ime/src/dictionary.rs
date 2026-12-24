// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bounded offline dictionary / macro table with hard RAM budget enforcement.
//! Designed to stay safely under iOS Keyboard Extension memory ceilings (30–50 MiB).

use std::collections::BTreeMap;

use crate::tables::{is_vn_alpha, is_vn_upper, vn_to_lower, vn_to_upper, vn_to_upper_char};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictError {
    MemoryLimitExceeded,
    EmptyKey,
}

/// Offline-only macro/shortcut table enforcing a strict byte ceiling.
#[derive(Debug, Clone)]
pub struct BoundedDictionary {
    entries: BTreeMap<String, String>,
    used_bytes: usize,
    max_bytes: usize,
}

impl BoundedDictionary {
    #[must_use]
    pub const fn new(max_bytes: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            used_bytes: 0,
            max_bytes,
        }
    }

    /// Approximate heap footprint per entry (key + value + BTree node overhead).
    const ENTRY_OVERHEAD: usize = 64;
    /// Hard per-entry caps preventing `SendInput` / `CGEventTap` input-queue DoS from giant macros.
    pub const MAX_KEY_CHARS: usize = 32;
    pub const MAX_VALUE_CHARS: usize = 2048;

    /// Insert or replace a macro entry (sanitizes control bytes and normalizes lookup key).
    /// Fails cleanly if it would breach `max_bytes`.
    pub fn insert(&mut self, key: String, value: String) -> Result<(), DictError> {
        let clean_key: String = key
            .chars()
            .filter(|c| !c.is_control())
            .take(Self::MAX_KEY_CHARS)
            .collect();
        if clean_key.is_empty() {
            return Err(DictError::EmptyKey);
        }
        let normalized_val = crate::charset::normalize_vietnamese_nfd_to_nfc(&value);
        let clean_val: String = normalized_val
            .chars()
            .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
            .take(Self::MAX_VALUE_CHARS)
            .collect();
        let new_cost = clean_key
            .len()
            .saturating_add(clean_val.len())
            .saturating_add(Self::ENTRY_OVERHEAD);
        let old_cost = self.entries.get(&clean_key).map_or(0, |v| {
            clean_key
                .len()
                .saturating_add(v.len())
                .saturating_add(Self::ENTRY_OVERHEAD)
        });

        let projected = self
            .used_bytes
            .saturating_sub(old_cost)
            .saturating_add(new_cost);
        if projected > self.max_bytes {
            return Err(DictError::MemoryLimitExceeded);
        }

        self.entries.insert(clean_key, clean_val);
        self.used_bytes = projected;
        Ok(())
    }

    /// Exact lookup first, falling back to case-insensitive lookup (`Vn` / `VN` matches `vn`).
    #[must_use]
    pub fn lookup(&self, key: &str) -> Option<&str> {
        if let Some(v) = self.entries.get(key) {
            return Some(v.as_str());
        }
        let lower = vn_to_lower(key);
        self.entries.get(&lower).map(String::as_str)
    }

    /// Lookup with smart capitalization matching the typed key (`VN` -> UPPERCASE, `Vn` -> Title).
    #[must_use]
    pub fn lookup_smart_case(&self, key: &str) -> Option<String> {
        if let Some(exact) = self.entries.get(key) {
            return Some(exact.clone());
        }
        let lower = vn_to_lower(key);
        let val = self.entries.get(&lower)?;
        let mut chars = key.chars();
        let first_upper = chars.next().is_some_and(is_vn_upper);
        let all_upper = first_upper
            && key.chars().filter(|&c| is_vn_alpha(c)).count() >= 2
            && key.chars().filter(|&c| is_vn_alpha(c)).all(is_vn_upper);
        if all_upper {
            Some(vn_to_upper(val))
        } else if first_upper {
            let mut vchars = val.chars();
            match vchars.next() {
                Some(first) => {
                    let mut out = String::with_capacity(val.len());
                    out.push(vn_to_upper_char(first));
                    out.push_str(vchars.as_str());
                    Some(out)
                }
                None => Some(String::new()),
            }
        } else {
            Some(val.clone())
        }
    }

    /// Remove a single macro entry and reclaim its accounted bytes.
    pub fn remove(&mut self, key: &str) -> bool {
        if let Some(old_val) = self.entries.remove(key) {
            let cost = key
                .len()
                .saturating_add(old_val.len())
                .saturating_add(Self::ENTRY_OVERHEAD);
            self.used_bytes = self.used_bytes.saturating_sub(cost);
            true
        } else {
            false
        }
    }

    /// Clear all macro entries and reset byte usage to zero.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    #[must_use]
    pub const fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    #[must_use]
    pub const fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
