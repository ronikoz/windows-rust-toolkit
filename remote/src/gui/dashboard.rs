use super::*;
use std::time::{Duration, Instant};

// Avoid synchronous graphics buffer reallocations while the sidebar or splitter moves.
// The native painter covers transient geometry. Re-enter D2D on a later stable paint.
struct Geometry {
    size: (i32, i32),
    changed: Option<Instant>,
}
impl Geometry {
    fn stable(&mut self, size: (i32, i32), now: Instant) -> bool {
        if self.size != size {
            self.size = size;
            self.changed = Some(now);
        }
        self.changed
            .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(120))
    }
}
thread_local! {
    static PANES: std::cell::RefCell<[Option<Geometry>; 2]> = const { std::cell::RefCell::new([None, None]) };
}

#[cfg(test)]
#[test]
fn resizing_defers_gpu_until_geometry_settles() {
    let start = Instant::now();
    let mut pane = Geometry {
        size: (800, 600),
        changed: None,
    };
    assert!(pane.stable((800, 600), start));
    assert!(!pane.stable((900, 600), start));
    assert!(!pane.stable((900, 640), start + Duration::from_millis(100)));
    assert!(!pane.stable((900, 640), start + Duration::from_millis(120)));
    assert!(pane.stable((900, 640), start + Duration::from_millis(220)));
}

// Read the selected profile only when the app is available. A stale control
// caption must never cover a login, a live terminal or a previous failure.
pub(super) unsafe fn idle(
    h: HWND,
    d: &DRAWITEMSTRUCT,
    width: i32,
    height: i32,
    native: Option<&Painter>,
) -> bool {
    let secondary = d.CtlID as i32 == SECOND;
    if native.is_none()
        && !PANES.with(|panes| {
            let size = (width, height);
            panes.borrow_mut()[usize::from(secondary)]
                .get_or_insert(Geometry {
                    size,
                    changed: None,
                })
                .stable(size, Instant::now())
        })
    {
        return false;
    }
    let desc = text(d.hwndItem);
    let mut demo = None;
    with_app(|app| {
        if app.page != Page::View {
            return;
        }
        let Some(i) = (if secondary {
            app.secondary
        } else {
            app.selected
        }) else {
            return;
        };
        #[cfg(feature = "embedded")]
        if app.pool.active.contains_key(&i) || app.pool.ended.contains_key(&i) {
            return;
        }
        let Some(e) = app.data.connections.get(i) else {
            return;
        };
        let expected = format!(
            "{} | {} | {} | {} | {} | {}",
            kind(e),
            e.name,
            e.folder,
            e.endpoint(),
            if e.production {
                "Production"
            } else {
                "Standard"
            },
            if app.advanced { "Advanced" } else { "Easy" }
        );
        if desc == expected {
            demo = Some(app.demo);
        }
    });
    let Some(demo) = demo else { return false };
    let fields = desc.split(" | ").collect::<Vec<_>>();
    let &[protocol, name, folder, endpoint, environment, mode] = fields.as_slice() else {
        return false;
    };
    let ssh = protocol == "SSH";
    let prod = environment == "Production";
    let advanced = mode == "Advanced";
    let tint = protocol_color(ssh);
    let dpi = GetDpiForWindow(h).max(1) as i32;
    let px = |n: i32| {
        if native.is_some() {
            n
        } else {
            (n * dpi + 48) / 96
        }
    };
    let r = |x, y, w, b| [px(x), px(y), px(x + w) - px(x), px(y + b) - px(y)];
    let w = width * 96 / dpi;
    let b = height * 96 / dpi;
    let bottom = b - if advanced { 49 } else { 8 };
    if w < 216 || bottom < 326 {
        return false;
    }
    let compact = w < 400;
    let pad = if compact { 12 } else { 24 };
    let span = (w - 2 * pad).min(680);
    let x = (w - span) / 2;
    let roomy = bottom >= 420;
    let row = if roomy { 48 } else { 36 };
    let tile = if roomy { 84 } else { 64 };
    let y = 74 + (bottom - 74 - tile - 3 * row - 48) / 2;
    let hint = if secondary {
        "F6 to activate this pane"
    } else if demo {
        "Demo profile · View only"
    } else if !cfg!(feature = "embedded") {
        "Open in the external client"
    } else if prod {
        "Verify host before login"
    } else if advanced && span >= 340 {
        "Ctrl+E to edit   ·   Ctrl+\\ to toggle split view"
    } else {
        "Select Connect to sign in"
    };
    let focus = d.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS;
    let draw = |mut c: Surface<'_>| {
        c.fill(r(0, 0, w, b), BG);
        let badge = if compact { 64 } else { 126 };
        c.text(
            r(0, 0, w - badge - 10, 36),
            name,
            px(if compact { 18 } else { 23 }),
            true,
            WHITE,
            false,
        );
        c.rounded(r(w - badge, 5, badge, 26), px(6), FIELD);
        c.text(
            r(w - badge, 5, badge, 26),
            if compact { "Idle" } else { "Disconnected" },
            px(13),
            true,
            MUTED,
            true,
        );
        c.text(
            r(0, 37, w, 24),
            &format!("{protocol}   /   {folder}"),
            px(13),
            false,
            tint,
            false,
        );

        c.rounded(
            r(0, 74, w, bottom - 74),
            px(12),
            if focus { ACCENT } else { FIELD },
        );
        c.rounded(r(1, 75, w - 2, bottom - 76), px(11), GRAPHITE);
        c.text(
            r(x, y, span, 32),
            if ssh {
                "Secure Shell"
            } else {
                "Remote Desktop"
            },
            px(if compact { 18 } else { 22 }),
            true,
            WHITE,
            false,
        );
        let top = y + 44;
        c.rounded(r(x, top, span, tile), px(8), PANEL);
        c.fill(r(x, top + 10, 3, tile - 20), tint);
        let inset = if span >= 320 { 66 } else { 12 };
        if inset > 12 {
            let icon = r(x + 12, top + (tile - 42) / 2, 42, 42);
            c.rounded(icon, px(9), BG);
            c.icon(
                icon,
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                px(22),
                tint,
            );
        }
        let mid = top + tile / 2;
        c.text(
            r(x + inset, mid - 23, span - inset - 10, 18),
            "DESTINATION",
            px(11),
            true,
            tint,
            false,
        );
        c.text(
            r(x + inset, mid - 5, span - inset - 10, 29),
            if endpoint.is_empty() {
                "Unavailable"
            } else {
                endpoint
            },
            px(if compact { 15 } else { 19 }),
            true,
            WHITE,
            false,
        );
        let start = top + tile + 4;
        let key = if span < 300 { 74 } else { 116 };
        for (i, (label, value, color)) in [
            (
                if span < 300 { "Scope" } else { "Environment" },
                environment,
                if prod { GOLD } else { WHITE },
            ),
            (
                "Verify",
                if ssh {
                    "SHA256 host key"
                } else {
                    "Certificate + NLA"
                },
                WHITE,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let line = start + i as i32 * row;
            c.text(r(x, line, key, row), label, px(13), false, MUTED, false);
            c.text(
                r(x + key, line, span - key, row),
                value,
                px(if compact { 13 } else { 14 }),
                true,
                color,
                false,
            );
            c.fill(r(x, line + row - 1, span, 1), FIELD);
        }
        c.text(
            r(x, start + 2 * row, span, row),
            hint,
            px(if compact { 13 } else { 14 }),
            true,
            if prod { GOLD } else { SEAFOAM },
            false,
        );
        if advanced {
            c.text(
                r(0, bottom, w, 42),
                if ssh {
                    "Password login · Forwarding off"
                } else {
                    "Clipboard and device sharing off"
                },
                px(if compact { 12 } else { 14 }),
                false,
                MUTED,
                false,
            );
        }
    };
    if let Some(p) = native {
        draw(Surface::Native(p));
        true
    } else {
        crate::gpu_ui::render(d.hwndItem, d.hDC, |c| draw(Surface::Gpu(c)))
    }
}

