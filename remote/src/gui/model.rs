//! Offline workspace. Indexes are valid for one catalogue generation only.
use super::{Catalogue, Entry};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
pub enum Row {
    Folder {
        path: String,
        depth: usize,
        expanded: bool,
        count: usize,
    },
    Profile {
        index: usize,
        depth: usize,
    },
}
impl Row {
    pub fn profile(&self) -> Option<usize> {
        if let Self::Profile { index, .. } = self {
            Some(*index)
        } else {
            None
        }
    }
    pub fn label(&self, data: &Catalogue) -> String {
        match self {
            Self::Folder {
                path,
                depth,
                expanded,
                count,
            } => format!(
                "{} | {} | {} | {}",
                if *expanded { "Expanded" } else { "Collapsed" },
                depth,
                path,
                count
            ),
            Self::Profile { index, depth } => {
                let e = &data.connections[*index];
                format!(
                    "{} | {} | {} | {} | {} | {}",
                    super::kind(e),
                    depth,
                    e.name,
                    e.folder,
                    e.endpoint(),
                    if e.production {
                        "Production"
                    } else {
                        "Standard"
                    }
                )
            }
        }
    }
}
#[derive(Default)]
pub struct Workspace {
    pub closed: BTreeSet<String>,
    pub rows: Vec<Row>,
    pub tabs: Vec<usize>,
    pub start: usize,
}
impl Workspace {
    pub fn rebuild(&mut self, data: &Catalogue, ids: &[usize], search: bool) {
        self.rows.clear();
        // Sort path components separately so similarly named folders never interleave.
        let mut ordered: Vec<_> = ids
            .iter()
            .map(|&i| (data.connections[i].folder.as_str(), Some(i)))
            .collect();
        if !search && ids.len() == data.connections.len() {
            ordered.extend(data.folders.iter().map(|path| (path.as_str(), None)));
        }
        ordered.sort_by_cached_key(|&(folder, id)| {
            (
                folder
                    .split('/')
                    .map(str::to_ascii_lowercase)
                    .collect::<Vec<_>>(),
                id.map(|i| data.connections[i].name.to_ascii_lowercase()),
            )
        });
        let mut stack: Vec<(String, usize)> = Vec::new();
        for (folder, index) in ordered {
            let mut path = String::new();
            let mut hidden = false;
            for (depth, part) in folder.split('/').enumerate() {
                if depth != 0 {
                    path.push('/')
                }
                path.push_str(part);
                let key = path.to_ascii_lowercase();
                let expanded = search || !self.closed.contains(&key);
                if stack.get(depth).is_none_or(|(p, _)| p != &key) {
                    stack.truncate(depth);
                    stack.push((key, self.rows.len()));
                    self.rows.push(Row::Folder {
                        path: path.clone(),
                        depth,
                        expanded,
                        count: 0,
                    });
                }
                if let Row::Folder { count, .. } = &mut self.rows[stack[depth].1] {
                    *count += usize::from(index.is_some());
                }
                if !expanded {
                    hidden = true;
                    break;
                }
            }
            if let Some(index) = index.filter(|_| !hidden) {
                self.rows.push(Row::Profile {
                    index,
                    depth: stack.len(),
                })
            }
        }
    }
    pub fn reveal(&mut self, e: &Entry) {
        let mut path = e.folder.to_ascii_lowercase();
        loop {
            self.closed.remove(&path);
            if let Some(i) = path.rfind('/') {
                path.truncate(i)
            } else {
                break;
            }
        }
    }
    pub fn open(&mut self, id: usize) {
        if !self.tabs.contains(&id) {
            self.tabs.push(id)
        }
        let pos = self.tabs.iter().position(|x| *x == id).unwrap_or(0);
        self.start = self.start.min(pos).max(pos.saturating_sub(2));
    }
    pub fn close(&mut self, slot: usize, active: Option<usize>) -> Option<usize> {
        if slot >= self.tabs.len() {
            return active;
        }
        let removed = self.tabs.remove(slot);
        self.start = self.start.min(self.tabs.len().saturating_sub(3));
        if active != Some(removed) {
            return active;
        }
        self.tabs
            .get(slot.min(self.tabs.len().saturating_sub(1)))
            .copied()
    }
    pub fn cycle(&self, active: Option<usize>, back: bool) -> Option<usize> {
        let n = self.tabs.len();
        if n == 0 {
            return None;
        }
        let pos = self.tabs.iter().position(|&x| Some(x) == active);
        Some(self.tabs[pos.map_or(0, |i| if back { (i + n - 1) % n } else { (i + 1) % n })])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collapse_is_scoped_and_search_is_temporary() {
        let mut d = super::super::parse(include_bytes!("../../example.json").as_slice()).unwrap();
        d.connections[0].folder = "Lab/Win".into();
        d.connections[1].folder = "lab/Win2".into();
        let mut w = Workspace::default();
        w.closed.insert("lab/win".into());
        w.rebuild(&d, &[0, 1], false);
        assert_eq!(
            w.rows.iter().filter_map(Row::profile).collect::<Vec<_>>(),
            [1]
        );
        w.rebuild(&d, &[0], true);
        assert_eq!(w.rows.last().unwrap().profile(), Some(0));
        assert!(w.closed.contains("lab/win"));
        w.reveal(&d.connections[0]);
        assert!(w.closed.is_empty());
    }
    #[test]
    fn cycle_close_and_reuse() {
        let mut w = Workspace::default();
        for i in [1, 4, 7, 4, 8] {
            w.open(i)
        }
        assert_eq!(w.tabs, [1, 4, 7, 8]);
        assert_eq!(w.start, 1);
        assert_eq!(w.cycle(Some(8), false), Some(1));
        assert_eq!(w.cycle(Some(1), true), Some(8));
        assert_eq!(w.close(0, Some(7)), Some(7));
        assert_eq!(w.close(1, Some(7)), Some(8));
        assert_eq!(w.close(1, Some(8)), Some(4));
        assert_eq!(w.close(0, Some(4)), None);
        assert_eq!(w.cycle(None, true), None);
    }
}

#[cfg(test)]
mod explicit_folders {
    use super::*;
    #[test]
    fn empty_nested_folders_persist_and_count_only_profiles() {
        let mut d: Catalogue = serde_json::from_str(r#"{"version":1,"connections":[]}"#).unwrap();
        d.add_folder("Sites/North".into()).unwrap();
        for invalid in [
            "sites/north",
            "SITES",
            "../bad",
            "alpha//beta",
            "/",
            "a/b/c/d/e/f/g/h/i",
        ] {
            assert!(d.add_folder(invalid.into()).is_err());
        }
        let mut w = Workspace::default();
        let d: Catalogue = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        w.rebuild(&d, &[], false);
        assert_eq!(w.rows.len(), 2);
        assert!(matches!(
            w.rows[1],
            Row::Folder {
                depth: 1,
                count: 0,
                ..
            }
        ));
        w.closed.insert("sites".into());
        w.rebuild(&d, &[], false);
        assert_eq!(w.rows.len(), 1);
        w.rebuild(&d, &[], true);
        assert!(w.rows.is_empty());
    }
}
