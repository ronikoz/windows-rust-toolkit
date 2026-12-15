use firewall_viewer::*;
use serde_json::json;
fn main() -> Result<(), String> {
    let start = std::time::Instant::now();
    let snap = collect()?;
    let elapsed = start.elapsed().as_millis();
    let profiles:Vec<_>=snap.profiles.iter().map(|p|json!({"name":p.name,"active":p.active,"enabled":p.enabled,"inbound":p.inbound,"outbound":p.outbound,"block_all":p.block_all})).collect();
    let rules:Vec<_>=snap.rules.iter().map(|r|json!({"name":r.name,"enabled":r.enabled,"direction":r.direction,"action":r.action,"profiles":r.profiles,"protocol":r.protocol,"local":r.local_ports,"remote":r.remote_ports})).collect();
    println!(
        "{}",
        json!({"ms":elapsed,"profiles":profiles,"rules":rules,"partial":snap.partial,"reported":snap.reported})
    );
    Ok(())
}
