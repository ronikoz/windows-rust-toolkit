use super::*;
pub(super) unsafe fn action(h: HWND, id: i32) {
    if id == 16 {
        for i in 2..=7 {
            set(ctl(h, i), "")
        }
        return;
    }
    if id == 10 {
        if let Some(path) = pick(h, false) {
            set(ctl(h, 6), "");
            set(ctl(h, 7), "");
            set(ctl(h, 1), &path)
        }
        return;
    }
    if id == 17 {
        let local = STATE.with(|state| {
            let mut s = state.borrow_mut();
            s.local = !s.local;
            s.local
        });
        set(ctl(h, 17), if local { "Show UTC" } else { "Local time" });
        InvalidateRect(ctl(h, LIST), null(), 0);
        details(h);
        return;
    }
    let busy = STATE.with(|state| state.borrow().job.is_some());
    if busy {
        let paused = STATE.with(|state| {
            let mut s = state.borrow_mut();
            match id {
                12 if !s.live => s.more.store(true, Ordering::Release),
                13 => {
                    s.stop.store(true, Ordering::Release);
                    s.paused = false;
                    s.frozen = None;
                    s.notice = "Cancelling…".into()
                }
                15 if s.live => {
                    s.paused = !s.paused;
                    s.frozen = s.paused.then(|| s.rows.clone());
                }
                _ => s.notice = "Finish or cancel the current operation first".into(),
            }
            s.paused
        });
        if id == 15 || id == 13 {
            set(ctl(h, 15), if paused { "Resume" } else { "Pause" });
            refresh(h, true)
        }
        return;
    }
    if id == 11 || id == 14 {
        if id == 14 && (2..=7).any(|i| !field(h, i).is_empty()) {
            if MessageBoxW(h,wide("Live mode shows all future events in this log. Clear the current filters and start watching?").as_ptr(),wide("Start live view").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDYES{return}
            action(h, 16);
        }
        let q = Query {
            source: field(h, 1),
            id: field(h, 2),
            level: field(h, 3),
            provider: field(h, 4),
            term: field(h, 5),
            from: field(h, 6),
            to: field(h, 7),
            live: id == 14,
        };
        STATE.with(|state| {
            let mut s = state.borrow_mut();
            s.rows.clear();
            s.bytes = 0;
            s.dropped = 0;
            s.sort = None;
            s.live = q.live;
            s.paused = false;
            s.source = q.source.clone();
            s.notice = if q.live {
                "Starting future-only subscription".into()
            } else {
                "Reading history…".into()
            };
            launch(&mut s, move |t| t.run(q))
        });
        set(ctl(h, 15), "Pause");
        refresh(h, true);
        return;
    }
    if id != 18 && id != 19 {
        return;
    }
    let index = selected(h);
    let rows: Vec<_> = STATE.with(|s| {
        s.borrow()
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| id == 19 || index == *i)
            .map(|(_, v)| v.0.clone())
            .collect()
    });
    if rows.is_empty() {
        set(ctl(h, STATUS), "Select or load events first");
        return;
    }
    let Some(path) = pick(h, true) else { return };
    let warning=format!("Save {} loaded events to {}?\n\nYes includes messages and any available XML. No saves metadata only. Cancel writes nothing.\n\nEvent data may be sensitive. Avoid synced folders. Existing files cannot be replaced.",rows.len(),path);
    let choice = MessageBoxW(
        h,
        wide(&warning).as_ptr(),
        wide("Review export").as_ptr(),
        MB_YESNOCANCEL | MB_DEFBUTTON3 | MB_ICONWARNING,
    );
    if choice != IDYES && choice != IDNO {
        return;
    }
    STATE.with(|state| {
        let mut s = state.borrow_mut();
        s.notice = "Writing local snapshot…".into();
        launch(&mut s, move |t| {
            let mut file = export::Export::new(&path)?;
            let stop = || t.stopped().then_some("Export cancelled");
            for row in &rows {
                if let Some(reason) = stop() {
                    return Err(reason.into());
                }
                let mut v = (**row).clone();
                if choice == IDNO {
                    for key in ["xml", "message", "message_error"] {
                        v.as_object_mut().unwrap().remove(key);
                    }
                }
                v["schema"] = 1.into();
                v["scope"] = if id == 18 { "selected" } else { "loaded" }.into();
                file.row(&v)?;
            }
            file.finish(stop)?;
            Ok(format!("Saved {} rows • {}", rows.len(), path))
        });
    });
}
pub(super) unsafe fn tick(h: HWND) {
    let mut reset = false;
    let mut changed = false;
    let mut close = false;
    let mut channels = Vec::new();
    let mut status = None;
    STATE.with(|state| {
        let Ok(mut s) = state.try_borrow_mut() else {
            return;
        };
        if s.job.is_none() {
            return;
        }
        let initial = s.dropped;
        for _ in 0..128 {
            let Some(rx) = &s.job else { break };
            let msg = match rx.try_recv() {
                Ok(msg) => msg,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => Update::Done("Worker disconnected • incomplete".into()),
            };
            match msg {
                Update::Row(row, size) => {
                    push(&mut s, row, size);
                    changed = true
                }
                Update::Info(info) => s.notice = info,
                Update::Channels(names) => channels.extend(names),
                Update::Done(msg) => {
                    reset |= s.frozen.take().is_some();
                    s.notice = msg;
                    s.job = None;
                    s.paused = false;
                    changed = true;
                    close = s.closing;
                }
            }
        }
        reset |= s.dropped != initial;
        changed &= !s.paused;
        let label = if s.live {
            format!(
                "Live • {} • {} • {} retained • {} dropped • {}",
                s.source,
                if s.paused {
                    "paused"
                } else if s.job.is_some() {
                    "running"
                } else {
                    "stopped"
                },
                s.rows.len(),
                s.dropped,
                s.notice
            )
        } else {
            format!("{}   {}", s.source, s.notice)
        };
        status = Some(label);
    });
    for name in channels {
        SendMessageW(ctl(h, 1), CB_ADDSTRING, 0, wide(&name).as_ptr() as isize);
    }
    if let Some(label) = status {
        workspace::update_job(h);
        if text(ctl(h, STATUS)) != label {
            set(ctl(h, STATUS), &label)
        }
    }
    if changed {
        if reset {
            set(ctl(h, 15), "Pause");
        }
        refresh(h, reset)
    }
    if close {
        DestroyWindow(h);
    }
}
pub(super) unsafe fn sort(h: HWND, col: usize) {
    if col >= 6 {
        return;
    }
    let changed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.job.is_some() {
            return false;
        }
        let desc = s.sort == Some((col, false));
        s.sort = Some((col, desc));
        s.rows.make_contiguous().sort_by(|(a, _), (b, _)| {
            let cmp = if matches!(col, 1 | 2 | 4) {
                a[FIELDS[col]].as_u64().cmp(&b[FIELDS[col]].as_u64())
            } else {
                a[FIELDS[col]].as_str().cmp(&b[FIELDS[col]].as_str())
            };
            if desc {
                cmp.reverse()
            } else {
                cmp
            }
        });
        true
    });
    if changed {
        refresh(h, true)
    }
}
