//! Zig 0.13+ style in-place tree progress display and OSC 9;4 terminal native progress bar.
//!
//! Renders a compact stage tree onto `stderr` using DEC synchronized output (`CSI ?2026 h/l`),
//! persists the final summary tree with total elapsed time on completion/error, and always resets
//! OSC 9;4 and restores the cursor.

use std::fmt::Write as _;
use std::io::{self, IsTerminal, Write as _};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use clap::ValueEnum;
use word_dsl::{CompileProgress, CompileStage};

const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const TICK_INTERVAL: Duration = Duration::from_millis(80);
const MAX_LINE_CHARS: usize = 78;

/// Controls terminal progress tree rendering on `stderr`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub(crate) enum ProgressMode {
    /// Enable automatically on interactive TTYs in human output mode.
    #[default]
    Auto,
    /// Always render the in-place tree and OSC 9;4 progress codes to `stderr`.
    Always,
    /// Never render progress output.
    Never,
}

#[derive(Clone, Debug)]
enum NodeState {
    Pending,
    Running { started_at: Instant, detail: String },
    Done { elapsed: Duration, detail: String },
    Failed { elapsed: Duration },
}

#[derive(Clone, Debug)]
struct ProgressNode {
    id: String,
    label: String,
    header_label: String,
    state: NodeState,
}

impl ProgressNode {
    fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        header_label: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            header_label: header_label.into(),
            state: NodeState::Pending,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct RenderOptions {
    styled: bool,
    osc: bool,
}

struct ProgressState {
    nodes: Vec<ProgressNode>,
    started_at: Instant,
    spinner_frame: usize,
    rendered_lines: usize,
    cursor_hidden: bool,
    stopped: bool,
    options: RenderOptions,
    frame_buffer: String,
}

impl ProgressState {
    fn new(nodes: Vec<ProgressNode>, options: RenderOptions) -> Self {
        Self {
            nodes,
            started_at: Instant::now(),
            spinner_frame: 0,
            rendered_lines: 0,
            cursor_hidden: false,
            stopped: false,
            options,
            frame_buffer: String::with_capacity(1024),
        }
    }

    fn find_node_mut(&mut self, id: &str) -> Option<&mut ProgressNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    fn completed_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|node| matches!(node.state, NodeState::Done { .. }))
            .count()
    }

    fn has_failure(&self) -> bool {
        self.nodes
            .iter()
            .any(|node| matches!(node.state, NodeState::Failed { .. }))
    }

    fn has_running(&self) -> bool {
        self.nodes
            .iter()
            .any(|node| matches!(node.state, NodeState::Running { .. }))
    }

    fn active_header_for(nodes: &[ProgressNode]) -> &str {
        if let Some(node) = nodes
            .iter()
            .find(|node| matches!(node.state, NodeState::Running { .. }))
        {
            return &node.header_label;
        }
        if let Some(node) = nodes
            .iter()
            .find(|node| matches!(node.state, NodeState::Failed { .. }))
        {
            return &node.header_label;
        }
        if let Some(node) = nodes
            .iter()
            .rev()
            .find(|node| matches!(node.state, NodeState::Done { .. }))
        {
            return &node.header_label;
        }
        nodes
            .first()
            .map_or("compile", |node| node.header_label.as_str())
    }

    fn render_to_stderr(&mut self) {
        if self.stopped || self.nodes.is_empty() {
            return;
        }
        let now = Instant::now();
        let completed = self.completed_count();
        let has_failure = self.has_failure();
        let active_header = Self::active_header_for(&self.nodes);
        self.frame_buffer.clear();
        let hide_cursor = !self.cursor_hidden;
        let line_count = ProgressRenderer::render_frame_into(
            &self.nodes,
            completed,
            has_failure,
            active_header,
            None,
            self.spinner_frame,
            self.rendered_lines,
            hide_cursor,
            false,
            self.options,
            now,
            &mut self.frame_buffer,
        );
        let mut stderr = io::stderr().lock();
        if stderr.write_all(self.frame_buffer.as_bytes()).is_ok() {
            let _ = stderr.flush();
            self.rendered_lines = line_count;
            self.cursor_hidden = true;
        }
    }

    fn finalize_and_reset_stderr(&mut self) {
        if self.rendered_lines == 0 && !self.cursor_hidden {
            return;
        }
        let now = Instant::now();
        let total_elapsed = now.saturating_duration_since(self.started_at);
        let completed = self.completed_count();
        let has_failure = self.has_failure();
        let active_header = Self::active_header_for(&self.nodes);
        self.frame_buffer.clear();
        ProgressRenderer::render_frame_into(
            &self.nodes,
            completed,
            has_failure,
            active_header,
            Some(total_elapsed),
            self.spinner_frame,
            self.rendered_lines,
            false,
            true,
            self.options,
            now,
            &mut self.frame_buffer,
        );
        let mut stderr = io::stderr().lock();
        let _ = stderr.write_all(self.frame_buffer.as_bytes());
        let _ = stderr.flush();
        self.rendered_lines = 0;
        self.cursor_hidden = false;
    }
}

