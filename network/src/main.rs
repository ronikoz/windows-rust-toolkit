fn main() -> std::io::Result<()> {
    use std::io::{self, Write};
    if std::env::args_os().len() != 1 {
        return Err(io::Error::other(
            "Usage: network-snapshot (local TCP and UDP JSON lines, no arguments)",
        ));
    }
    let rows = network_viewer::snapshot()?;
    let mut out = io::stdout().lock();
    for v in rows {
        writeln!(out, "{v}")?;
    }
    Ok(())
}
