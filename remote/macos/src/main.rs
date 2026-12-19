//! Local, read-only smoke tool for the first macOS milestone.
use remote_manager_mac::{filtered, model::Workspace, parse, rdp_file};
fn main() -> Result<(), &'static str> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [flag] if flag == "--rdp-stdin" => {
            let entry = rdp_file::parse(std::io::stdin().lock(), "Imported")?;
            println!("Review RDP destination   {}", entry.endpoint());
        }
        [] | [_] => {
            let data = parse(include_bytes!("../../demo.json").as_slice())?;
            let ids = filtered(
                &data,
                args.first().map(String::as_str).unwrap_or_default(),
                0,
            );
            let mut tree = Workspace::default();
            tree.rebuild(&data, &ids, true);
            for row in tree.rows {
                println!("{}", row.label(&data));
            }
        }
        _ => return Err("Pass one search term or --rdp-stdin"),
    }
    Ok(())
}
