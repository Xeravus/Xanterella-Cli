use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]

pub enum ImportOutcome {
    Created,
    Updated,
    Unchanged,
}

impl ImportOutcome {
    #[allow(clippy::inherent_to_string)]

    pub fn to_string(self) -> String {
        match self {
            ImportOutcome::Created => String::from("Created"),
            ImportOutcome::Updated => String::from("Updated"),
            ImportOutcome::Unchanged => String::from("Unchanged"),
        }
    }

    pub fn to_str(&self) -> &str {
        match self {
            ImportOutcome::Created => "Created",
            ImportOutcome::Updated => "Updated",
            ImportOutcome::Unchanged => "Unchanged",
        }
    }
}

pub fn content_hash(content: &[u8]) -> String {
    Sha256::digest(content).iter().map(|byte| format!("{byte:02x}")).collect()
}
