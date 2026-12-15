use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime, UtcOffset};
pub fn utc(s: &str) -> Result<OffsetDateTime> {
    if !s.ends_with('Z') {
        return Err("expected UTC timestamp ending in Z".into());
    }
    Ok(OffsetDateTime::parse(s, &Rfc3339)?)
}

pub fn local_timestamp(dt: OffsetDateTime) -> Result<String> {
    let offset = UtcOffset::local_offset_at(dt)?;
    Ok(dt
        .checked_to_offset(offset)
        .ok_or("local timestamp out of range")?
        .format(&Rfc3339)?)
}

pub fn whole_seconds(dt: OffsetDateTime) -> Result<String> {
    Ok(dt.replace_nanosecond(0)?.format(&Rfc3339)?)
}

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn summary(xml: &str) -> Result<Value> {
    let doc = roxmltree::Document::parse(xml)?;
    let system = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("System"))
        .ok_or("missing System")?;
    let field = |name: &str| system.children().find(|n| n.has_tag_name(name));
    let text = |name: &str| field(name).and_then(|n| n.text());
    Ok(json!({
    "channel": text("Channel"),
    "record_id": text("EventRecordID").map(str::parse::<u64>).transpose()?,
    "event_id": text("EventID").map(str::parse::<u32>).transpose()?,
    "level": text("Level").map(str::parse::<u8>).transpose()?,
    "provider": field("Provider").and_then(|n|n.attribute("Name")),
    "utc": field("TimeCreated").and_then(|n|n.attribute("SystemTime"))
    }))
}
