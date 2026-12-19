//! Mac client boundary. Only pure profile and workspace code is enabled by default.
#[path = "../../src/profiles.rs"]
pub mod profiles;
pub use profiles::{host, parse, Catalogue, Entry, Protocol};
#[path = "../../src/gui/search.rs"]
pub mod search;
pub use search::{filtered, kind};
#[path = "../../src/gui/model.rs"]
pub mod model;
#[path = "../../src/gui/rdp_file.rs"]
pub mod rdp_file;
#[cfg(feature = "engines")]
#[path = "../../src/gui/rdp_session.rs"]
pub mod rdp_session;
#[cfg(feature = "engines")]
#[path = "../../src/gui/transport.rs"]
pub mod sessions;
#[cfg(feature = "engines")]
#[path = "../../src/gui/ssh_session.rs"]
pub mod ssh_session;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_tree_and_protocol_search_preserve_identity() {
        let demo = parse(include_bytes!("../../demo.json").as_slice()).unwrap();
        let mut workspace = model::Workspace::default();
        for (q, filter, name) in [
            ("studio", 1, "Design Studio"),
            ("db8", 2, "Console"),
            ("gateway", 3, "Core Gateway"),
        ] {
            let ids = filtered(&demo, q, filter);
            workspace.rebuild(&demo, &ids, true);
            assert!(workspace
                .rows
                .iter()
                .filter_map(model::Row::profile)
                .any(|i| demo.connections[i].name == name));
        }
    }
}
