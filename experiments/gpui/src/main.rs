#![windows_subsystem = "windows"]
#[path = "../../../src/event.rs"]
#[allow(dead_code)]
mod event;
#[path = "../../../src/local.rs"]
#[allow(dead_code)]
mod local;
use event::{summary, Result};
mod model;
#[cfg(test)]
mod tests;
use gpui::{
    div, prelude::*, px, rgb, size, uniform_list, App, Bounds, Context, FocusHandle, KeyDownEvent,
    Role, ScrollStrategy, UniformListScrollHandle, Window, WindowBounds, WindowOptions,
};
use model::{Packet, Read, Row, SOURCES};

#[derive(Default)]
struct State {
    source: usize,
    rows: Vec<Row>,
    visible: Vec<usize>,
    selected: usize,
    important: bool,
    light: bool,
    read: Option<Read>,
    pending: Option<usize>,
    status: String,
}
impl State {
    fn filter(&mut self) {
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.matches(self.important))
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
    }
    fn open(&mut self, i: usize) {
        if let Some(read) = &self.read {
            read.cancel();
            self.pending = Some(i);
            self.status = "Switching…".into();
            return;
        }
        self.source = i;
        self.rows.clear();
        if i == 0 {
            self.rows = model::demo();
            self.status = "Synthetic data".into()
        } else {
            self.read = Some(Read::start(SOURCES[i]));
            self.status = "Reading…   Esc to cancel".into()
        }
        self.filter();
    }
    fn drain(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(read) = &self.read else { return };
        for _ in 0..64 {
            match read.rx.try_recv() {
                Ok(Packet::Item(row)) => {
                    if self.pending.is_none() {
                        if row.matches(self.important) {
                            self.visible.push(self.rows.len())
                        }
                        self.rows.push(row)
                    }
                    continue;
                }
                Ok(Packet::End(msg)) => self.status = msg,
                Err(TryRecvError::Empty) => return,
                Err(_) => self.status = "Worker stopped • partial".into(),
            }
            self.read = None;
            if let Some(i) = self.pending.take() {
                self.open(i)
            }
            break;
        }
    }
    fn key(&mut self, k: &str) {
        match k {
            "1" => self.open(0),
            "2" => self.open(1),
            "3" => self.open(2),
            "t" => self.light = !self.light,
            "f" => {
                self.important = !self.important;
                self.filter()
            }
            "up" => self.selected = self.selected.saturating_sub(1),
            "down" => self.selected = (self.selected + 1).min(self.visible.len().saturating_sub(1)),
            "escape" => {
                self.pending = None;
                if let Some(r) = &self.read {
                    r.cancel()
                }
            }
            _ => {}
        }
    }
}
struct Viewer {
    state: State,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}
