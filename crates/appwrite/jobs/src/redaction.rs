//! A deployment's secrets as observed by the jobs worker.

use std::collections::HashSet;

use appwrite_core::database::documents::Attributes;
use sha2::{Digest, Sha256};
use utopia_database::Document;

const MASK: &str = "***";
const HIDDEN: &str = "Build logs are hidden: a secret variable was changed or deleted after this build started, so its value could not be masked.";
const MIN_LINE_LENGTH: usize = 8;
const BUILD_KEY_PREFIX: &str = "ephemeral_";

#[derive(Default)]
pub struct Redactor {
    values: Vec<String>,
    observed: bool,
    hidden: bool,
    noticed: bool,
}

impl Redactor {
    pub fn observe(&mut self, resource: &Document, fingerprint: &str) {
        let variables = resource
            .nested("varsProject")
            .into_iter()
            .chain(resource.nested("vars"))
            .filter(|variable| variable.boolean("secret") == Some(true))
            .collect::<Vec<_>>();
        if !self.observed {
            self.observed = true;
            if !fingerprint.is_empty() {
                let mut revisions: Vec<_> = variables
                    .iter()
                    .map(|variable| {
                        let updated = variable.string_or_empty("$updatedAt");
                        format!("{}@{updated}", variable.id())
                    })
                    .collect();
                revisions.sort_unstable();
                self.hidden = format!("{:x}", Sha256::digest(revisions.join("\n"))) != fingerprint;
            }
        }
        for variable in variables {
            let value = variable.string_or_empty("value");
            if value.is_empty() {
                continue;
            }
            if value.contains('\n') {
                self.values.extend(
                    value.split('\n').map(str::trim).filter(|line| line.len() >= MIN_LINE_LENGTH).map(str::to_owned),
                );
            }
            self.values.push(value);
        }
        let mut seen = HashSet::new();
        self.values.retain(|value| seen.insert(value.clone()));
        self.values.sort_by_key(|value| std::cmp::Reverse(value.len()));
    }

    pub fn redact(&mut self, mut logs: String) -> String {
        if self.hidden {
            return if std::mem::replace(&mut self.noticed, true) { String::new() } else { HIDDEN.to_owned() };
        }
        for secret in &self.values {
            logs = logs.replace(secret, MASK);
        }

        let mut offset = 0;
        while let Some(found) = logs[offset..].find(BUILD_KEY_PREFIX) {
            let start = offset + found;
            let token_start = start + BUILD_KEY_PREFIX.len();
            let token_end = token_start
                + logs[token_start..]
                    .bytes()
                    .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
                    .count();
            let mut segments = logs[token_start..token_end].split('.');
            let length = segments
                .by_ref()
                .take(3)
                .try_fold(0, |length, segment| (!segment.is_empty()).then_some(length + segment.len()));
            let has_three = logs[token_start..token_end].split('.').take(3).count() == 3;
            if let Some(length) = length.filter(|_| has_three) {
                logs.replace_range(start..token_start + length + 2, MASK);
                offset = start + MASK.len();
            } else {
                offset = token_start;
            }
        }
        logs
    }
}
