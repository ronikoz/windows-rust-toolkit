use super::{Catalogue, Entry, Protocol};
pub fn kind(e: &Entry) -> &'static str {
    match e.protocol {
        Protocol::Rdp => "RDP",
        Protocol::Ssh => "SSH",
    }
}
pub fn filtered(data: &Catalogue, q: &str, filter: i32) -> Vec<usize> {
    let q = q.to_lowercase();
    let mut ids: Vec<_> = data
        .connections
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let visible = match filter {
                1 => e.protocol == Protocol::Rdp,
                2 => e.protocol == Protocol::Ssh,
                3 => e.production,
                _ => true,
            };
            if !visible || q.trim().is_empty() {
                return visible;
            }
            let summary = e.summary(false).to_lowercase();
            q.split_whitespace().all(|word| summary.contains(word))
        })
        .map(|(i, _)| i)
        .collect();
    ids.sort_by_cached_key(|&i| {
        let e = &data.connections[i];
        format!("{}/{}", e.folder, e.name).to_ascii_lowercase()
    });
    ids
}
