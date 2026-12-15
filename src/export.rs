use super::*;
use std::{fs::File, io::BufWriter, path::PathBuf};
const FIELDS: [&str; 13] = [
    "schema",
    "scope",
    "source_kind",
    "channel",
    "record_id",
    "event_id",
    "level",
    "provider",
    "utc",
    "local",
    "message",
    "message_error",
    "xml",
];
fn cell(s: &str) -> String {
    let risk = s
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}')
        .starts_with(['=', '+', '-', '@'])
        || s.starts_with(['\r', '\n', '\t']);
    format!(
        "\"{}{}\"",
        if risk { "'" } else { "" },
        s.replace('"', "\"\"")
    )
}
pub struct Export {
    dest: PathBuf,
    _parents: Vec<File>,
    writer: Option<BufWriter<File>>,
    csv: bool,
}
impl Drop for Export {
    fn drop(&mut self) {
        if let Some(writer) = self.writer.take() {
            if let Err(e) = local::output::discard(writer.get_ref()) {
                eprintln!("temporary export cleanup failed: {e}")
            }
        }
    }
}
impl Export {
    pub fn new(name: &str) -> Result<Self> {
        let parents = local::file_check(name, true)?;
        let dest = PathBuf::from(name);
        let csv = match dest.extension().and_then(|s| s.to_str()) {
            Some("csv") => true,
            Some("jsonl") => false,
            _ => return Err("choose .csv or .jsonl".into()),
        };
        let temp = dest.with_file_name(format!(
            ".evt-{}-{}.tmp",
            std::process::id(),
            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        let file = local::output::create(&temp)?;
        let mut export = Self {
            dest,
            _parents: parents,
            writer: Some(BufWriter::new(file)),
            csv,
        };
        if csv {
            write!(export.writer.as_mut().unwrap(), "{}\r\n", FIELDS.join(","))?
        }
        Ok(export)
    }
    pub fn row(&mut self, row: &Value) -> Result<()> {
        let out = self.writer.as_mut().unwrap();
        if self.csv {
            for (i, key) in FIELDS.iter().enumerate() {
                if i != 0 {
                    out.write_all(b",")?
                }
                match &row[*key] {
                    Value::Null => (),
                    Value::String(s) => out.write_all(cell(s).as_bytes())?,
                    v => write!(out, "{v}")?,
                }
            }
            out.write_all(b"\r\n")?;
        } else {
            serde_json::to_writer(&mut *out, row)?;
            out.write_all(b"\n")?;
        }
        Ok(())
    }
    pub fn finish(mut self, stop: impl Fn() -> Option<&'static str>) -> Result<()> {
        let writer = self.writer.as_mut().unwrap();
        writer.flush()?;
        writer.get_ref().sync_all()?;
        if let Some(reason) = stop() {
            return Err(reason.into());
        }
        local::output::publish(writer.get_ref(), &self.dest)?;
        self.writer.take();
        Ok(())
    }
}
#[test]
fn destination_appearing_during_export_is_preserved() {
    use std::fs;
    let folder = std::env::temp_dir().join(format!(
        "evt-test-{}-{}",
        std::process::id(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    fs::create_dir(&folder).unwrap();
    let dest = folder.join("result.jsonl");
    let export = Export::new(dest.to_str().unwrap()).unwrap();
    assert!(fs::rename(&folder, folder.with_extension("moved")).is_err());
    File::create_new(&dest).unwrap().write_all(b"keep").unwrap();
    assert!(export.finish(|| None).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"keep");
    fs::remove_file(dest).unwrap();
    fs::remove_dir(folder).unwrap();
}
#[test]
fn spreadsheet() {
    for s in ["=1", " +2", "-5", "@x", "\tx", "\u{feff}=1"] {
        assert!(cell(s).starts_with("\"'"))
    }
    assert_eq!(cell("א,\"\n"), "\"א,\"\"\n\"");
}
