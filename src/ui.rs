//! Menubar item + popover window. Everything testable lives in the library; this is glue.
use std::ops::RangeInclusive;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use copilot_meter::chart::{self, ChartData};
use copilot_meter::config::Config;
use copilot_meter::github::GithubApi;
use copilot_meter::refresh::{ApiError, RefreshError, refresh};
use copilot_meter::status::{Status, status};
use copilot_meter::store::{DayTotal, Snapshot, Store, default_db_path};
use copilot_meter::token;
use copilot_meter::usage::ModelUsage;
use copilot_meter::view::{
    Freshness, ModelShare, Projection, Tab, header, menubar_text, model_shares, period, project,
    tab_chart,
};
use eframe::egui::{self, Color32};
use egui_plot::{AxisHints, GridMark, Line, Plot, PlotPoints, Points};
use time::{Date, Duration as TimeDuration, OffsetDateTime, UtcOffset};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The menubar ring is redrawn only when it moves by at least 1/RING_STEPS.
const RING_STEPS: f64 = 48.0;
const POLL_EVERY: Duration = Duration::from_secs(300);
const WINDOW: egui::Vec2 = egui::vec2(420.0, 580.0);

const BLUE: Color32 = Color32::from_rgb(10, 132, 255);
const GREEN: Color32 = Color32::from_rgb(48, 209, 88);
const RED: Color32 = Color32::from_rgb(255, 69, 58);

// ---------------------------------------------------------------------------------------------
// State shared between the poller thread and the UI.

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Loading,
    Fresh,
    Stale,
    Unauthorized,
}

struct Shared {
    kind: Kind,
    days: Vec<DayTotal>,
    snapshots: Vec<Snapshot>,
    /// Per-model credits for each tab's period, indexed by [`tab_index`].
    models: [Vec<ModelUsage>; 3],
    last_ok: Option<OffsetDateTime>,
    error: Option<String>,
}

enum Cmd {
    Refresh,
}

// ---------------------------------------------------------------------------------------------
// Poller thread: the only place that does I/O.

