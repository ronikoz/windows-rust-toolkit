use service_viewer::snapshot;
use std::io;
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let q = args
        .next()
        .unwrap_or_default()
        .into_string()
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?
        .to_lowercase();
    if args.next().is_some() || q == "--help" {
        eprintln!("service-snapshot [name-fragment]   Local visible Win32 services, JSON lines. Null PID means unavailable.");
        return if q == "--help" {
            Ok(())
        } else {
            Err(io::ErrorKind::InvalidInput.into())
        };
    }
    let mut rows = snapshot()?;
    let total = rows.len();
    rows.retain(|r| {
        ["name", "display"].iter().any(|k| {
            r[*k]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .contains(&q)
        })
    });
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    eprintln!(
        "{} matches among {total} visible local Win32 services",
        rows.len()
    );
    use io::Write;
    let mut out = io::stdout().lock();
    for row in rows {
        writeln!(out, "{row}")?
    }
    Ok(())
}
