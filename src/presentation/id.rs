use std::{fmt, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationId {
    hash: String,
    timestamp_ms: u64,
}

impl PresentationId {
    pub fn hash(&self) -> &str {
        &self.hash
    }

    pub fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }
}

impl FromStr for PresentationId {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (hash, timestamp) = value.split_once('-').ok_or("Invalid ID format")?;

        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid hash".to_string());
        }

        if timestamp.len() != 13 || !timestamp.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Invalid timestamp format".to_string());
        }

        let timestamp_ms = timestamp
            .parse::<u64>()
            .map_err(|_| "Invalid timestamp".to_string())?;

        Ok(Self {
            hash: hash.to_string(),
            timestamp_ms,
        })
    }
}

impl fmt::Display for PresentationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.hash, self.timestamp_ms)
    }
}
