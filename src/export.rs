use super::*;
use std::{
    fs::{self, File},
    io::BufWriter,
    path::PathBuf,
};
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
    temp: PathBuf,
    writer: Option<BufWriter<File>>,
    csv: bool,
}
impl Drop for Export {
    fn drop(&mut self) {
        self.writer.take();
        if let Err(e) = fs::remove_file(&self.temp) {
            eprintln!("temporary export cleanup failed: {e}")
        }
    }
}
impl Export {
    pub fn new(name: &str) -> Result<Self> {
        local::file_check(name, true)?;
        let dest = PathBuf::from(name);
        let csv = match dest.extension().and_then(|s| s.to_str()) {
            Some("csv") => true,
            Some("jsonl") => false,
            _ => return Err("choose .csv or .jsonl".into()),
        };
        let temp = dest.with_file_name(format!(
            ".evt-{}-{}.tmp",
            std::process::id(),
            Utc::now().timestamp_micros()
        ));
        let file = File::create_new(&temp)?;
        let mut export = Self {
            dest,
            temp,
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
        let mut writer = self.writer.take().unwrap();
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        if let Some(reason) = stop() {
            return Err(reason.into());
        }
        // Atomic no-clobber publication on a local filesystem supporting hard links.
        // Drop removes the temporary name after publication or on any error.
        fs::hard_link(&self.temp, &self.dest)?;
        Ok(())
    }
}
#[test]
fn spreadsheet() {
    for s in ["=1", " +2", "-5", "@x", "\tx", "\u{feff}=1"] {
        assert!(cell(s).starts_with("\"'"))
    }
    assert_eq!(cell("א,\"\n"), "\"א,\"\"\n\"");
}