struct ProgressShared {
    state: Mutex<ProgressState>,
    wake: Condvar,
}

struct ActiveProgress {
    shared: Arc<ProgressShared>,
    ticker: Option<JoinHandle<()>>,
}

impl ActiveProgress {
    fn start(nodes: Vec<ProgressNode>, options: RenderOptions) -> Self {
        let shared = Arc::new(ProgressShared {
            state: Mutex::new(ProgressState::new(nodes, options)),
            wake: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        let ticker = thread::Builder::new()
            .name("word-dsl-progress".to_owned())
            .spawn(move || Self::ticker_loop(worker_shared))
            .ok();
        Self { shared, ticker }
    }

    fn ticker_loop(shared: Arc<ProgressShared>) {
        let Ok(mut guard) = shared.state.lock() else {
            return;
        };
        while !guard.stopped {
            let result = shared.wake.wait_timeout(guard, TICK_INTERVAL);
            guard = match result {
                Ok((g, _)) => g,
                Err(poisoned) => poisoned.into_inner().0,
            };
            if guard.stopped {
                break;
            }
            if guard.has_running() {
                guard.spinner_frame = (guard.spinner_frame + 1) % SPINNER_FRAMES.len();
                guard.render_to_stderr();
            }
        }
    }

    fn shutdown(&mut self) {
        if let Ok(mut guard) = self.shared.state.lock() {
            guard.stopped = true;
            self.shared.wake.notify_all();
        }
        if let Some(handle) = self.ticker.take() {
            let _ = handle.join();
        }
        if let Ok(mut guard) = self.shared.state.lock() {
            guard.finalize_and_reset_stderr();
        }
    }
}

/// Live Zig-style tree progress guard that automatically erases itself on [`Self::finish`] or [`Drop`].
pub(crate) struct ProgressTree {
    active: Option<ActiveProgress>,
}

impl ProgressTree {
    /// Creates a progress tree for `word-dsl build` (with optional 7th `pdf` stage).
    pub(crate) fn for_build(
        mode: ProgressMode,
        styled: bool,
        human_output: bool,
        pdf_backend_label: Option<&str>,
    ) -> Self {
        let Some(options) = Self::resolve_options(mode, styled, human_output) else {
            return Self { active: None };
        };
        let mut nodes = vec![
            ProgressNode::new("modules", "modules", "modules"),
            ProgressNode::new("frontend", "frontend", "frontend"),
            ProgressNode::new("hir", "hir", "hir"),
            ProgressNode::new("mir", "mir", "mir"),
            ProgressNode::new("lir", "lir", "lir"),
            ProgressNode::new("emit", "emit", "emit"),
        ];
        if let Some(backend) = pdf_backend_label {
            nodes.push(ProgressNode::new("pdf", "pdf", format!("pdf ({backend})")));
        }
        Self {
            active: Some(ActiveProgress::start(nodes, options)),
        }
    }

    /// Creates a progress tree for `word-dsl check` (5 compiler stages, no emit).
    pub(crate) fn for_check(mode: ProgressMode, styled: bool, human_output: bool) -> Self {
        let Some(options) = Self::resolve_options(mode, styled, human_output) else {
            return Self { active: None };
        };
        let nodes = vec![
            ProgressNode::new("modules", "modules", "modules"),
            ProgressNode::new("frontend", "frontend", "frontend"),
            ProgressNode::new("hir", "hir", "hir"),
            ProgressNode::new("mir", "mir", "mir"),
            ProgressNode::new("lir", "lir", "lir"),
        ];
        Self {
            active: Some(ActiveProgress::start(nodes, options)),
        }
    }

    /// Creates a compact batch progress tree for formatting multiple files with `word-dsl fmt`.
    pub(crate) fn for_batch_fmt(mode: ProgressMode, styled: bool, file_labels: &[String]) -> Self {
        if file_labels.len() <= 1 {
            return Self { active: None };
        }
        let Some(options) = Self::resolve_options(mode, styled, true) else {
            return Self { active: None };
        };
        let nodes = file_labels
            .iter()
            .enumerate()
            .map(|(index, label)| ProgressNode::new(format!("fmt:{index}"), label.clone(), "fmt"))
            .collect();
        Self {
            active: Some(ActiveProgress::start(nodes, options)),
        }
    }

    fn resolve_options(
        mode: ProgressMode,
        styled: bool,
        human_output: bool,
    ) -> Option<RenderOptions> {
        let dumb_term = std::env::var("TERM").ok().as_deref() == Some("dumb");
        let enabled = match mode {
            ProgressMode::Never => false,
            ProgressMode::Always => true,
            ProgressMode::Auto => {
                human_output
                    && io::stderr().is_terminal()
                    && !dumb_term
                    && std::env::var_os("CI").is_none()
            }
        };
        if !enabled {
            return None;
        }
        let osc = (mode == ProgressMode::Always || !dumb_term)
            && std::env::var_os("WORD_DSL_NO_OSC").is_none();
        Some(RenderOptions { styled, osc })
    }

    /// Marks a custom stage (such as `"pdf"` or `"fmt:0"`) as actively running.
    pub(crate) fn start_stage(&mut self, id: &str, active_detail: &str) {
        let Some(active) = &self.active else {
            return;
        };
        if let Ok(mut guard) = active.shared.state.lock() {
            if let Some(node) = guard.find_node_mut(id) {
                node.state = NodeState::Running {
                    started_at: Instant::now(),
                    detail: active_detail.to_owned(),
                };
            }
            guard.render_to_stderr();
        }
    }

    /// Marks a custom stage as completed with its summary detail string.
    pub(crate) fn finish_stage(&mut self, id: &str, detail: &str) {
        let Some(active) = &self.active else {
            return;
        };
        if let Ok(mut guard) = active.shared.state.lock() {
            if let Some(node) = guard.find_node_mut(id) {
                let elapsed = match &node.state {
                    NodeState::Running { started_at, .. } => started_at.elapsed(),
                    _ => Duration::ZERO,
                };
                node.state = NodeState::Done {
                    elapsed,
                    detail: detail.to_owned(),
                };
            }
            guard.render_to_stderr();
        }
    }

    /// Marks a custom stage as failed.
    pub(crate) fn fail_stage(&mut self, id: &str) {
        let Some(active) = &self.active else {
            return;
        };
        if let Ok(mut guard) = active.shared.state.lock() {
            if let Some(node) = guard.find_node_mut(id) {
                let elapsed = match &node.state {
                    NodeState::Running { started_at, .. } => started_at.elapsed(),
                    _ => Duration::ZERO,
                };
                node.state = NodeState::Failed { elapsed };
            }
            guard.render_to_stderr();
        }
    }

    /// Stops the background ticker, erases the in-place tree, resets OSC 9;4, and restores the cursor.
    pub(crate) fn finish(mut self) {
        if let Some(mut active) = self.active.take() {
            active.shutdown();
        }
    }
}

impl CompileProgress for ProgressTree {
    fn stage_started(&mut self, stage: CompileStage) {
        self.start_stage(stage.name(), stage.active_hint());
    }

    fn stage_finished(&mut self, stage: CompileStage, detail: &str) {
        self.finish_stage(stage.name(), detail);
    }

    fn stage_failed(&mut self, stage: CompileStage) {
        self.fail_stage(stage.name());
    }
}

impl Drop for ProgressTree {
    fn drop(&mut self) {
        if let Some(mut active) = self.active.take() {
            active.shutdown();
        }
    }
}

/// Pure, allocation-reusing frame formatter for the Zig-style tree and OSC 9;4 sequences.
struct ProgressRenderer;

impl ProgressRenderer {
    #[allow(clippy::too_many_arguments)]
    fn render_frame_into(
        nodes: &[ProgressNode],
        completed: usize,
        has_failure: bool,
        active_header: &str,
        final_elapsed: Option<Duration>,
        spinner_frame: usize,
        previous_lines: usize,
        hide_cursor: bool,
        restore_cursor: bool,
        options: RenderOptions,
        now: Instant,
        out: &mut String,
    ) -> usize {
        let total = nodes.len();
        let pct = (completed * 100).checked_div(total).unwrap_or(0).min(100);

        // Begin DEC synchronized update to eliminate flicker.
        out.push_str("\x1b[?2026h");
        if hide_cursor {
            out.push_str("\x1b[?25l");
        }
        if previous_lines > 0 {
            let _ = write!(out, "\x1b[{previous_lines}A\r\x1b[J");
        } else {
            out.push_str("\r\x1b[J");
        }

        // Emit native terminal progress bar via OSC 9;4 (clear on final frame).
        if options.osc {
            if final_elapsed.is_some() {
                out.push_str("\x1b]9;4;0\x1b\\");
            } else {
                let osc_state = if has_failure { 2 } else { 1 };
                let _ = write!(out, "\x1b]9;4;{osc_state};{pct}\x1b\\");
            }
        }

        // Line 0: `[done/total] active_stage` (or `done in <elapsed>` / `failed in <elapsed>` when finalized)
        let badge = format!("[{completed}/{total}]");
        let header_suffix = match final_elapsed {
            Some(elapsed) if has_failure => {
                format!(
                    "failed in {} ({active_header})",
                    Self::format_elapsed(elapsed)
                )
            }
            Some(elapsed) => format!("done in {}", Self::format_elapsed(elapsed)),
            None => active_header.to_owned(),
        };
        let header_plain = Self::truncate(&format!("{badge} {header_suffix}"), MAX_LINE_CHARS);
        if options.styled {
            let rest = header_plain.strip_prefix(&badge).unwrap_or("");
            let badge_color = match final_elapsed {
                Some(_) if has_failure => "\x1b[1;31m",
                Some(_) => "\x1b[1;32m",
                None if has_failure => "\x1b[1;31m",
                None => "\x1b[1;36m",
            };
            let _ = writeln!(out, "{badge_color}{badge}\x1b[0m\x1b[1m{rest}\x1b[0m");
        } else {
            let _ = writeln!(out, "{header_plain}");
        }

        // Compact tree display: for large batch runs (> 12 rows), show a sliding window around active work.
        let label_width = nodes
            .iter()
            .map(|node| node.label.chars().count())
            .max()
            .unwrap_or(8)
            .clamp(9, 24);
        let spinner = SPINNER_FRAMES[spinner_frame % SPINNER_FRAMES.len()];

        let max_rows = 12usize;
        let visible_range = if total <= max_rows {
            0..total
        } else {
            let focus = nodes
                .iter()
                .position(|node| matches!(node.state, NodeState::Running { .. }))
                .unwrap_or_else(|| completed.min(total.saturating_sub(1)));
            let start = focus.saturating_sub(max_rows / 2).min(total - max_rows);
            start..(start + max_rows)
        };

        let mut lines_written = 1usize;
        for (offset, index) in visible_range.clone().enumerate() {
            let node = &nodes[index];
            let is_last = offset + 1 == visible_range.len();
            let branch = if is_last { "└─ " } else { "├─ " };
            let padded_label = Self::pad_right(&node.label, label_width);
            Self::write_node_line(
                branch,
                &padded_label,
                &node.state,
                spinner,
                options.styled,
                now,
                out,
            );
            lines_written += 1;
        }

        if restore_cursor {
            out.push_str("\x1b[?25h");
        }
        out.push_str("\x1b[?2026l");
        lines_written
    }

    fn write_node_line(
        branch: &str,
        padded_label: &str,
        state: &NodeState,
        spinner: &str,
        styled: bool,
        now: Instant,
        out: &mut String,
    ) {
        let prefix_len = 3 + padded_label.chars().count() + 1;
        let max_tail = MAX_LINE_CHARS.saturating_sub(prefix_len);

        match state {
            NodeState::Pending => {
                if styled {
                    let _ = writeln!(out, "\x1b[2m{branch}{padded_label} ·\x1b[0m");
                } else {
                    let _ = writeln!(out, "{branch}{padded_label} ·");
                }
            }
            NodeState::Running { started_at, detail } => {
                let elapsed = now.saturating_duration_since(*started_at);
                let tail_text = if elapsed >= Duration::from_millis(100) {
                    format!("{detail} {}", Self::format_running_elapsed(elapsed))
                } else {
                    detail.clone()
                };
                let tail_text = Self::truncate(&tail_text, max_tail.saturating_sub(2));
                if styled {
                    let _ = writeln!(
                        out,
                        "\x1b[2m{branch}\x1b[0m\x1b[1m{padded_label}\x1b[0m \x1b[36m{spinner}\x1b[0m {tail_text}"
                    );
                } else {
                    let _ = writeln!(out, "{branch}{padded_label} {spinner} {tail_text}");
                }
            }
            NodeState::Done { elapsed, detail } => {
                let dur = Self::format_elapsed(*elapsed);
                let dur_col = Self::pad_right(&dur, 6);
                let detail_part = if detail.is_empty() {
                    String::new()
                } else {
                    let max_detail = max_tail.saturating_sub(11);
                    let trimmed = Self::truncate(detail, max_detail);
                    format!(" ({trimmed})")
                };
                if styled {
                    let _ = writeln!(
                        out,
                        "\x1b[2m{branch}\x1b[0m{padded_label} \x1b[32m✓\x1b[0m {dur_col}\x1b[2m{detail_part}\x1b[0m"
                    );
                } else {
                    let _ = writeln!(out, "{branch}{padded_label} ✓ {dur_col}{detail_part}");
                }
            }
            NodeState::Failed { elapsed } => {
                let dur = Self::format_elapsed(*elapsed);
                if styled {
                    let _ = writeln!(
                        out,
                        "\x1b[2m{branch}\x1b[0m\x1b[1;31m{padded_label}\x1b[0m \x1b[31m✗ {dur}  failed\x1b[0m"
                    );
                } else {
                    let _ = writeln!(out, "{branch}{padded_label} ✗ {dur}  failed");
                }
            }
        }
    }

    fn format_running_elapsed(duration: Duration) -> String {
        let tenths_s = (duration.as_micros() + 50_000) / 100_000;
        format!("{}.{}s", tenths_s / 10, tenths_s % 10)
    }

    fn format_elapsed(duration: Duration) -> String {
        let micros = duration.as_micros();
        if micros < 10_000 {
            let tenths_ms = (micros + 50) / 100;
            format!("{}.{}ms", tenths_ms / 10, tenths_ms % 10)
        } else if micros < 1_000_000 {
            let ms = (micros + 500) / 1_000;
            format!("{ms}ms")
        } else {
            let tenths_s = (micros + 50_000) / 100_000;
            format!("{}.{}s", tenths_s / 10, tenths_s % 10)
        }
    }

    fn pad_right(text: &str, width: usize) -> String {
        let len = text.chars().count();
        if len >= width {
            text.to_owned()
        } else {
            let mut padded = String::with_capacity(text.len() + (width - len));
            padded.push_str(text);
            for _ in 0..(width - len) {
                padded.push(' ');
            }
            padded
        }
    }

    fn truncate(text: &str, max_chars: usize) -> String {
        if max_chars == 0 {
            return String::new();
        }
        let count = text.chars().count();
        if count <= max_chars {
            return text.to_owned();
        }
        if max_chars == 1 {
            return "…".to_owned();
        }
        let mut out: String = text.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_zig_tree_and_osc_9_4_progress_and_persists_final_summary() {
        let now = Instant::now();
        let mut nodes = vec![
            ProgressNode {
                id: "modules".to_owned(),
                label: "modules".to_owned(),
                header_label: "modules".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(400),
                    detail: "4 files".to_owned(),
                },
            },
            ProgressNode {
                id: "frontend".to_owned(),
                label: "frontend".to_owned(),
                header_label: "frontend".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(900),
                    detail: "eval + desugar".to_owned(),
                },
            },
            ProgressNode {
                id: "hir".to_owned(),
                label: "hir".to_owned(),
                header_label: "hir".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(500),
                    detail: "styles + symbols".to_owned(),
                },
            },
            ProgressNode {
                id: "mir".to_owned(),
                label: "mir".to_owned(),
                header_label: "mir".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(1_200),
                    detail: "layout + 3 images".to_owned(),
                },
            },
            ProgressNode {
                id: "lir".to_owned(),
                label: "lir".to_owned(),
                header_label: "lir".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(600),
                    detail: "26 OPC parts".to_owned(),
                },
            },
            ProgressNode {
                id: "emit".to_owned(),
                label: "emit".to_owned(),
                header_label: "emit".to_owned(),
                state: NodeState::Done {
                    elapsed: Duration::from_micros(1_800),
                    detail: "312 KiB".to_owned(),
                },
            },
            ProgressNode {
                id: "pdf".to_owned(),
                label: "pdf".to_owned(),
                header_label: "pdf (wps2pdf)".to_owned(),
                state: NodeState::Running {
                    started_at: now - Duration::from_millis(800),
                    detail: "updating fields & exporting...".to_owned(),
                },
            },
        ];

        let mut frame = String::new();
        let lines = ProgressRenderer::render_frame_into(
            &nodes,
            6,
            false,
            "pdf (wps2pdf)",
            None,
            0,
            0,
            true,
            false,
            RenderOptions {
                styled: false,
                osc: true,
            },
            now,
            &mut frame,
        );
        assert_eq!(lines, 8);
        assert!(frame.contains("\x1b[?2026h"));
        assert!(frame.contains("\x1b[?25l"));
        assert!(frame.contains("\x1b]9;4;1;85\x1b\\"));
        assert!(frame.contains("[6/7] pdf (wps2pdf)\n"));
        assert!(frame.contains("├─ modules   ✓ 0.4ms  (4 files)\n"));
        assert!(frame.contains("├─ frontend  ✓ 0.9ms  (eval + desugar)\n"));
        assert!(frame.contains("├─ hir       ✓ 0.5ms  (styles + symbols)\n"));
        assert!(frame.contains("├─ mir       ✓ 1.2ms  (layout + 3 images)\n"));
        assert!(frame.contains("├─ lir       ✓ 0.6ms  (26 OPC parts)\n"));
        assert!(frame.contains("├─ emit      ✓ 1.8ms  (312 KiB)\n"));
        assert!(frame.contains("└─ pdf       ⠋ updating fields & exporting... 0.8s\n"));
        assert!(frame.ends_with("\x1b[?2026l"));

        nodes[6].state = NodeState::Done {
            elapsed: Duration::from_millis(1_400),
            detail: "1.2 MiB".to_owned(),
        };
        let mut final_frame = String::new();
        ProgressRenderer::render_frame_into(
            &nodes,
            7,
            false,
            "pdf (wps2pdf)",
            Some(Duration::from_millis(1_405)),
            0,
            lines,
            false,
            true,
            RenderOptions {
                styled: false,
                osc: true,
            },
            now,
            &mut final_frame,
        );
        assert!(final_frame.contains("\x1b[8A\r\x1b[J"));
        assert!(final_frame.contains("\x1b]9;4;0\x1b\\"));
        assert!(final_frame.contains("[7/7] done in 1.4s\n"));
        assert!(final_frame.contains("└─ pdf       ✓ 1.4s   (1.2 MiB)\n"));
        assert!(final_frame.ends_with("\x1b[?25h\x1b[?2026l"));
    }
}
