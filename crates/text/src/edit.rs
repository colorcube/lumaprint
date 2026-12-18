//! Editing a text box: caret and selection geometry taken from the print layout (so the caret
//! sits exactly between the printed letters), and the editing operations on the text: insert,
//! delete, caret motion by character, word, line and text, word selection.
//!
//! Positions are byte offsets into the text, always on a character boundary. Lengths are in
//! millimeters relative to the top-left corner of the box.

use cosmic_text::Wrap;

use crate::{PT_PER_MM, TextStyle, engine, extent, layout, paragraph_offset};

/// A rectangle in millimeters relative to the top-left corner of the text box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// One laid-out line (a paragraph or a wrapped part of it).
#[derive(Debug, Clone)]
struct VisualLine {
    start: usize,
    end: usize,
    /// More of the same paragraph follows on the next line.
    wrapped: bool,
    /// The next line starts exactly at `end`, so a caret at `end` shows there.
    continues: bool,
    top: f32,
    height: f32,
    /// Caret positions: (byte offset, x), sorted by offset.
    edges: Vec<(usize, f32)>,
    x_start: f32,
    x_end: f32,
}

impl VisualLine {
    fn x_at(&self, index: usize) -> f32 {
        if index <= self.start {
            return self.x_start;
        }
        if index >= self.end {
            return self.x_end;
        }
        self.edges
            .iter()
            .find(|(i, _)| *i >= index)
            .map_or(self.x_end, |(_, x)| *x)
    }
}

/// Caret and selection geometry of a text box, from the same layout as the print.
#[derive(Debug, Clone)]
pub struct TextGeometry {
    lines: Vec<VisualLine>,
}

/// Lays out `text` like [`crate::rasterize`] does and returns its caret geometry.
#[must_use]
pub fn geometry(text: &str, style: &TextStyle, size_mm: (f32, f32)) -> TextGeometry {
    let width_pt = size_mm.0 * PT_PER_MM;
    let mut e = engine();
    let buffer = layout(&mut e.fonts, text, style, width_pt, Wrap::WordOrGlyph);
    let (content_h, _) = extent(&buffer, style);
    let offset_y = (size_mm.1 * PT_PER_MM - content_h).max(0.0) * style.vertical.factor() as f32;
    let empty_x = width_pt * style.horizontal.factor() as f32;

    let mut para_starts = vec![0];
    para_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let para_end = |start: usize| text[start..].find('\n').map_or(text.len(), |i| start + i);

    let mut lines: Vec<VisualLine> = Vec::new();
    for run in buffer.layout_runs() {
        let base = para_starts.get(run.line_i).copied().unwrap_or(text.len());
        let p_end = para_end(base);
        let mut edges = Vec::new();
        for g in run.glyphs {
            let (gs, ge) = (base + g.start, base + g.end);
            let cluster = text.get(gs..ge).unwrap_or_default();
            let n = cluster.chars().count().max(1) as f32;
            for (k, (i, _)) in cluster.char_indices().enumerate() {
                edges.push((gs + i, g.x + g.w * k as f32 / n));
            }
            edges.push((ge, g.x + g.w));
        }
        edges.sort_by_key(|(i, _)| *i);
        edges.dedup_by_key(|(i, _)| *i);
        let (start, end, x_start, x_end) = match (edges.first(), edges.last()) {
            (Some(&(s, xs)), Some(&(e, xe))) => (s, e, xs, xe),
            _ => (base, base, empty_x, empty_x),
        };
        let to_mm = |pt: f32| pt / PT_PER_MM;
        lines.push(VisualLine {
            start,
            end,
            wrapped: end < p_end,
            continues: false,
            top: to_mm(run.line_top + paragraph_offset(style, run.line_i) + offset_y),
            height: to_mm(run.line_height),
            edges: edges.into_iter().map(|(i, x)| (i, to_mm(x))).collect(),
            x_start: to_mm(x_start),
            x_end: to_mm(x_end),
        });
    }
    if lines.is_empty() {
        let h = style.size_pt * style.line_spacing / PT_PER_MM;
        lines.push(VisualLine {
            start: 0,
            end: 0,
            wrapped: false,
            continues: false,
            top: offset_y / PT_PER_MM,
            height: h,
            edges: Vec::new(),
            x_start: empty_x / PT_PER_MM,
            x_end: empty_x / PT_PER_MM,
        });
    }
    let next_starts: Vec<Option<usize>> = lines
        .iter()
        .skip(1)
        .map(|l| Some(l.start))
        .chain([None])
        .collect();
    for (l, next) in lines.iter_mut().zip(next_starts) {
        l.continues = l.wrapped && next == Some(l.end);
    }
    TextGeometry { lines }
}

