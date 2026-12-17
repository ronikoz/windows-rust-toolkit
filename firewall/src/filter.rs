use firewall_viewer::Rule;

pub const VIEWS: [&str; 6] = [
    "All rules",
    "Enabled",
    "Inbound",
    "Outbound",
    "Block rules",
    "Disabled",
];
pub const COLUMNS: [(&str, i32); 8] = [
    ("Rule", 274),
    ("Direction", 98),
    ("Action", 80),
    ("Enabled", 82),
    ("Profiles", 146),
    ("Protocol", 80),
    ("Local port", 110),
    ("Remote port", 112),
];

pub fn accepts(rule: &Rule, view: usize) -> bool {
    match view {
        1 => rule.enabled == Some(true),
        2 => rule.direction == "Inbound",
        3 => rule.direction == "Outbound",
        4 => rule.action == "Block",
        5 => rule.enabled == Some(false),
        _ => true,
    }
}
fn parse_port(raw: &str) -> Option<u16> {
    let raw = raw.trim();
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}
fn explicit_port(list: &str, n: u16) -> bool {
    list.split(',').any(|part| {
        let part = part.trim();
        let Some((start, end)) = part.split_once('-') else {
            return parse_port(part) == Some(n);
        };
        match (parse_port(start), parse_port(end)) {
            (Some(lo), Some(hi)) => (lo..=hi).contains(&n),
            _ => false,
        }
    })
}
pub fn select(
    rules: &[Rule],
    view: usize,
    query: &str,
    port: &str,
    order: Option<(usize, bool)>,
) -> Result<Vec<usize>, &'static str> {
    if view >= VIEWS.len() || order.is_some_and(|(i, _)| i >= COLUMNS.len()) {
        return Err("Unknown rule view or column.");
    }
    let port = port.trim().to_ascii_lowercase();
    if port.starts_with(':') {
        return Err("Specify L or R before the colon.");
    }
    let (side, port) = port.split_once(':').unwrap_or(("", &port));
    if !matches!(side, "" | "l" | "r") {
        return Err("Use 443, L:443 or R:443.");
    }
    let n = if port.trim().is_empty() && side.is_empty() {
        None
    } else {
        Some(parse_port(port).ok_or("Use a port from 0 to 65535.")?)
    };
    let query = query.to_lowercase();
    let words: Vec<_> = query.split_whitespace().collect();
    let mut rows: Vec<_> = rules
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            accepts(r, view)
                && n.is_none_or(|n| {
                    (side != "r" && explicit_port(&r.local_ports, n))
                        || (side != "l" && explicit_port(&r.remote_ports, n))
                })
                && words.iter().all(|s| r.search.contains(s))
        })
        .map(|(i, _)| i)
        .collect();
    if let Some((col, desc)) = order {
        rows.sort_by(|&i, &j| {
            let key = rules[i].fields()[col].cmp(rules[j].fields()[col]);
            if desc {
                key.reverse()
            } else {
                key
            }
        });
    }
    Ok(rows)
}
#[test]
fn ports_are_explicit() {
    for n in [80, 200, 211, 220, 65535] {
        assert!(explicit_port("80, 200-220,65535", n))
    }
    for list in ["8080", "*", "RPC", "100-20", "79-79", "80-", "1-65536"] {
        assert!(!explicit_port(list, 80))
    }
    assert!(select(&[], 0, "", "65536", None).is_err());
}
#[cfg(test)]
fn sample() -> Rule {
    let mut rule = Rule {
        name: "Example".into(),
        direction: "Inbound",
        action: "Block",
        enabled: None,
        profiles: "Private".into(),
        protocol: "TCP".into(),
        local_ports: "8000-8020".into(),
        remote_ports: "*".into(),
        local_addresses: "*".into(),
        remote_addresses: "192.0.2.1".into(),
        program: "private-path".into(),
        service: "test".into(),
        interfaces: "All".into(),
        icmp: "—".into(),
        search: String::new(),
    };
    rule.search = rule.fields().join("\n").to_lowercase();
    rule
}
#[test]
fn invalid_input_never_broadens_selection() {
    let rules = [sample()];
    for bad in ["+80", "-1", "8 0", "65536", "８０", "443/tcp", "80,443"] {
        assert!(select(&rules, 0, "", bad, None).is_err(), "{bad}");
    }
    assert!(select(&rules, VIEWS.len(), "", "", None).is_err());
    assert!(select(&rules, 0, "", "", Some((usize::MAX, true))).is_err());
}
#[test]
fn numeric_boundaries_and_named_ports() {
    assert!(explicit_port("0, 443,65534 - 65535", 0));
    assert!(explicit_port("0, 443,65534 - 65535", 65535));
    for entry in ["0-65536", "RPC,", "+80", "0800", "80-81-82", "", "*,RPC"] {
        assert!(!explicit_port(entry, 80));
    }
}
#[test]
fn endpoint_scope() {
    let mut r = sample();
    r.remote_ports = "443".into();
    let rules = [r];
    for (port, n) in [
        ("L:8001", 1),
        ("r:8001", 0),
        ("R:443", 1),
        ("l:443", 0),
        ("443", 1),
    ] {
        assert_eq!(select(&rules, 0, "", port, None).unwrap().len(), n);
    }
    for bad in [":443", "L:", "x:80", "R:65536", "L:R:1"] {
        assert!(select(&rules, 0, "", bad, None).is_err());
    }
}
#[test]
fn remote_range_and_unicode_query() {
    let mut rule = sample();
    rule.name = "Café clients".into();
    rule.remote_ports = " 443, 9000-9010".into();
    rule.search = rule.fields().join("\n").to_lowercase();
    let rules = [rule];
    assert_eq!(
        select(&rules, 2, "  CLIENTS   café  ", " 09010 ", None).unwrap(),
        [0]
    );
    assert!(select(&rules, 2, "", "9011", None).unwrap().is_empty());
}
#[test]
fn equal_labels_retain_distinct_rows_in_both_directions() {
    let mut first = sample();
    first.name = "Zulu".into();
    let rules = [first, sample(), sample()];
    assert_eq!(
        select(&rules, 0, "", "", Some((0, false))).unwrap(),
        [1, 2, 0]
    );
    assert_eq!(
        select(&rules, 0, "", "", Some((0, true))).unwrap(),
        [0, 1, 2]
    );
}
#[test]
fn combined_search_and_ticket_scope() {
    let rule = sample();
    let ticket = rule.ticket();
    assert!(ticket.contains("Enabled: Unknown"));
    assert!(!ticket.contains("private-path") && !ticket.contains("192.0.2.1"));
    let rules = [rule];
    assert_eq!(
        select(&rules, 4, "TCP example", "8001", None).unwrap(),
        vec![0]
    );
    for view in [1, 3, 5] {
        assert!(select(&rules, view, "", "", None).unwrap().is_empty());
    }
    assert!(select(&rules, 0, "missing", "8001", None)
        .unwrap()
        .is_empty());
}
