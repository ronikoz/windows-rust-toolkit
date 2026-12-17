//! Navigate the displayed snapshot only. Never alter the query or export scope.
use super::*;
pub const LABELS: [&str; 3] = ["Critical", "Errors", "Warnings"];

pub fn bucket(row: &Value) -> Option<usize> {
    match row["level"].as_u64()? {
        n @ 1..=3 => Some(n as usize - 1),
        _ => None,
    }
}

fn same_event(r: &Value, row: &Value) -> bool {
    r["event_id"].is_u64()
        && r["provider"].as_str().is_some_and(|v| !v.trim().is_empty())
        && r["channel"].as_str().is_some_and(|v| !v.trim().is_empty())
        && ["channel", "provider", "event_id"]
            .iter()
            .all(|&k| r[k] == row[k])
}
pub fn occurrence_summary(rows: &Rows, r: &Value) -> String {
    if !same_event(r, r) {
        return "Matching rows in view: unavailable".into();
    }
    let count = rows.iter().filter(|(v, _)| same_event(r, v)).count();
    format!(
        "Matching rows in view: {count} of {} (same log, provider and ID, including selection)",
        rows.len()
    )
}
#[test]
fn count_scoped_to_view() {
    let a = serde_json::json!({"channel":"System","provider":"A","event_id":1});
    let mut b = a.clone();
    b["channel"] = "Application".into();
    let rows = Rows::from([
        (Arc::new(a.clone()), 0),
        (Arc::new(a.clone()), 0),
        (Arc::new(b), 0),
    ]);
    assert!(occurrence_summary(&rows, &a).contains("2 of 3"));
    assert!(occurrence_summary(&rows, &Value::Null).contains("unavailable"));
}
fn next(rows: &Rows, current: usize, command: i32) -> Option<usize> {
    let selected = rows.get(current).map(|r| &r.0);
    let start = if selected.is_some() { current + 1 } else { 0 };
    (start..rows.len()).chain(0..start).find(|&i| {
        let row = &rows[i].0;
        match command {
            26..=28 => bucket(row) == Some((command - 26) as usize),
            29 => i != current && selected.is_some_and(|r| same_event(r, row)),
            _ => false,
        }
    })
}

pub unsafe fn jump(h: HWND, command: i32) {
    let current = selected(h);
    let index = STATE.with(|s| {
        let s = s.borrow();
        next(s.frozen.as_ref().unwrap_or(&s.rows), current, command)
    });
    let Some(i) = index else {
        let note = match command {
            29 if current == usize::MAX => "Select an event first.",
            29 => "No other loaded event shares this channel, provider and event ID.",
            _ => "No events at this level in the displayed rows.",
        };
        set(ctl(h, STATUS), note);
        return;
    };
    let list = ctl(h, LIST);
    let mut item: LVITEMW = zeroed();
    item.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    SendMessageW(
        list,
        LVM_SETITEMSTATE,
        usize::MAX,
        &item as *const _ as isize,
    );
    item.state = item.stateMask;
    // The native list consumes this stack-owned item synchronously.
    SendMessageW(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    SendMessageW(list, LVM_ENSUREVISIBLE, i, 0);
    details(h);
    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(list);
}

#[test]
fn skips_unrelated_and_wraps() {
    let mut s = State::default();
    for (provider, level, id) in [("A", 2, 7), ("B", 2, 7), ("A", 4, 8), ("A", 3, 7)] {
        push(
            &mut s,
            serde_json::json!({"provider":provider,"level":level,"channel":"System","event_id":id}),
            1,
        );
    }
    assert_eq!(s.counts, [0, 2, 1]);
    assert_eq!(next(&s.rows, usize::MAX, 26), None);
    assert_eq!(next(&s.rows, usize::MAX, 27), Some(0));
    assert_eq!(next(&s.rows, 0, 27), Some(1));
    assert_eq!(next(&s.rows, 1, 27), Some(0));
    assert_eq!(next(&s.rows, 0, 29), Some(3));
    assert_eq!(next(&s.rows, 3, 29), Some(0));
    assert_eq!(next(&s.rows, 1, 29), None);
    assert_eq!(next(&s.rows, usize::MAX, 29), None);
}
#[test]
fn empty_or_missing_keys_do_not_create_false_repeats() {
    let mut s = State::default();
    assert_eq!(next(&s.rows, usize::MAX, 29), None);
    for _ in 0..2 {
        push(&mut s, serde_json::json!({"event_id":42,"level":null}), 1);
    }
    assert_eq!(s.counts, [0, 0, 0]);
    assert_eq!(next(&s.rows, 0, 29), None);
}
#[test]
fn identical_ids_in_other_channels_are_not_repeats() {
    let mut s = State::default();
    for channel in ["Application", "System"] {
        push(
            &mut s,
            serde_json::json!({"event_id":7,"channel":channel,"provider":"Example"}),
            1,
        );
    }
    assert_eq!(next(&s.rows, 0, 29), None);
}
#[test]
fn aging_updates_counts() {
    let mut s = State {
        live: true,
        ..State::default()
    };
    for level in [1, 2, 3, 4] {
        push(&mut s, serde_json::json!({"level":level}), 16 * 1024 * 1024);
    }
    assert_eq!(s.counts, [0, 0, 1]);
}