fn spawn_poller(
    ctx: egui::Context,
    shared: Arc<Mutex<Shared>>,
    commands: mpsc::Receiver<Cmd>,
    db_path: std::path::PathBuf,
) {
    std::thread::spawn(move || {
        let store = match Store::open(&db_path) {
            Ok(store) => store,
            Err(e) => {
                fail(&shared, Kind::Stale, format!("cannot open database: {e}"));
                ctx.request_repaint();
                return;
            }
        };
        // Show cached numbers straight away, marked stale until the first poll succeeds.
        publish(&store, &shared, Kind::Stale, None, None);
        ctx.request_repaint();

        let mut api: Option<GithubApi> = None;
        loop {
            if api.is_none() {
                match token::load() {
                    Err(_) => needs_token(&shared, "No GitHub token stored yet."),
                    Ok(t) => match GithubApi::connect(t) {
                        Ok(a) => api = Some(a),
                        Err(ApiError::Unauthorized) => {
                            needs_token(&shared, "GitHub rejected the stored token.")
                        }
                        Err(ApiError::Transient(m)) => fail(&shared, Kind::Stale, m),
                    },
                }
            }
            if let Some(a) = &api {
                let now = OffsetDateTime::now_utc();
                match refresh(&store, a, now) {
                    Ok(_) => publish(&store, &shared, Kind::Fresh, Some(now), None),
                    Err(RefreshError::Api(ApiError::Unauthorized)) => {
                        api = None;
                        needs_token(&shared, "GitHub rejected the stored token.");
                    }
                    Err(RefreshError::Api(ApiError::Transient(m))) => {
                        publish(&store, &shared, Kind::Stale, None, Some(m))
                    }
                    Err(RefreshError::Store(e)) => {
                        publish(&store, &shared, Kind::Stale, None, Some(e.to_string()))
                    }
                }
            }
            ctx.request_repaint();

            match commands.recv_timeout(POLL_EVERY) {
                Ok(Cmd::Refresh) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

/// Copy the current month's stored data into the shared state.
fn publish(
    store: &Store,
    shared: &Mutex<Shared>,
    kind: Kind,
    ok_at: Option<OffsetDateTime>,
    error: Option<String>,
) {
    let now = OffsetDateTime::now_utc();
    let days = store
        .days_in_month(now.year(), now.month())
        .unwrap_or_default();
    let snapshots = store
        .snapshots_between(
            now.date().midnight().assume_utc(),
            now.date().midnight().assume_utc() + TimeDuration::days(1),
        )
        .unwrap_or_default();
    let models = [Tab::Today, Tab::Week, Tab::Month].map(|tab| {
        let (from, to) = period(tab, now.date());
        store.models_between(from, to).unwrap_or_default()
    });
    let mut s = shared.lock().unwrap();
    // Nothing stored and nothing fetched: there is nothing to call stale.
    s.kind = if kind == Kind::Stale && days.is_empty() {
        Kind::Loading
    } else {
        kind
    };
    s.days = days;
    s.snapshots = snapshots;
    s.models = models;
    if ok_at.is_some() {
        s.last_ok = ok_at;
    }
    s.error = error;
}

fn needs_token(shared: &Mutex<Shared>, why: &str) {
    let mut s = shared.lock().unwrap();
    s.kind = Kind::Unauthorized;
    s.error = Some(why.to_string());
}

fn fail(shared: &Mutex<Shared>, kind: Kind, message: String) {
    let mut s = shared.lock().unwrap();
    s.kind = if s.days.is_empty() {
        Kind::Loading
    } else {
        kind
    };
    s.error = Some(message);
}

// ---------------------------------------------------------------------------------------------
// Derived numbers.

struct Summary {
    used: f64,
    pace_now: f64,
    status: Status,
}

fn summarise(allowance: f64, days: &[DayTotal], now: OffsetDateTime) -> Summary {
    let used: f64 = days.iter().map(|d| d.credits).sum();
    let days_in_month = f64::from(now.month().length(now.year()));
    let elapsed = f64::from(now.day() - 1)
        + (now - now.date().midnight().assume_utc()).as_seconds_f64() / 86_400.0;
    let pace_now = allowance / days_in_month * elapsed;
    Summary {
        used,
        pace_now,
        status: status(allowance, used, pace_now),
    }
}

// ---------------------------------------------------------------------------------------------
// The egui app.

struct App {
    tray: TrayIcon,
    shared: Arc<Mutex<Shared>>,
    commands: Sender<Cmd>,
    tray_click: Arc<Mutex<Option<Rect>>>,
    allowance: f64,
    local_offset: UtcOffset,

    visible: bool,
    was_focused: bool,
    hidden_at: Option<Instant>,
    tab: Tab,
    last_title: String,
    last_ring_step: u32,
    token_input: String,
    token_message: Option<String>,
}

impl App {
    fn hide(&mut self, ctx: &egui::Context) {
        self.visible = false;
        self.hidden_at = Some(Instant::now());
        self.was_focused = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    fn show_below(&mut self, ctx: &egui::Context, rect: Rect) {
        let ppp = ctx.pixels_per_point();
        let icon_centre_x = (rect.position.x + f64::from(rect.size.width) / 2.0) as f32 / ppp;
        let below = (rect.position.y + f64::from(rect.size.height)) as f32 / ppp + 4.0;
        let mut x = icon_centre_x - WINDOW.x / 2.0;
        if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
            x = x.clamp(8.0, (screen.x - WINDOW.x - 8.0).max(8.0));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, below)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.visible = true;
    }

    fn freshness(&self, now: OffsetDateTime) -> (Freshness, Summary, Kind) {
        let s = self.shared.lock().unwrap();
        let days = this_month(&s.days, now);
        let summary = summarise(self.allowance, &days, now);
        let freshness = match s.kind {
            Kind::Loading => Freshness::Loading,
            Kind::Unauthorized => Freshness::Unauthorized,
            Kind::Fresh => Freshness::Fresh(summary.status),
            Kind::Stale => Freshness::Stale(summary.status),
        };
        (freshness, summary, s.kind)
    }
}

fn this_month(days: &[DayTotal], now: OffsetDateTime) -> Vec<DayTotal> {
    days.iter()
        .filter(|d| d.date.year() == now.year() && d.date.month() == now.month())
        .copied()
        .collect()
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // transparent, so our rounded panel is the only thing visible
    }

    // Runs even while the window is hidden; woken by request_repaint() from other threads.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = OffsetDateTime::now_utc();

        let (freshness, summary, _) = self.freshness(now);
        let step = ((summary.used / self.allowance).clamp(0.0, 1.0) * RING_STEPS).round() as u32;
        if step != self.last_ring_step {
            let _ = self
                .tray
                .set_icon_templated(Some(ring(f64::from(step) / RING_STEPS)));
            self.last_ring_step = step;
        }
        let title = menubar_text(self.allowance, &freshness);
        if title != self.last_title {
            self.tray.set_title(Some(&title));
            self.last_title = title;
        }

        let click = self.tray_click.lock().unwrap().take();
        if let Some(rect) = click {
            // The click that dismissed the window (by taking focus away) must not reopen it.
            let just_dismissed = self
                .hidden_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
            if self.visible {
                self.hide(ctx);
            } else if !just_dismissed {
                self.show_below(ctx, rect);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = OffsetDateTime::now_utc();

        // Hide on Esc, on the close button, or when focus moves elsewhere.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide(&ctx);
            return;
        }
        if self.was_focused && !focused {
            self.hide(&ctx);
            return;
        }
        self.was_focused = focused;
        ctx.request_repaint_after(Duration::from_secs(30)); // keep "updated … ago" fresh

        let (freshness, summary, kind) = self.freshness(now);
        let (days, snapshots, models, last_ok, error) = {
            let s = self.shared.lock().unwrap();
            (
                this_month(&s.days, now),
                s.snapshots.clone(),
                s.models[tab_index(self.tab)].clone(),
                s.last_ok,
                s.error.clone(),
            )
        };
        let shares = model_shares(&models, 3);

        let frame = egui::Frame::NONE
            .fill(ui.visuals().panel_fill)
            .stroke(ui.visuals().window_stroke)
            .corner_radius(12.0)
            .inner_margin(14.0);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.horizontal(|ui| {
                segmented_tabs(ui, &mut self.tab);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("↻").frame(false))
                        .on_hover_text("Refresh now")
                        .clicked()
                    {
                        let _ = self.commands.send(Cmd::Refresh);
                    }
                });
            });
            ui.add_space(10.0);

            if kind == Kind::Unauthorized {
                self.token_form(ui, error.as_deref());
                return;
            }

            hero(ui, self.allowance, &summary);
            ui.add_space(12.0);

            let head = header(self.tab, now);
            ui.label(egui::RichText::new(head.title).size(15.0).strong());
            ui.label(egui::RichText::new(head.subline).size(12.0).weak());
            ui.add_space(6.0);

            let projection = (self.tab == Tab::Month)
                .then(|| project(summary.used, now))
                .flatten();
            let data = tab_chart(self.tab, now, self.allowance, &days, &snapshots);
            let models_height = if shares.is_empty() {
                0.0
            } else {
                26.0 + 20.0 * shares.len() as f32
            };
            let plot_height = (ui.available_height() - 58.0 - models_height).max(120.0);
            plot(
                ui,
                self.tab,
                now,
                self.local_offset,
                &data,
                projection.as_ref(),
                plot_height,
            );
            ui.add_space(8.0);
            model_bars(ui, &shares);
            self.footer(
                ui,
                &freshness,
                &summary,
                projection.as_ref(),
                last_ok,
                error.as_deref(),
                now,
            );
        });
    }
}

