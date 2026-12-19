use std::process::Command;
#[test]
fn rejects_bad_counts_before_collecting() {
    for args in [
        vec!["0"],
        vec!["301"],
        vec!["1", "2"],
        vec!["-1"],
        vec!["bad"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_resource-snapshot"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}
#[test]
fn one_pass_has_no_rates_or_unverified_parents() {
    let mut s = resource_snapshot::Sampler::default();
    let snap = s.snapshot().unwrap();
    assert!(snap["disk_read_bytes_per_sec"].is_null());
    assert!(snap["disk_write_bytes_per_sec"].is_null());
    let rows = snap["processes"].as_array().unwrap();
    assert!(!rows.is_empty());
    let mut times = std::collections::HashMap::new();
    for row in rows {
        let pid = row["pid"].as_u64().unwrap();
        let t = row["created_filetime"]
            .as_str()
            .map(|v| v.parse::<u64>().unwrap());
        assert!(times.insert(pid, t).is_none());
        for field in ["cpu_percent", "read_bytes_per_sec", "write_bytes_per_sec"] {
            assert!(row[field].is_null());
        }
        if let Some(name) = row["name"].as_str() {
            assert!(!name.contains(['/', char::from(92)]));
        }
    }
    for row in rows {
        if let Some(p) = row["parent_pid"].as_u64() {
            let pid = row["pid"].as_u64().unwrap();
            assert!(times[&p].unwrap() < times[&pid].unwrap());
        }
    }
    assert!(times[&u64::from(std::process::id())].is_some());
}
