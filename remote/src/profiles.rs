use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Read, net::IpAddr};

pub(crate) const LIMIT: u64 = 1024 * 1024;
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub version: u8,
    pub connections: Vec<Entry>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Rdp,
    Ssh,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub folder: String,
    pub name: String,
    pub protocol: Protocol,
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub production: bool,
}

fn label(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.trim() == s
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
}
pub fn host(s: &str) -> bool {
    if s.parse::<IpAddr>().is_ok() {
        return true;
    }
    // Exclude resolver-dependent legacy numeric addresses and option-like input.
    s.len() <= 253
        && !s.split('.').all(|a| {
            a.bytes().all(|b| b.is_ascii_digit()) || a.to_ascii_lowercase().starts_with("0x")
        })
        && s.split('.').all(|a| {
            (1..=63).contains(&a.len())
                && !a.starts_with('-')
                && !a.ends_with('-')
                && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
impl Entry {
    pub fn endpoint(&self) -> String {
        let port = self.port.unwrap_or(match self.protocol {
            Protocol::Rdp => 3389,
            Protocol::Ssh => 22,
        });
        match self.host.parse::<IpAddr>() {
            Ok(IpAddr::V6(v)) => format!("[{v}]:{port}"),
            _ => format!("{}:{port}", self.host),
        }
    }
    pub fn summary(&self, advanced: bool) -> String {
        let env = if self.production { "[PRODUCTION] " } else { "" };
        let (kind, policy) = match self.protocol {
            Protocol::Ssh => ("SSH", "verified host key required | forwarding off"),
            Protocol::Rdp => ("RDP", "verified server + NLA required | redirection off"),
        };
        let mut text = format!(
            "{env}{}/{} | {kind} | {}",
            self.folder,
            self.name,
            self.endpoint()
        );
        if advanced {
            text.push_str(" | proposed policy: ");
            text.push_str(policy);
        }
        text
    }
}
pub fn parse(input: impl Read) -> Result<Catalogue, &'static str> {
    let mut buf = Vec::new();
    input
        .take(LIMIT + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "Cannot read input")?;
    if buf.len() as u64 > LIMIT {
        return Err("Catalogue exceeds 1 MiB");
    }
    let data: Catalogue = serde_json::from_slice(&buf).map_err(|_| {
        "Invalid JSON or unsupported field. Use the version 1 example and omit secrets."
    })?;
    if data.version != 1 || data.connections.len() > 4096 {
        return Err("Expected version 1 and at most 4096 entries");
    }
    let mut paths = HashSet::new();
    for e in &data.connections {
        if !label(&e.name)
            || e.folder.split('/').count() > 8
            || !e.folder.split('/').all(label)
            || !host(&e.host)
            || e.port == Some(0)
        {
            return Err("Invalid name, folder, host or port");
        }
        if !paths.insert((e.folder.to_ascii_lowercase(), e.name.to_ascii_lowercase())) {
            return Err("Duplicate folder/name");
        }
    }
    Ok(data)
}