impl App {
    fn token_form(&mut self, ui: &mut egui::Ui, why: Option<&str>) {
        ui.add_space(20.0);
        ui.heading("GitHub token needed");
        if let Some(why) = why {
            ui.label(why);
        }
        ui.label("Create a fine-grained token with Account → Plan: read-only, then paste it here.");
        ui.add_space(8.0);
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.token_input)
                .password(true)
                .desired_width(f32::INFINITY)
                .hint_text("github_pat_…"),
        );
        let submit = ui.button("Save token").clicked()
            || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if submit {
            match token::save(&self.token_input) {
                Ok(_) => {
                    self.token_input.clear();
                    self.token_message = None;
                    let _ = self.commands.send(Cmd::Refresh);
                }
                Err(e) => self.token_message = Some(e),
            }
        }
        if let Some(message) = &self.token_message {
            ui.colored_label(RED, message);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn footer(
        &self,
        ui: &mut egui::Ui,
        freshness: &Freshness,
        summary: &Summary,
        projection: Option<&Projection>,
        last_ok: Option<OffsetDateTime>,
        error: Option<&str>,
        now: OffsetDateTime,
    ) {
        let text = ui.visuals().text_color();
        ui.columns(3, |cols| {
            stat(&mut cols[0], "USED", &thousands(summary.used), text);
            stat(&mut cols[1], "PLAN NOW", &thousands(summary.pace_now), BLUE);
            match projection {
                Some(p) => {
                    let colour = if p.end_total > self.allowance {
                        RED
                    } else {
                        GREEN
                    };
                    stat(
                        &mut cols[2],
                        "ON TRACK FOR",
                        &format!("~{}", thousands(p.end_total)),
                        colour,
                    );
                }
                None => stat(&mut cols[2], "ALLOWANCE", &thousands(self.allowance), text),
            }
        });
        ui.add_space(4.0);
        let ago = last_ok.map_or("not yet".to_string(), |t| ago(now - t));
        match freshness {
            Freshness::Stale(_) | Freshness::Loading => {
                let why = error.map(|e| format!(" ({e})")).unwrap_or_default();
                ui.colored_label(RED, format!("⚠ stale, updated {ago}{why}"));
            }
            _ => {
                ui.label(
                    egui::RichText::new(format!("updated {ago}"))
                        .size(11.0)
                        .weak(),
                );
            }
        }
    }
}

