mod policy;
pub use policy::collect;

pub const PROFILES: [&str; 3] = ["Domain", "Private", "Public"];
pub struct Profile {
    pub name: &'static str,
    pub active: bool,
    pub enabled: Option<bool>,
    pub inbound: &'static str,
    pub outbound: &'static str,
    pub block_all: Option<bool>,
}

pub struct Snapshot {
    pub profiles: Vec<Profile>,
    pub rules: Vec<Rule>,
    pub reported: usize,
    pub partial: bool,
}

pub struct Rule {
    pub name: String,
    pub direction: &'static str,
    pub action: &'static str,
    pub enabled: Option<bool>,
    pub profiles: String,
    pub protocol: String,
    pub local_ports: String,
    pub remote_ports: String,
    pub local_addresses: String,
    pub remote_addresses: String,
    pub program: String,
    pub service: String,
    pub interfaces: String,
    pub icmp: String,
    pub search: String,
}

pub fn yes_no(x: Option<bool>) -> &'static str {
    match x {
        Some(true) => "Yes",
        Some(false) => "No",
        None => "Unknown",
    }
}
impl Rule {
    pub fn fields(&self) -> [&str; 14] {
        [
            &self.name,
            self.direction,
            self.action,
            yes_no(self.enabled),
            &self.profiles,
            &self.protocol,
            &self.local_ports,
            &self.remote_ports,
            &self.local_addresses,
            &self.remote_addresses,
            &self.program,
            &self.service,
            &self.interfaces,
            &self.icmp,
        ]
    }
    pub fn ticket(&self) -> String {
        format!(
            concat!(
                "Subject: Review firewall rule — {}\r\n",
                "{} / {} / {} / Enabled: {}\r\n",
                "Profiles: {}\r\nLocal port: {}    Remote port: {}\r\n",
                "Host and impact: [verify]\r\nObserved behavior: [describe]\r\n",
                "Request: Verify applicable policy and traffic evidence."
            ),
            self.name,
            self.direction,
            self.action,
            self.protocol,
            yes_no(self.enabled),
            self.profiles,
            self.local_ports,
            self.remote_ports
        )
    }
    pub fn details(&self) -> String {
        let labels = [
            "Rule",
            "Direction",
            "Action",
            "Enabled",
            "Profiles",
            "Protocol",
            "Local port",
            "Remote port",
            "Local address",
            "Remote address",
            "Program",
            "Service",
            "Interface types",
            "ICMP types and codes",
        ];
        labels
            .into_iter()
            .zip(self.fields())
            .map(|(label, value)| format!("{label}: {value}"))
            .collect::<Vec<_>>()
            .join("\r\n")
    }
}