impl TextGeometry {
    /// Index of the line showing the caret at `index`: at a wrap the caret belongs to the start
    /// of the next line, at the end of a paragraph to its last line.
    fn line_of(&self, index: usize) -> usize {
        if let Some(i) = self
            .lines
            .iter()
            .position(|l| l.start <= index && index < l.end)
        {
            return i;
        }
        self.lines
            .iter()
            .rposition(|l| l.start <= index)
            .unwrap_or(0)
    }

    fn line(&self, i: usize) -> Option<&VisualLine> {
        self.lines.get(i)
    }

    /// Caret at `index` as a zero-width rectangle (x, top, line height).
    #[must_use]
    pub fn caret(&self, index: usize) -> BoxRect {
        match self.line(self.line_of(index)) {
            Some(l) => BoxRect {
                x: l.x_at(index),
                y: l.top,
                w: 0.0,
                h: l.height,
            },
            None => BoxRect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 1.0,
            },
        }
    }

    /// Text position nearest to the point (`x`, `y`) in millimeters.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> usize {
        let li = self
            .lines
            .iter()
            .position(|l| y < l.top + l.height)
            .unwrap_or(self.lines.len().saturating_sub(1));
        let Some(l) = self.line(li) else {
            return 0;
        };
        let mut best = (l.start, (x - l.x_start).abs());
        let candidates = l
            .edges
            .iter()
            .copied()
            .chain(std::iter::once((l.end, l.x_end)));
        for (i, ex) in candidates {
            // At a wrap, the line end is the next line's start: stay on this line.
            if l.continues && i >= l.end {
                continue;
            }
            let d = (x - ex).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        best.0
    }

    /// Rectangles covering the selection `start..end`, one per line.
    #[must_use]
    pub fn selection(&self, start: usize, end: usize) -> Vec<BoxRect> {
        let (a, b) = (start.min(end), start.max(end));
        if a == b {
            return Vec::new();
        }
        let mut rects = Vec::new();
        for l in &self.lines {
            if b < l.start || a > l.end {
                continue;
            }
            let x0 = l.x_at(a.max(l.start));
            // The selected line break of a paragraph shows as a small extra width.
            let newline = b > l.end && !l.wrapped;
            let x1 = if b >= l.end {
                l.x_end + if newline { l.height * 0.3 } else { 0.0 }
            } else {
                l.x_at(b)
            };
            if x1 - x0 > 1e-3 {
                rects.push(BoxRect {
                    x: x0,
                    y: l.top,
                    w: x1 - x0,
                    h: l.height,
                });
            }
        }
        rects
    }

    fn vertical(&self, index: usize, x: f32, down: bool) -> Option<usize> {
        let li = self.line_of(index);
        let target = if down { li + 1 } else { li.checked_sub(1)? };
        let l = self.line(target)?;
        Some(self.hit(x, l.top + l.height * 0.5))
    }

    fn line_start(&self, index: usize) -> usize {
        self.line(self.line_of(index)).map_or(0, |l| l.start)
    }

    fn line_end(&self, index: usize) -> usize {
        self.line(self.line_of(index)).map_or(index, |l| {
            if l.continues {
                // Before the space the line wraps at.
                l.edges
                    .iter()
                    .rev()
                    .map(|(i, _)| *i)
                    .find(|i| *i < l.end)
                    .unwrap_or(l.start)
            } else {
                l.end
            }
        })
    }
}

/// Caret and selection in a text box. The selection runs from `anchor` to `caret`; both equal
/// means no selection.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TextCursor {
    pub caret: usize,
    pub anchor: usize,
    /// Horizontal position kept while moving up and down.
    pub preferred_x: Option<f32>,
}

/// Caret motions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
}

/// Nearest character boundary at or before `index`, within the text.
fn clamp(text: &str, index: usize) -> usize {
    let mut i = index.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn prev_char(text: &str, index: usize) -> usize {
    text[..index]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i)
}