fn tab_index(tab: Tab) -> usize {
    match tab {
        Tab::Today => 0,
        Tab::Week => 1,
        Tab::Month => 2,
    }
}

/// Per-model usage as a compact list of share bars.
fn model_bars(ui: &mut egui::Ui, shares: &[ModelShare]) {
    if shares.is_empty() {
        return;
    }
    const PALETTE: [Color32; 3] = [
        Color32::from_rgb(191, 90, 242),
        Color32::from_rgb(255, 159, 10),
        Color32::from_rgb(100, 210, 255),
    ];
    ui.label(egui::RichText::new("MODELS").size(10.0).weak());
    ui.add_space(2.0);
    for (i, row) in shares.iter().enumerate() {
        let colour = if row.name == "Other" {
            Color32::from_rgb(140, 140, 150)
        } else {
            PALETTE[i % PALETTE.len()]
        };
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let name_width = 130.0;
        let pct_width = 40.0;
        let bar = egui::Rect::from_min_max(
            rect.min + egui::vec2(name_width, 6.0),
            egui::pos2(rect.max.x - pct_width, rect.max.y - 6.0),
        );
        painter.rect_filled(bar, 3.0, ui.visuals().extreme_bg_color);
        let fill = egui::Rect::from_min_size(
            bar.min,
            egui::vec2((bar.width() * row.share as f32).max(3.0), bar.height()),
        );
        painter.rect_filled(fill, 3.0, colour);
        painter.text(
            egui::pos2(rect.min.x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &row.name,
            egui::FontId::proportional(12.0),
            ui.visuals().text_color(),
        );
        painter.text(
            egui::pos2(rect.max.x, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0}%", row.share * 100.0),
            egui::FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
    }
    ui.add_space(8.0);
}

/// Small caps label over a value.
fn stat(ui: &mut egui::Ui, label: &str, value: &str, colour: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(egui::RichText::new(label).size(10.0).weak());
        ui.label(egui::RichText::new(value).size(15.0).strong().color(colour));
    });
}

/// Large "remaining" number with a status chip.
fn hero(ui: &mut egui::Ui, allowance: f64, summary: &Summary) {
    let remaining = summary.status.remaining.round() + 0.0;
    ui.horizontal(|ui| {
        let colour = if summary.status.over_allowance {
            RED
        } else {
            ui.visuals().strong_text_color()
        };
        ui.label(
            egui::RichText::new(thousands(remaining))
                .size(38.0)
                .strong()
                .color(colour),
        );
        ui.label(egui::RichText::new("credits left").size(14.0).weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let gap = summary.used - summary.pace_now;
            let (text, colour) = if summary.status.over_allowance {
                ("Over allowance".to_string(), RED)
            } else if summary.status.over_pace {
                (format!("▲ {} over plan", thousands(gap)), RED)
            } else {
                (format!("✓ {} under plan", thousands(-gap)), GREEN)
            };
            egui::Frame::NONE
                .fill(colour.gamma_multiply(0.18))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::symmetric(9, 3))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(text).size(12.0).strong().color(colour));
                });
        });
    });
    ui.label(
        egui::RichText::new(format!("of {} this month", thousands(allowance)))
            .size(12.0)
            .weak(),
    );
}

