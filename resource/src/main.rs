use std::{
    io::{self, Write},
    time::Duration,
};
fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let samples = match args.next() {
        None => 2,
        Some(v) => v.parse::<u32>().unwrap_or(0),
    };
    if !(1..=300).contains(&samples) || args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: resource-snapshot [1..300]",
        ));
    }
    let mut sampler = resource_snapshot::Sampler::default();
    let mut out = io::stdout().lock();
    for sample in 0..samples {
        if sample > 0 {
            std::thread::sleep(Duration::from_secs(1))
        }
        writeln!(out, "{}", sampler.snapshot()?)?;
        out.flush()?;
    }
    Ok(())
}