impl Viewer {
    fn action(&mut self, k: &str, cx: &mut Context<Self>) {
        self.state.key(k);
        if !self.state.visible.is_empty() {
            self.scroll
                .scroll_to_item(self.state.selected, ScrollStrategy::Center)
        }
        cx.notify()
    }
}
fn cell(s: &str, width: f32) -> impl IntoElement {
    div()
        .w(px(width))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(s.to_owned())
}
impl Render for Viewer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.state.drain();
        let s = &self.state;
        if s.read.is_some() {
            w.request_animation_frame()
        }
        let [bg, panel, ink, muted, accent, selection, line, error, warn] = if s.light {
            [
                0xf6f8fc, 0xffffff, 0x132235, 0x475d72, 0x006861, 0xd2eeef, 0xd2dce6, 0xaa213e,
                0x865200,
            ]
        } else {
            [
                0x0e1621, 0x151f2e, 0xe5edf6, 0xa0b4c9, 0x67e2d0, 0x193d48, 0x29384c, 0xff8894,
                0xffcd76,
            ]
        };
        let button = |key: &'static str, name: &'static str, on: bool| {
            div()
                .id(key)
                .focusable()
                .tab_stop(true)
                .focus(|style| style.bg(rgb(accent)).text_color(rgb(bg)))
                .role(Role::Button)
                .aria_label(name)
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .bg(rgb(if on { selection } else { panel }))
                .text_color(rgb(if on { accent } else { ink }))
                .hover(|v| v.bg(rgb(line)))
                .child(name)
                .on_click(cx.listener(move |v, _, _, cx| v.action(key, cx)))
        };
        let bar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .bg(rgb(panel))
            .child(button("1", "1  Demo", s.source == 0))
            .child(button("2", "2  Application", s.source == 1))
            .child(button("3", "3  System", s.source == 2))
            .child(div().flex_1())
            .child(button(
                "f",
                if s.important {
                    "F  Alerts only"
                } else {
                    "F  All levels"
                },
                s.important,
            ))
            .child(button(
                "t",
                if s.light { "T  Dark" } else { "T  Light" },
                false,
            ));
        let wide = w.viewport_size().width >= px(960.);
        let list = uniform_list(
            "events",
            s.visible.len(),
            cx.processor(move |v, range: std::ops::Range<usize>, _, cx| {
                let s = &v.state;
                range
                    .map(|i| {
                        let r = &s.rows[s.visible[i]];
                        let color = match r.level.as_str() {
                            "Error" | "Critical" => error,
                            "Warning" => warn,
                            _ => muted,
                        };
                        div()
                            .id(("row", i))
                            .role(Role::Row)
                            .aria_row_index(i + 1)
                            .when(i == s.selected, |d| d.aria_active_descendant())
                            .aria_selected(i == s.selected)
                            .aria_label(format!(
                                "{} {} {} {} Record {}{}",
                                r.level,
                                r.provider,
                                r.id,
                                r.time,
                                r.record,
                                if i == s.selected { " selected" } else { "" }
                            ))
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(30.))
                            .px_4()
                            .cursor_pointer()
                            .bg(rgb(if i == s.selected { selection } else { bg }))
                            .hover(|v| v.bg(rgb(line)))
                            .child(cell(r.time.get(11..19).unwrap_or("—"), 96.))
                            .child(div().text_color(rgb(color)).child(cell(&r.level, 110.)))
                            .child(cell(&r.id, 80.))
                            .child(
                                div()
                                    .when(wide, |d| d.w(px(240.)))
                                    .when(!wide, |d| d.flex_1())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(r.provider.clone()),
                            )
                            .when(wide, |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .mr_3()
                                        .truncate()
                                        .text_color(rgb(muted))
                                        .child(
                                            r.detail
                                                .lines()
                                                .next()
                                                .unwrap_or_default()
                                                .chars()
                                                .take(180)
                                                .collect::<String>(),
                                        ),
                                )
                            })
                            .child(cell(&r.record, 100.))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                w.focus(&v.focus, cx);
                                v.state.selected = i;
                                cx.notify()
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0();
        let detail = div()
            .id("details")
            .overflow_y_scroll()
            .h(px(145.))
            .bg(rgb(panel))
            .p_4();
        let detail = if let Some(&i) = s.visible.get(s.selected) {
            let r = &s.rows[i];
            detail
                .child(div().text_color(rgb(accent)).mb_2().child(format!(
                    "{}    /    Event {}    /    {}",
                    r.provider, r.id, r.time
                )))
                .child(r.detail.clone())
        } else {
            detail.child("No matching events")
        };
        div()
            .id("viewer")
            .role(Role::Application)
            .aria_label("Event Viewer")
            .on_key_down(cx.listener(
                |v, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "tab" if e.keystroke.modifiers.shift => w.focus_prev(cx),
                    "tab" => w.focus_next(cx),
                    key => {
                        if matches!(key, "up" | "down") {
                            w.focus(&v.focus, cx);
                        }
                        v.action(key, cx)
                    }
                },
            ))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(bg))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .text_color(rgb(ink))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .text_color(rgb(accent))
                    .child("EVENT VIEWER    /    LOCAL")
                    .child(format!("{} visible    ·    {}", s.visible.len(), s.status)),
            )
            .child(bar)
            .child(
                div()
                    .id("event-grid")
                    .role(Role::Grid)
                    .aria_label("Events")
                    .aria_row_count(s.visible.len() + 1)
                    .aria_column_count(if wide { 6 } else { 5 })
                    .track_focus(&self.focus)
                    .tab_stop(true)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("headings")
                            .role(Role::Row)
                            .aria_row_index(0)
                            .flex()
                            .px_4()
                            .py_2()
                            .text_color(rgb(muted))
                            .text_size(px(12.))
                            .child(header("TIME UTC", 0).w(px(96.)))
                            .child(header("LEVEL", 1).w(px(110.)))
                            .child(header("EVENT ID", 2).w(px(80.)))
                            .child(
                                header("PROVIDER", 3)
                                    .when(wide, |d| d.w(px(240.)))
                                    .when(!wide, |d| d.flex_1()),
                            )
                            .when(wide, |d| d.child(header("MESSAGE", 4).flex_1().mr_3()))
                            .child(header("RECORD", if wide { 5 } else { 4 }).w(px(100.))),
                    )
                    .child(list),
            )
            .child(detail)
    }
}
fn header(name: &'static str, index: usize) -> gpui::Stateful<gpui::Div> {
    div()
        .id(name)
        .role(Role::ColumnHeader)
        .aria_column_index(index)
        .aria_label(name)
        .child(name)
}
fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1040.), px(700.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(620.), px(410.))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Event Viewer • GPUI preview".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    let mut state = State::default();
                    state.open(0);
                    Viewer {
                        state,
                        focus,
                        scroll: Default::default(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
    });
}