/// iOS-style segmented control.
fn segmented_tabs(ui: &mut egui::Ui, tab: &mut Tab) {
    let tabs = [
        (Tab::Today, "Today"),
        (Tab::Week, "Week"),
        (Tab::Month, "Month"),
    ];
    let (width, height) = (66.0, 26.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width * 3.0 + 4.0, height + 4.0),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 9.0, ui.visuals().extreme_bg_color);
    for (i, (value, name)) in tabs.into_iter().enumerate() {
        let cell = egui::Rect::from_min_size(
            rect.min + egui::vec2(2.0 + width * i as f32, 2.0),
            egui::vec2(width, height),
        );
        let response = ui.interact(cell, ui.scope_id().with(i), egui::Sense::click());
        if response.clicked() {
            *tab = value;
        }
        let selected = *tab == value;
        let t = ui.ctx().animate_bool_with_time(response.id, selected, 0.12);
        if t > 0.0 {
            ui.painter().rect_filled(
                cell,
                7.0,
                ui.visuals().widgets.inactive.bg_fill.gamma_multiply(t),
            );
        }
        let colour = if selected {
            ui.visuals().strong_text_color()
        } else if response.hovered() {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            name,
            egui::FontId::proportional(13.0),
            colour,
        );
    }
}

/// `6684.4` -> `6,684`.
fn thousands(value: f64) -> String {
    let n = value.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn ago(d: TimeDuration) -> String {
    let secs = d.whole_seconds().max(0);
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        _ => format!("{} h ago", secs / 3600),
    }
}

// ---------------------------------------------------------------------------------------------
// Plot.

fn points(samples: &[chart::Sample]) -> PlotPoints<'static> {
    PlotPoints::from(samples.iter().map(|s| [s.x, s.y]).collect::<Vec<_>>())
}

fn axis_k(value: f64) -> String {
    if value >= 1000.0 {
        let k = value / 1000.0;
        if (k - k.round()).abs() < 1e-9 {
            format!("{}k", k.round())
        } else {
            format!("{k:.1}k")
        }
    } else {
        format!("{value:.0}")
    }
}

fn plot(
    ui: &mut egui::Ui,
    tab: Tab,
    now: OffsetDateTime,
    offset: UtcOffset,
    data: &ChartData,
    projection: Option<&Projection>,
    height: f32,
) {
    let month_start = Date::from_calendar_date(now.year(), now.month(), 1).unwrap();
    let offset_hours = f64::from(offset.whole_seconds()) / 3600.0;
    let days_in_month = f64::from(now.month().length(now.year()));
    let day_start = f64::from(now.day() - 1);

    // Vertical grid lines, one per label, so the grid carries no clutter of its own.
    let spacer = move |input: egui_plot::GridInput| -> Vec<GridMark> {
        let (lo, hi) = input.bounds;
        let marks = |values: Vec<f64>, step_size: f64| -> Vec<GridMark> {
            values
                .into_iter()
                .filter(|v| *v >= lo - 1e-9 && *v <= hi + 1e-9)
                .map(|value| GridMark { value, step_size })
                .collect()
        };
        match tab {
            // Every 6 local hours: 00:00, 06:00, 12:00, 18:00.
            Tab::Today => marks(
                (-1..=5)
                    .map(|n| day_start + (f64::from(n) * 6.0 - offset_hours) / 24.0)
                    .collect(),
                1.0,
            ),
            Tab::Week => marks((0..=days_in_month as i64).map(|d| d as f64).collect(), 1.0),
            Tab::Month => marks(
                [1, 5, 10, 15, 20, 25, 30]
                    .iter()
                    .map(|d| f64::from(*d) - 1.0)
                    .collect(),
                // Labels sit five days apart; a smaller step makes egui_plot fade them out.
                5.0,
            ),
        }
    };
    let formatter = move |mark: GridMark, _: &RangeInclusive<f64>| match tab {
        Tab::Today => {
            let hour = ((mark.value - day_start) * 24.0 + offset_hours).rem_euclid(24.0);
            format!("{:02}:00", hour.round() as i64 % 24)
        }
        Tab::Week => {
            let date = month_start + TimeDuration::days(mark.value.round() as i64);
            format!("{} {}", &date.weekday().to_string()[..3], date.day())
        }
        Tab::Month => format!("{}", mark.value.round() as i64 + 1),
    };

    let weak = ui.visuals().weak_text_color();
    let x_axis = AxisHints::new_x()
        .formatter(formatter)
        .label_spacing(10.0..=30.0)
        .tick_label_color(weak)
        .tick_label_font(egui::FontId::proportional(11.0));
    let y_axis = AxisHints::new_y()
        .formatter(|mark, _| axis_k(mark.value))
        .label_spacing(10.0..=30.0)
        .tick_label_color(weak)
        .tick_label_font(egui::FontId::proportional(11.0));

    let grid = ui.visuals().text_color().gamma_multiply(0.12);
    let end = data.usage.last().and_then(|s| s.points.last()).copied();

    Plot::new(("usage", tab as u8))
        .height(height)
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .include_y(0.0)
        .grid_color(grid)
        .grid_spacing(40.0..=400.0)
        .x_grid_spacer(spacer)
        .custom_x_axes(vec![x_axis])
        .custom_y_axes(vec![y_axis])
        .label_formatter(|pos| match pos {
            egui_plot::HoverPosition::NearDataPoint {
                plot_name,
                position,
                ..
            } => Some(format!("{plot_name}  {}", thousands(position.y))),
            egui_plot::HoverPosition::Elsewhere { .. } => None,
        })
        .show(ui, |plot_ui| {
            plot_ui.line(Line::new("Plan", points(&data.pace)).color(BLUE).width(2.0));
            if let Some(p) = projection {
                plot_ui.line(
                    Line::new("On track", points(&p.line))
                        .color(Color32::from_rgb(150, 150, 160))
                        .width(1.8)
                        .style(egui_plot::LineStyle::dashed_dense()),
                );
            }
            for seg in &data.usage {
                let colour = if seg.over { RED } else { GREEN };
                plot_ui.line(
                    Line::new("Used", points(&seg.points))
                        .color(colour)
                        .width(2.5)
                        .fill(0.0)
                        .fill_alpha(0.14),
                );
            }
            if let Some(end) = end {
                let over = data.usage.last().is_some_and(|s| s.over);
                plot_ui.points(
                    Points::new("Now", vec![[end.x, end.y]])
                        .radius(4.5)
                        .filled(true)
                        .color(if over { RED } else { GREEN }),
                );
            }
        });
}

