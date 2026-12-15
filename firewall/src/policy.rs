//! Local read-only COM adapter. COM handles never leave the worker thread.
use super::*;
use windows::{
    core::{Interface, Result as WinResult, BSTR},
    Win32::{
        Foundation::VARIANT_BOOL,
        NetworkManagement::WindowsFirewall::*,
        System::{Com::*, Ole::IEnumVARIANT, Variant::VARIANT},
    },
};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // Balanced with the successful initialization on this thread.
        unsafe { CoUninitialize() }
    }
}
fn flag(value: WinResult<VARIANT_BOOL>) -> Option<bool> {
    value.ok().map(|v| v.0 != 0)
}
fn action(value: WinResult<NET_FW_ACTION>) -> &'static str {
    match value {
        Ok(NET_FW_ACTION_ALLOW) => "Allow",
        Ok(NET_FW_ACTION_BLOCK) => "Block",
        _ => "Unknown",
    }
}
fn text(value: WinResult<BSTR>) -> String {
    match value {
        Err(_) => "Unavailable".into(),
        Ok(v) if v.is_empty() => "Not specified".into(),
        Ok(v) => v.to_string().replace(
            |c: char| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
            " ",
        ),
    }
}
fn scope(mask: i32) -> String {
    if mask == NET_FW_PROFILE2_ALL.0 {
        return "All".into();
    }
    if !(1..=7).contains(&mask) {
        return format!("Other ({mask})");
    }
    PROFILES
        .iter()
        .enumerate()
        .filter_map(|(i, &n)| (mask & (1 << i) != 0).then_some(n))
        .collect::<Vec<_>>()
        .join(", ")
}
unsafe fn read(r: &INetFwRule) -> Rule {
    let p = r.Protocol().ok();
    let protocol = match p {
        Some(6) => "TCP".into(),
        Some(17) => "UDP".into(),
        Some(1) => "ICMPv4".into(),
        Some(58) => "ICMPv6".into(),
        Some(256) => "Any".into(),
        Some(n) => n.to_string(),
        None => "Unknown".into(),
    };
    let ports = matches!(p, Some(6 | 17));
    let mut rule = Rule {
        name: text(r.Name()),
        direction: match r.Direction() {
            Ok(NET_FW_RULE_DIR_IN) => "Inbound",
            Ok(NET_FW_RULE_DIR_OUT) => "Outbound",
            _ => "Unknown",
        },
        action: action(r.Action()),
        enabled: flag(r.Enabled()),
        profiles: r.Profiles().map(scope).unwrap_or_else(|_| "Unknown".into()),
        protocol,
        local_ports: if ports {
            text(r.LocalPorts())
        } else {
            "—".into()
        },
        remote_ports: if ports {
            text(r.RemotePorts())
        } else {
            "—".into()
        },
        local_addresses: text(r.LocalAddresses()),
        remote_addresses: text(r.RemoteAddresses()),
        program: text(r.ApplicationName()),
        service: text(r.ServiceName()),
        interfaces: text(r.InterfaceTypes()),
        icmp: if matches!(p, Some(1 | 58)) {
            text(r.IcmpTypesAndCodes())
        } else {
            "—".into()
        },
        search: String::new(),
    };
    rule.search = rule.fields().join("\n").to_lowercase();
    rule
}
pub fn collect() -> Result<Snapshot, String> {
    // SAFETY: the thread owns this apartment and every interface is released
    // before its guard. VARIANT drops release enumerated dispatch references.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let _guard = Apartment;
        snapshot().map_err(|e| format!("Cannot read local firewall policy: {e}"))
    }
}
unsafe fn snapshot() -> WinResult<Snapshot> {
    let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
    let active = policy.CurrentProfileTypes()?;
    let profiles = PROFILES
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let p = NET_FW_PROFILE_TYPE2(1 << i);
            Profile {
                name,
                active: active & p.0 != 0,
                enabled: flag(policy.get_FirewallEnabled(p)),
                inbound: action(policy.get_DefaultInboundAction(p)),
                outbound: action(policy.get_DefaultOutboundAction(p)),
                block_all: flag(policy.get_BlockAllInboundTraffic(p)),
            }
        })
        .collect();
    let collection = policy.Rules()?;
    let reported = collection.Count()?.max(0) as usize;
    let iter: IEnumVARIANT = collection._NewEnum()?.cast()?;
    let mut rules = Vec::new();
    let mut bytes = 0;
    let start = std::time::Instant::now();
    let partial = loop {
        if rules.len() >= 50_000 || start.elapsed().as_secs() >= 30 {
            break true;
        }
        let mut slot = [VARIANT::default()];
        let mut n = 0;
        iter.Next(&mut slot, &mut n).ok()?;
        if n == 0 {
            break rules.len() != reported || collection.Count()? as usize != reported;
        }
        let dispatch = IDispatch::try_from(&slot[0])?;
        let rule = read(&dispatch.cast()?);
        bytes += rule.search.len()
            + rule.fields().iter().map(|v| v.len()).sum::<usize>()
            + std::mem::size_of::<Rule>();
        if bytes > 64 * 1024 * 1024 {
            break true;
        }
        rules.push(rule);
    };
    rules.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Snapshot {
        profiles,
        rules,
        reported,
        partial,
    })
}
#[test]
fn untrusted_labels_cannot_add_ticket_lines() {
    assert_eq!(text(Ok(BSTR::from("A\r\nB\u{202e}C\u{2066}D"))), "A  B C D");
    assert_eq!(text(Ok(BSTR::new())), "Not specified");
    assert_eq!(
        text(Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_ACCESSDENIED
        ))),
        "Unavailable"
    );
}
#[test]
fn unknown_values_stay_unknown() {
    assert_eq!(action(Ok(NET_FW_ACTION(17))), "Unknown");
    assert_eq!(scope(0), "Other (0)");
    assert_eq!(scope(8), "Other (8)");
    assert_eq!(yes_no(None), "Unknown");
}
#[test]
fn profile_masks() {
    assert_eq!(scope(3), "Domain, Private");
    assert_eq!(scope(7), "Domain, Private, Public");
    assert_eq!(scope(NET_FW_PROFILE2_ALL.0), "All");
    assert_ne!(scope(0), "All");
}