// Painter scales logical units internally. Canvas consumes device pixels.
enum Surface<'a> {
    Native(&'a Painter),
    Gpu(&'a mut crate::gpu_ui::Canvas),
}

impl Surface<'_> {
    unsafe fn fill(&mut self, bounds: [i32; 4], color: u32) {
        match self {
            Self::Native(p) => {
                let [x, y, w, h] = bounds;
                rect(p.dc, p.r(x, y, w, h), color);
            }
            Self::Gpu(c) => c.fill(bounds, color),
        }
    }
    unsafe fn rounded(&mut self, bounds: [i32; 4], radius: i32, color: u32) {
        match self {
            Self::Native(p) => p.pill(bounds, radius, color),
            Self::Gpu(c) => c.rounded(bounds, radius, color),
        }
    }
    unsafe fn icon(&mut self, bounds: [i32; 4], glyph: &str, size: i32, color: u32) {
        match self {
            Self::Native(p) => p.icon(bounds, glyph, size, color),
            Self::Gpu(c) => c.icon(bounds, glyph, size, color),
        }
    }
    unsafe fn text(
        &mut self,
        bounds: [i32; 4],
        value: &str,
        size: i32,
        bold: bool,
        color: u32,
        center: bool,
    ) {
        match self {
            Self::Native(p) => {
                let font = Face::new(p.h, "Segoe UI", size, if bold { 600 } else { 400 });
                p.write(
                    bounds,
                    value,
                    font.0,
                    color,
                    if center { DT_CENTER } else { 0 },
                );
            }
            Self::Gpu(c) => c.text(bounds, value, size, bold, color, center),
        }
    }
}
