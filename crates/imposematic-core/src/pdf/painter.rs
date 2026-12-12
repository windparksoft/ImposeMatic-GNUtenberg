// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::fmt::Write as _;

use lopdf::ObjectId;

use super::font::{self, FONT_COUNT, FontSet};
use super::inks::MarkColor;
use crate::geometry::{Affine, Point, Rect};

pub(crate) const MARK_SPACE: &str = "CSMark";

pub(crate) fn num(value: f64) -> String {
    if !value.is_finite() || value.abs() < 0.00005 {
        return "0".to_string();
    }
    let mut text = format!("{value:.4}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" { "0".to_string() } else { text }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextAlign {
    Left,
    Center,
}

pub(crate) struct Painter {
    ops: String,
    path: String,
    pub(crate) forms: Vec<ObjectId>,
    pub(crate) mark: MarkColor,
    pub(crate) uses_mark_space: bool,
    pub(crate) fonts: [bool; FONT_COUNT],
}

impl Default for Painter {
    fn default() -> Self {
        Painter::new(MarkColor::Process([false, false, false, true]))
    }
}

impl Painter {
    pub(crate) fn new(mark: MarkColor) -> Self {
        Painter {
            ops: String::new(),
            path: String::new(),
            forms: Vec::new(),
            mark,
            uses_mark_space: false,
            fonts: [false; FONT_COUNT],
        }
    }

    pub(crate) fn content(&self) -> Vec<u8> {
        self.ops.as_bytes().to_vec()
    }

    pub(crate) fn uses_font(&self) -> bool {
        self.fonts.contains(&true)
    }

    fn line(&mut self, text: &str) {
        self.ops.push_str(text);
        self.ops.push('\n');
    }

    pub(crate) fn save(&mut self) {
        self.line("q");
    }

    pub(crate) fn restore(&mut self) {
        self.line("Q");
    }

    pub(crate) fn concat(&mut self, t: &Affine) {
        let text = format!(
            "{} {} {} {} {} {} cm",
            num(t.a),
            num(t.b),
            num(t.c),
            num(t.d),
            num(t.e),
            num(t.f)
        );
        self.line(&text);
    }

    pub(crate) fn translate(&mut self, x: f64, y: f64) {
        if x != 0.0 || y != 0.0 {
            self.concat(&Affine::translate(x, y));
        }
    }

    pub(crate) fn clip(&mut self, rect: &Rect) {
        let text = format!(
            "{} {} {} {} re W n",
            num(rect.x),
            num(rect.y),
            num(rect.width),
            num(rect.height)
        );
        self.line(&text);
    }

    pub(crate) fn set_line_width(&mut self, width: f64) {
        let text = format!("{} w", num(width));
        self.line(&text);
    }

    pub(crate) fn set_line_dash(&mut self, phase: f64, lengths: &[f64]) {
        let parts: Vec<String> = lengths.iter().map(|&v| num(v)).collect();
        let text = format!("[{}] {} d", parts.join(" "), num(phase));
        self.line(&text);
    }

    fn mark_color(&mut self, tint: f64, stroke: bool) -> String {
        if self.mark.needs_space() {
            self.uses_mark_space = true;
        }
        self.mark.operator(tint, stroke, MARK_SPACE)
    }

    pub(crate) fn draw_form(&mut self, id: ObjectId) {
        let index = match self.forms.iter().position(|&f| f == id) {
            Some(index) => index,
            None => {
                self.forms.push(id);
                self.forms.len() - 1
            }
        };
        let text = format!("/P{} Do", index + 1);
        self.line(&text);
    }

    pub(crate) fn move_to(&mut self, p: Point) {
        let _ = writeln!(self.path, "{} {} m", num(p.x), num(p.y));
    }

    pub(crate) fn line_to(&mut self, p: Point) {
        let _ = writeln!(self.path, "{} {} l", num(p.x), num(p.y));
    }

    pub(crate) fn stroke(&mut self) {
        if self.path.is_empty() {
            return;
        }
        let path = std::mem::take(&mut self.path);
        let color = self.mark_color(1.0, true);
        self.line("q");
        self.line(&color);
        self.ops.push_str(&path);
        self.line("S");
        self.line("Q");
    }

    pub(crate) fn fill(&mut self, rect: &Rect, tint: f64) {
        let color = self.mark_color(tint, false);
        let text = format!(
            "q\n{color}\n{} {} {} {} re f\nQ",
            num(rect.x),
            num(rect.y),
            num(rect.width),
            num(rect.height)
        );
        self.line(&text);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_text(
        &mut self,
        fonts: &mut FontSet,
        text: &str,
        x: f64,
        y: f64,
        font_size: f64,
        align: TextAlign,
        tint: f64,
        rotated: bool,
    ) {
        if text.is_empty() {
            return;
        }
        let layout = fonts.layout(text, font_size);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Center => x - layout.width / 2.0,
        };
        let mut matrix = Affine::translate(draw_x, y);
        if rotated {
            let center = Point::new(
                draw_x + layout.width / 2.0,
                y + font::cap_height() * font_size / 2.0,
            );
            matrix = matrix
                .then(&Affine::translate(-center.x, -center.y))
                .then(&Affine::rotate(std::f64::consts::PI))
                .then(&Affine::translate(center.x, center.y));
        }
        let color = self.mark_color(tint, false);
        let mut out = format!(
            "q\n{color}\nBT\n{} {} {} {} {} {} Tm\n",
            num(matrix.a),
            num(matrix.b),
            num(matrix.c),
            num(matrix.d),
            num(matrix.e),
            num(matrix.f),
        );
        for run in &layout.runs {
            self.fonts[run.font] = true;
            let _ = writeln!(out, "/F{} {} Tf", run.font + 1, num(font_size));
            let _ = writeln!(out, "{} Tj", run.hex());
        }
        out.push_str("ET\nQ");
        self.line(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(num(0.0), "0");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(2.0), "2");
        assert_eq!(num(-12.34567), "-12.3457");
        assert_eq!(num(841.889764), "841.8898");
    }

    #[test]
    fn strokes_wrap_color_in_own_state() {
        let mut p = Painter::default();
        p.move_to(Point::new(0.0, 0.0));
        p.line_to(Point::new(1.0, 0.0));
        p.stroke();
        assert_eq!(
            String::from_utf8(p.content()).unwrap(),
            "q\n0 0 0 1 K\n0 0 m\n1 0 l\nS\nQ\n"
        );
        assert!(!p.uses_mark_space);
        p.stroke();
        assert!(p.content().ends_with(b"Q\n"));

        let mut p = Painter::new(MarkColor::Registration);
        p.fill(&Rect::new(0.0, 0.0, 2.0, 1.0), 0.7);
        assert_eq!(
            String::from_utf8(p.content()).unwrap(),
            "q\n/CSMark cs 0.7 scn\n0 0 2 1 re f\nQ\n"
        );
        assert!(p.uses_mark_space);
    }

    #[test]
    fn text_runs_per_font() {
        let mut fonts = FontSet::default();
        let mut p = Painter::default();
        p.draw_text(
            &mut fonts,
            "表面 1",
            10.0,
            20.0,
            6.0,
            TextAlign::Left,
            0.6,
            false,
        );
        let content = String::from_utf8(p.content()).unwrap();
        assert!(content.starts_with("q\n0 0 0 0.6 k\nBT\n1 0 0 1 10 20 Tm\n/F2 6 Tf\n<"));
        assert!(content.contains("/F1 6 Tf\n<"));
        assert_eq!(p.fonts, [true, true]);
    }
}