/// Menubar ring icon (36px drawn at 2x, so 18pt tall and sharp on Retina).
fn ring(fraction: f64) -> tray_icon::Icon {
    tray_icon::Icon::from_rgba_with_scale(copilot_meter::icon::ring_icon(fraction, 36), 36, 36, 2.0)
        .expect("ring icon is valid RGBA")
}

// ---------------------------------------------------------------------------------------------
// Startup.

pub fn run() -> Result<(), String> {
    // Must happen before any thread is spawned: the local offset can't be read safely afterwards.
    let local_offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);

    let db_path = default_db_path().map_err(|e| e.to_string())?;
    let dir = db_path.parent().expect("db path has a parent");
    let config = Config::load_or_create(dir).map_err(|e| e.to_string())?;

    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW)
            .with_visible(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_has_shadow(true)
            .with_resizable(false)
            .with_always_on_top(),
        ..Default::default()
    };
    options.event_loop_builder = Some(Box::new(|builder| {
        // Menubar-only: no Dock icon, no Cmd-Tab entry.
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }));

    eframe::run_native(
        "copilot-meter",
        options,
        Box::new(move |cc| {
            // Built inside the running event loop, on the main thread (macOS requirement).
            let refresh_item = MenuItem::new("Refresh now", true, None);
            let quit_item = MenuItem::new("Quit", true, None);
            let menu = Menu::new();
            menu.append_items(&[&refresh_item, &quit_item])
                .map_err(|e| e.to_string())?;
            let (refresh_id, quit_id) = (refresh_item.id().clone(), quit_item.id().clone());

            let tray = TrayIconBuilder::new()
                .with_icon_templated(ring(0.0))
                .with_title("?")
                .with_tooltip("Copilot credits")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(|e| e.to_string())?;

            let shared = Arc::new(Mutex::new(Shared {
                kind: Kind::Loading,
                days: Vec::new(),
                snapshots: Vec::new(),
                models: Default::default(),
                last_ok: None,
                error: None,
            }));
            let (tx, rx) = mpsc::channel();

            let tray_click = Arc::new(Mutex::new(None));
            let (click, ctx) = (tray_click.clone(), cc.egui_ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    rect,
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    *click.lock().unwrap() = Some(rect);
                    ctx.request_repaint();
                }
            }));

            let refresh_tx = tx.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                if event.id == quit_id {
                    std::process::exit(0);
                } else if event.id == refresh_id {
                    let _ = refresh_tx.send(Cmd::Refresh);
                }
            })));

            spawn_poller(cc.egui_ctx.clone(), shared.clone(), rx, db_path);

            Ok(Box::new(App {
                tray,
                shared,
                commands: tx,
                tray_click,
                allowance: config.monthly_allowance_credits,
                local_offset,
                visible: false,
                was_focused: false,
                hidden_at: None,
                tab: Tab::Month,
                last_title: "?".into(),
                last_ring_step: 0,
                token_input: String::new(),
                token_message: None,
            }))
        }),
    )
    .map_err(|e| e.to_string())
}