fn next_char(text: &str, index: usize) -> usize {
    text[index..]
        .chars()
        .next()
        .map_or(text.len(), |c| index + c.len_utf8())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Start of the word before `index` (skips spaces and punctuation first).
fn word_left(text: &str, index: usize) -> usize {
    let mut i = index;
    let mut seen_word = false;
    for (pos, c) in text[..index].char_indices().rev() {
        if is_word(c) {
            seen_word = true;
        } else if seen_word {
            break;
        }
        i = pos;
    }
    i
}

/// End of the word after `index` (skips spaces and punctuation first).
fn word_right(text: &str, index: usize) -> usize {
    let mut seen_word = false;
    for (pos, c) in text[index..].char_indices() {
        if is_word(c) {
            seen_word = true;
        } else if seen_word {
            return index + pos;
        }
    }
    text.len()
}

impl TextCursor {
    /// Caret at `index` without selection.
    #[must_use]
    pub fn at(index: usize) -> Self {
        Self {
            caret: index,
            anchor: index,
            preferred_x: None,
        }
    }

    /// Selected byte range, if any.
    #[must_use]
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor)
            .then(|| (self.caret.min(self.anchor), self.caret.max(self.anchor)))
    }

    /// Selected text, if any.
    #[must_use]
    pub fn selected<'t>(&self, text: &'t str) -> Option<&'t str> {
        self.selection().and_then(|(a, b)| text.get(a..b))
    }

    /// Keeps caret and anchor inside the text and on character boundaries (after an undo, or
    /// when the text changed elsewhere).
    pub fn clamp_to(&mut self, text: &str) {
        self.caret = clamp(text, self.caret);
        self.anchor = clamp(text, self.anchor);
    }

    /// Selects the whole text.
    pub fn select_all(&mut self, text: &str) {
        self.anchor = 0;
        self.caret = text.len();
        self.preferred_x = None;
    }

    /// Selects the word at `index` (double click); off a word, just places the caret.
    pub fn select_word(&mut self, text: &str, index: usize) {
        let i = clamp(text, index);
        let start = text[..i]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map_or(i, |(p, _)| p);
        let end = text[i..]
            .char_indices()
            .find(|(_, c)| !is_word(*c))
            .map_or(text.len(), |(p, _)| i + p);
        self.anchor = start;
        self.caret = end;
        self.preferred_x = None;
    }

    /// Moves the caret; with `select` the selection is extended.
    pub fn move_caret(&mut self, text: &str, geo: &TextGeometry, motion: Motion, select: bool) {
        self.clamp_to(text);
        // Without `select`, Left / Right collapse an existing selection to its edge.
        if !select && let Some((a, b)) = self.selection() {
            match motion {
                Motion::Left => {
                    *self = Self::at(a);
                    return;
                }
                Motion::Right => {
                    *self = Self::at(b);
                    return;
                }
                _ => {}
            }
        }
        let c = self.caret;
        let mut keep_x = false;
        let target = match motion {
            Motion::Left => prev_char(text, c),
            Motion::Right => next_char(text, c),
            Motion::WordLeft => word_left(text, c),
            Motion::WordRight => word_right(text, c),
            Motion::Up | Motion::Down => {
                keep_x = true;
                let x = self.preferred_x.unwrap_or_else(|| geo.caret(c).x);
                self.preferred_x = Some(x);
                geo.vertical(c, x, motion == Motion::Down)
                    .unwrap_or(if motion == Motion::Down {
                        text.len()
                    } else {
                        0
                    })
            }
            Motion::LineStart => geo.line_start(c),
            Motion::LineEnd => geo.line_end(c),
            Motion::TextStart => 0,
            Motion::TextEnd => text.len(),
        };
        self.caret = clamp(text, target);
        if !select {
            self.anchor = self.caret;
        }
        if !keep_x {
            self.preferred_x = None;
        }
    }

    /// Replaces the selection (or inserts at the caret) with `s`; line breaks become `\n`.
    pub fn insert(&mut self, text: &mut String, s: &str) {
        self.clamp_to(text);
        let s = s.replace("\r\n", "\n").replace('\r', "\n");
        let (a, b) = self.selection().unwrap_or((self.caret, self.caret));
        text.replace_range(a..b, &s);
        *self = Self::at(a + s.len());
    }

    /// Deletes the selection, or the character (`word`: the word) before the caret.
    pub fn delete_backward(&mut self, text: &mut String, word: bool) {
        self.clamp_to(text);
        let (a, b) = self.selection().unwrap_or_else(|| {
            let c = self.caret;
            (
                if word {
                    word_left(text, c)
                } else {
                    prev_char(text, c)
                },
                c,
            )
        });
        text.replace_range(a..b, "");
        *self = Self::at(a);
    }

    /// Deletes the selection, or the character (`word`: the word) after the caret.
    pub fn delete_forward(&mut self, text: &mut String, word: bool) {
        self.clamp_to(text);
        let (a, b) = self.selection().unwrap_or_else(|| {
            let c = self.caret;
            (
                c,
                if word {
                    word_right(text, c)
                } else {
                    next_char(text, c)
                },
            )
        });
        text.replace_range(a..b, "");
        *self = Self::at(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AxisAlign, font_families};

    fn fonts_available() -> bool {
        !font_families().is_empty()
    }

    #[test]
    fn editing_operations_keep_char_boundaries() {
        let mut text = String::from("Grüße aus Köln");
        let mut cur = TextCursor::at(text.len());
        cur.delete_backward(&mut text, true);
        assert_eq!(text, "Grüße aus ");
        cur.insert(&mut text, "Bonn\r\nund mehr");
        assert_eq!(text, "Grüße aus Bonn\nund mehr");
        cur = TextCursor::at(4); // after "Grü"
        cur.delete_backward(&mut text, false);
        assert_eq!(text, "Grße aus Bonn\nund mehr");
        cur.delete_forward(&mut text, true);
        assert_eq!(text, "Gr aus Bonn\nund mehr");
        cur.select_word(&text, 4);
        assert_eq!(cur.selected(&text), Some("aus"));
        cur.insert(&mut text, "in");
        assert_eq!(text, "Gr in Bonn\nund mehr");
        let mut c = TextCursor::at(100);
        c.clamp_to(&text);
        assert_eq!(c.caret, text.len());
    }

    #[test]
    fn caret_motions_follow_words_and_lines() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle::default();
        let text = "Erste Zeile\nZweite Zeile";
        let geo = geometry(text, &style, (100.0, 40.0));
        let mut c = TextCursor::at(0);
        c.move_caret(text, &geo, Motion::WordRight, false);
        assert_eq!(c.caret, 5);
        c.move_caret(text, &geo, Motion::LineEnd, true);
        assert_eq!(c.selected(text), Some(" Zeile"));
        c.move_caret(text, &geo, Motion::Down, false);
        assert!(
            c.caret > 12,
            "caret moved to the second paragraph: {}",
            c.caret
        );
        c.move_caret(text, &geo, Motion::LineStart, false);
        assert_eq!(c.caret, 12);
        c.move_caret(text, &geo, Motion::WordLeft, false);
        assert_eq!(c.caret, 6);
        c.move_caret(text, &geo, Motion::TextEnd, false);
        assert_eq!(c.caret, text.len());
    }

    #[test]
    fn hit_and_caret_agree() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle {
            horizontal: AxisAlign::Center,
            ..TextStyle::default()
        };
        let text = "Ein Text, der in einem schmalen Rahmen mehrfach umbricht.";
        let geo = geometry(text, &style, (30.0, 40.0));
        for (i, _) in text.char_indices() {
            let r = geo.caret(i);
            let back = geo.hit(r.x, r.y + r.h * 0.5);
            let rb = geo.caret(back);
            assert!(
                (rb.x - r.x).abs() < 0.05 && (rb.y - r.y).abs() < 0.05,
                "caret {i} at {r:?} hits {back} at {rb:?}"
            );
        }
        // Selecting everything covers several lines.
        assert!(geo.selection(0, text.len()).len() >= 3);
        assert!(geo.selection(5, 5).is_empty());
    }

    #[test]
    fn paragraph_spacing_moves_later_paragraphs_down() {
        if !fonts_available() {
            return;
        }
        let text = "One\nTwo\nThree";
        let plain = TextStyle::default();
        let spaced = TextStyle {
            paragraph_spacing: 0.5,
            ..TextStyle::default()
        };
        let line_mm = plain.size_pt * plain.line_spacing / PT_PER_MM;
        let (a, b) = (
            geometry(text, &plain, (50.0, 40.0)),
            geometry(text, &spaced, (50.0, 40.0)),
        );
        // The caret in "Three" (paragraph 2) sits one line lower: two half-line gaps.
        let three = text.find("Three").unwrap_or_default();
        let dy = b.caret(three).y - a.caret(three).y;
        assert!((dy - line_mm).abs() < 0.05, "{dy} vs {line_mm}");
        assert!(
            (b.caret(0).y - a.caret(0).y).abs() < 0.01,
            "first paragraph stays"
        );
        let (_, h_plain) = crate::measure(text, &plain, 50.0);
        let (_, h_spaced) = crate::measure(text, &spaced, 50.0);
        assert!((h_spaced - h_plain - line_mm).abs() < 0.05);
    }

    #[test]
    fn empty_text_has_a_caret_at_the_alignment() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle {
            horizontal: AxisAlign::End,
            ..TextStyle::default()
        };
        let geo = geometry("", &style, (50.0, 20.0));
        let c = geo.caret(0);
        assert!((c.x - 50.0).abs() < 0.5 && c.h > 1.0, "{c:?}");
        assert_eq!(geo.hit(10.0, 5.0), 0);
    }
}
