use super::*;
use std::time::{Duration, Instant};
#[test]
fn controls() {
    let mut s = State::default();
    for key in ["1", "down", "t", "f"] {
        s.key(key)
    }
    assert!(s.light && s.important);
    assert_eq!((s.selected, s.visible.len()), (0, 250));
    for _ in 0..501 {
        s.key("down")
    }
    assert_eq!(s.selected, 249);
    s.key("up");
    assert_eq!(s.selected, 248);
}
#[test]
#[ignore = "reads local Windows logs"]
fn switch_source() {
    let mut s = State::default();
    s.key("2");
    s.key("1");
    finish(&mut s);
    assert_eq!(s.source, 0);
    assert_eq!(s.rows.len(), 500);
    assert!(s.rows.iter().all(|r| r.detail.starts_with("Synthetic")));
}
fn finish(s: &mut State) {
    let start = Instant::now();
    while s.read.is_some() {
        assert!(start.elapsed() < Duration::from_secs(35));
        s.drain();
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
#[ignore = "reads local Windows logs"]
fn oracle() {
    use std::os::windows::process::CommandExt;
    for i in [1, 2] {
        let mut s = State::default();
        s.open(i);
        finish(&mut s);
        assert_eq!(s.rows.len(), 500);
        let anchor = s.rows[0].record.parse::<u64>().unwrap();
        let cmd = format!(
            r#"$ErrorActionPreference='Stop'
 [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
 Get-WinEvent -LogName {} -FilterXPath '*[System[EventRecordID <= {}]]' -MaxEvents 500 | ForEach-Object {{ @($_.RecordId,$_.Id,$_.ProviderName,$_.Level,$_.TimeCreated.ToUniversalTime().ToString('o')) | ConvertTo-Json -Compress }}"#,
            SOURCES[i], anchor
        );
        let out = std::process::Command::new("pwsh.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .output()
            .unwrap();
        assert!(out.status.success());
        let data = String::from_utf8(out.stdout).unwrap();
        assert_eq!(data.lines().count(), 500);
        for (index, (r, line)) in s.rows.iter().zip(data.lines()).enumerate() {
            let a: serde_json::Value = serde_json::from_str(line).unwrap();
            assert!(
                r.record.parse::<u64>().unwrap() == a[0].as_u64().unwrap()
                    && r.id.parse::<u64>().unwrap() == a[1].as_u64().unwrap()
                    && a[2] == r.provider.as_str()
                    && model::LEVELS[a[3].as_u64().unwrap() as usize] == r.level.as_str()
                    && event::utc(&r.time).unwrap() == event::utc(a[4].as_str().unwrap()).unwrap(),
                "{} index {index}",
                SOURCES[i]
            );
        }
    }
}
