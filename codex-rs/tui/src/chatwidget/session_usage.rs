//! Local session analytics. Never send a prompt, retain message text, or spawn a helper.
use super::ChatWidget;
use crate::bottom_pane::{BottomPaneView, CancellationEvent};
use crate::render::renderable::Renderable;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Stylize},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
mod records;
use records::{Report, TABS, compact, hit, scan};
fn meter(p: Option<i64>) -> Span<'static> {
    let Some(p) = p else {
        return Span::raw("Context — ").dark_gray();
    };
    let p = p.clamp(0, 100);
    let filled = ((p + 5) / 10) as usize;
    Span::raw(format!(
        "Context {p}% {}{} ",
        "█".repeat(filled),
        "░".repeat(10 - filled)
    ))
    .fg(if p >= 90 {
        Color::Red
    } else if p >= 70 {
        Color::Yellow
    } else {
        Color::Cyan
    })
}
impl ChatWidget {
    pub(super) fn session_usage_footer(&self) -> Line<'static> {
        let t = self.status_line_total_usage();
        let mut spans = vec![
            meter(self.status_line_context_used_percent()),
            " F6 詳情 ".black().on_cyan(),
            format!(
                " ↑{} ↓{} ",
                compact(t.input_tokens),
                compact(t.output_tokens)
            )
            .green(),
            format!("Cache {} ", hit(t.input_tokens, t.cached_input_tokens)).cyan(),
        ];
        if let Some(micros) = self.status_line_thread_cost_micros() {
            spans.push(format!("≈${:.3} ", micros as f64 / 1e6).yellow());
        }
        if let Some(micros) = self.status_line_thread_credits_micros() {
            spans.push(format!("{:.2} cr ", micros as f64 / 1e6).yellow());
        }
        spans.push(self.status_model_display_name().dim());
        Line::from(spans)
    }
    fn usage_summary(&self) -> Vec<Line<'static>> {
        let t = self.status_line_total_usage();
        let ctx = self
            .token_info
            .as_ref()
            .map(|i| i.last_token_usage.tokens_in_context_window());
        let window = self.status_line_context_window_size();
        vec![
            self.session_usage_footer(),
            Line::from(format!(
                "Context  {} / {}    剩餘 {}",
                ctx.map(compact).unwrap_or("—".into()),
                window.map(compact).unwrap_or("—".into()),
                window
                    .zip(ctx)
                    .map(|(w, c)| compact((w - c).max(0)))
                    .unwrap_or("—".into())
            )),
            Line::from(format!(
                "輸入 {}   快取 {}   未快取 {}   輸出 {}   推理 {}",
                t.input_tokens,
                t.cached_input_tokens,
                t.non_cached_input(),
                t.output_tokens,
                t.reasoning_output_tokens
            )),
        ]
    }
    pub(super) fn refresh_usage_summary(&self) {
        if let Some(summary) = self.usage_summary_view.upgrade()
            && let Ok(mut lines) = summary.lock()
        {
            *lines = self.usage_summary();
        }
    }
    pub(super) fn show_session_usage(&mut self) {
        let current = self
            .thread_id()
            .map(|id| id.to_string())
            .unwrap_or_default();
        let home = self.local_settings.codex_home.to_path_buf();
        let summary = Arc::new(Mutex::new(self.usage_summary()));
        self.usage_summary_view = Arc::downgrade(&summary);
        let report = Arc::new(Mutex::new(None));
        let weak = Arc::downgrade(&report);
        let frames = self.frame_requester();
        tokio::spawn(async move {
            let mut cache = records::Cache::default();
            while weak.strong_count() > 0 {
                let path = home.clone();
                let id = current.clone();
                let Ok((updated, rows)) = tokio::task::spawn_blocking(move || {
                    let rows = scan(&path, &id, &mut cache);
                    (cache, rows)
                })
                .await
                else {
                    break;
                };
                cache = updated;
                let Some(shared) = weak.upgrade() else { break };
                if let Ok(mut data) = shared.lock() {
                    *data = Some(rows);
                }
                drop(shared);
                frames.schedule_frame();
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        });
        self.bottom_pane.show_view(Box::new(UsageView {
            summary,
            report,
            tab: 0,
            scroll: 0,
            done: false,
        }));
        self.request_redraw();
    }
}

struct UsageView {
    summary: Arc<Mutex<Vec<Line<'static>>>>,
    report: Arc<Mutex<Option<Report>>>,
    tab: usize,
    scroll: usize,
    done: bool,
}
impl BottomPaneView for UsageView {
    fn handle_key_event(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::F(6) | KeyCode::Char('q') => self.done = true,
            KeyCode::Up | KeyCode::Char('k') => {
                self.scroll = self.scroll.saturating_sub(1);
                return;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if let Ok(data) = self.report.lock()
                    && let Some(rows) = data.as_ref()
                {
                    self.scroll = (self.scroll + 1).min(rows[self.tab].len().saturating_sub(1));
                }
                return;
            }
            KeyCode::Left | KeyCode::BackTab => self.tab = (self.tab + 6) % 7,
            KeyCode::Right | KeyCode::Tab => self.tab = (self.tab + 1) % 7,
            KeyCode::Char(c @ '1'..='7') => self.tab = c as usize - '1' as usize,
            _ => return,
        }
        self.scroll = 0;
    }
    fn is_complete(&self) -> bool {
        self.done
    }
    fn prefer_esc_to_handle_key_event(&self) -> bool {
        true
    }
    fn on_ctrl_c(&mut self) -> CancellationEvent {
        self.done = true;
        CancellationEvent::Handled
    }
}
impl Renderable for UsageView {
    fn desired_height(&self, _width: u16) -> u16 {
        15
    }
    fn render(&self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let mut lines = vec![Line::from(
            " Session Usage   ·   本機分析    F6 / Esc 返回"
                .cyan()
                .bold(),
        )];
        lines.push(Line::from(
            TABS.iter()
                .enumerate()
                .map(|(i, t)| {
                    let label = format!(" {}{t} ", i + 1);
                    if self.tab == i {
                        label.black().on_cyan()
                    } else {
                        label.dim()
                    }
                })
                .collect::<Vec<_>>(),
        ));
        if self.tab == 0
            && let Ok(summary) = self.summary.lock()
        {
            lines.extend(summary.iter().cloned());
        }
        if let Ok(data) = self.report.lock()
            && let Some(pages) = data.as_ref()
        {
            let rows = &pages[self.tab];
            if rows.is_empty() {
                lines.push(Line::from("尚無可用的本機紀錄".dim()));
            }
            let first = self.scroll.min(rows.len().saturating_sub(1));
            let room = (area.height as usize).saturating_sub(lines.len() + 1);
            for row in rows.iter().skip(first).take(room) {
                lines.push(Line::from(
                    if row.starts_with('★') || row.starts_with("用量最高") {
                        row.clone().yellow()
                    } else {
                        Span::raw(row.clone())
                    },
                ));
            }
        } else {
            lines.push(Line::from("正在讀取本機用量…".dim()));
        }
        lines.push(Line::from(
            "← → 切換   ↑ ↓ 捲動   1–7 分頁   ·   紀錄每 3 秒更新".dim(),
        ));
        Paragraph::new(lines).render(area, buf);
    }
}
