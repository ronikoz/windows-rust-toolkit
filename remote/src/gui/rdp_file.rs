//! Decode a bounded direct-desktop configuration without applying its settings.
use super::{host, Entry, Protocol};
use std::{io::Read, net::Ipv6Addr};
const LIMIT: u64 = 256 * 1024;

const INVALID: &str = "Invalid RDP file or ambiguous endpoint";
const ENCODING: &str = "Expected UTF-8 or UTF-16LE";
const UNSUPPORTED: &str = "Only direct desktop connections can be imported";

fn port(s: &str) -> Result<u16, &'static str> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(INVALID);
    }
    s.parse::<u16>().ok().filter(|&v| v != 0).ok_or(INVALID)
}

fn endpoint(s: &str) -> Result<(&str, Option<u16>), &'static str> {
    if let Some(rest) = s.strip_prefix('[') {
        let (ip, tail) = rest.split_once(']').ok_or(INVALID)?;
        ip.parse::<Ipv6Addr>().map_err(|_| INVALID)?;
        return Ok((
            ip,
            if tail.is_empty() {
                None
            } else {
                Some(port(tail.strip_prefix(':').ok_or(INVALID)?)?)
            },
        ));
    }
    if host(s) {
        return Ok((s, None));
    }
    let (name, p) = s.split_once(':').ok_or(INVALID)?;
    if !host(name) {
        return Err(INVALID);
    }
    Ok((name, Some(port(p)?)))
}

pub fn parse(input: impl Read, stem: &str) -> Result<Entry, &'static str> {
    let mut bytes = Vec::new();
    input
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read RDP file")?;
    if bytes.len() as u64 > LIMIT {
        return Err("RDP file exceeds 256 KiB");
    }
    let text = if bytes.starts_with(&[255, 254]) || bytes.get(1) == Some(&0) {
        let raw = bytes.strip_prefix(&[255, 254]).unwrap_or(&bytes);
        if raw.len() % 2 != 0 {
            return Err(ENCODING);
        }
        let units: Vec<_> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
            .collect();
        String::from_utf16(&units).map_err(|_| ENCODING)?
    } else {
        String::from_utf8(bytes).map_err(|_| ENCODING)?
    };
    let mut address = None;
    let mut separate = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line.chars().any(|c| c.is_control() && c != '\t') {
            return Err(INVALID);
        }
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.splitn(3, ':');
        let key = fields.next().ok_or(INVALID)?.trim().to_ascii_lowercase();
        let kind = fields.next().ok_or(INVALID)?.trim();
        let value = fields.next().ok_or(INVALID)?.trim();
        if key.is_empty() || !matches!(kind, "i" | "s" | "b") {
            return Err(INVALID);
        }
        match key.as_str() {
            "full address" if kind == "s" && address.is_none() => address = Some(endpoint(value)?),
            "server port" if kind == "i" && separate.is_none() => separate = Some(port(value)?),
            "full address" | "server port" => return Err(INVALID),
            "gatewayusagemethod"
            | "remoteapplicationmode"
            | "use redirection server name"
            | "enablerdsaadauth"
            | "targetisaadjoined"
            | "rdgiskdcproxy"
                if kind != "i" || value != "0" =>
            {
                return Err(UNSUPPORTED)
            }
            "alternate full address"
            | "alternate shell"
            | "shell working directory"
            | "loadbalanceinfo"
            | "workspace id"
            | "pcb"
            | "kdcproxyname"
            | "signature"
            | "signscope"
                if !value.is_empty() =>
            {
                return Err(UNSUPPORTED)
            }
            "remoteapplicationmode" => {}
            k if (k.starts_with("remoteapp") || k.starts_with("gatewayhostname"))
                && !value.is_empty() =>
            {
                return Err(UNSUPPORTED)
            }
            _ => {} // Discard all other settings, including credentials.
        }
    }
    let (target, inline) = address.ok_or(INVALID)?;
    if inline.is_some() && separate.is_some() && inline != separate {
        return Err(INVALID);
    }
    let safe: String = stem
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || " ._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = safe.trim_matches([' ', '.']);
    Ok(Entry {
        folder: "Imported".into(),
        name: if name.is_empty() { "Desktop" } else { name }.into(),
        protocol: Protocol::Rdp,
        host: target.into(),
        port: inline.or(separate),
        production: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basic() {
        let text="\u{feff}Full Address:s:lab.example:3390\r\nserver port:i:3390\r\nusername:s:PRIVATE\r\npassword 51:b:PRIVATE\r\nscreen mode id:i:2";
        let entry = parse(text.as_bytes(), " Lab 🚀 ").unwrap();
        assert_eq!(entry.name, "Lab _");
        assert_eq!(entry.folder, "Imported");
        assert_eq!(entry.protocol, Protocol::Rdp);
        assert_eq!(entry.endpoint(), "lab.example:3390");
        assert!(!format!("{entry:?}").contains("PRIVATE"));
    }
    #[test]
    fn unicode_and_ipv6() {
        for bom in ["", "\u{feff}"] {
            let bytes: Vec<_> = format!("{bom}server port:i:443\nfull address:s:[2001:db8::1]")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            let e = parse(&bytes[..], &"x".repeat(100)).unwrap();
            assert_eq!(e.endpoint(), "[2001:db8::1]:443");
            assert_eq!(e.name.len(), 64);
        }
        for (s, want) in [
            ("::1", "[::1]:3389"),
            ("[::1]:3391", "[::1]:3391"),
            ("192.0.2.1", "192.0.2.1:3389"),
        ] {
            assert_eq!(
                parse(format!("full address:s:{s}").as_bytes(), "..")
                    .unwrap()
                    .endpoint(),
                want
            );
        }
    }
    #[test]
    fn rejected() {
        for s in [
            "",
            "full address:s:-x",
            "full address:s:a@b",
            "full address:s:a:0",
            "full address:s:a:65536",
            "full address:s:a\0",
            "full address:i:1",
            "full address:s:[lab]:22",
            "full address:s:127.1",
        ] {
            assert!(parse(s.as_bytes(), "x").is_err());
        }
        for line in [
            "FULL ADDRESS:s:b",
            "server port:i:22",
            "server port:s:2",
            "gatewayhostname:s:gw",
            "gatewayhostname:s:0",
            "remoteapplicationprogram:s:0",
            "gatewayusagemethod:i:1",
            "RemoteApplicationMode:i:1",
            "remoteapplicationprogram:s:app",
            "alternate shell:s:app",
            "loadbalanceinfo:s:x",
            "alternate full address:s:a",
            "signature:s:x",
        ] {
            assert!(parse(format!("full address:s:a:3390\n{line}").as_bytes(), "x").is_err());
        }
        for data in [
            vec![255, 254, 1],
            vec![255, 254, 0, 216],
            vec![255],
            vec![0; LIMIT as usize + 1],
        ] {
            assert!(parse(&data[..], "x").is_err());
        }
    }
}
