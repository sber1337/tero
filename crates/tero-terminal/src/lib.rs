mod palette;
use alacritty_terminal::{
    Term,
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    term::{Config, TermDamage, TermMode, cell::Flags, test::TermSize},
    vte::ansi::{Color, CursorShape, Processor},
};
pub use palette::{NAMES, Palette};
use std::sync::{Arc, Mutex};
#[derive(Default, Clone)]
struct Replies(Arc<Mutex<Vec<u8>>>);
impl EventListener for Replies {
    fn send_event(&self, e: Event) {
        if let Event::PtyWrite(s) = e {
            self.0.lock().unwrap().extend(s.as_bytes())
        }
    }
}
pub struct Screen {
    term: Term<Replies>,
    parser: Processor,
    reply: Replies,
    cache: Vec<Vec<Span>>,
    dirty: bool,
    anchor: Option<Point>,
}
#[derive(Clone, Debug)]
pub struct Span {
    pub x: usize,
    pub y: usize,
    pub n: usize,
    pub text: String,
    pub fg: u32,
    pub bg: u32,
    pub bold: bool,
    pub underline: bool,
    pub bar: bool,
}
fn rgb(c: Color, theme: &Palette) -> u32 {
    let i = match c {
        Color::Named(n) => n as u32,
        Color::Indexed(i) => i as u32,
        Color::Spec(rgb) => return u32::from_be_bytes([0, rgb.r, rgb.g, rgb.b]),
    };
    match i {
        0..16 => theme.ansi[i as usize],
        16..232 => {
            let k = i - 16;
            let f = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
            (f(k / 36) << 16) | (f(k / 6 % 6) << 8) | f(k % 6)
        }
        232..=255 => (8 + (i - 232) * 10) * 0x10101,
        257 => theme.bg,
        259..267 => 0x8c8d94,
        _ => theme.fg,
    }
}
impl Screen {
    pub fn new(w: usize, h: usize, history: usize) -> Self {
        let reply = Replies::default();
        let term = Term::new(
            Config {
                scrolling_history: history.min(50000),
                ..Default::default()
            },
            &TermSize::new(w, h),
            reply.clone(),
        );
        Self {
            term,
            parser: Processor::new(),
            reply,
            cache: vec![vec![]; h],
            dirty: true,
            anchor: None,
        }
    }
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.parser.advance(&mut self.term, bytes);
        std::mem::take(&mut *self.reply.0.lock().unwrap())
    }
    pub fn resize(&mut self, w: usize, h: usize) -> bool {
        if self.term.columns() == w && self.term.screen_lines() == h {
            return false;
        }
        self.term.resize(TermSize::new(w, h));
        self.cache.resize(h, vec![]);
        self.dirty = true;
        true
    }
    pub fn find(&mut self, q: &str) -> bool {
        let offset = self.term.grid().display_offset() as i32;
        let oldest = self.term.topmost_line().0;
        for y in (oldest..self.term.screen_lines() as i32).rev() {
            let text: String = (0..self.term.columns())
                .map(|x| self.term.grid()[Line(y)][Column(x)].c)
                .collect();
            if let Some(ix) = text.to_lowercase().find(&q.to_lowercase()) {
                self.term.scroll_display(Scroll::Delta(-y - offset));
                let p = Point::new(
                    Line(y),
                    Column(text.get(..ix).unwrap_or_default().chars().count()),
                );
                let mut sel = Selection::new(SelectionType::Simple, p, Side::Left);
                sel.update(
                    Point::new(
                        Line(y),
                        Column(
                            (p.column.0 + q.chars().count().saturating_sub(1))
                                .min(self.term.columns() - 1),
                        ),
                    ),
                    Side::Right,
                );
                self.term.selection = Some(sel);
                self.dirty = true;
                return true;
            }
        }
        false
    }
    pub fn snapshot(&self, history: bool) -> String {
        let last = self.term.screen_lines() as i32 - self.term.grid().display_offset() as i32;
        let count = if history {
            200
        } else {
            self.term.screen_lines() as i32
        };
        let mut lines = Vec::new();
        for y in (last - count).max(self.term.topmost_line().0)..last {
            let line: String = (0..self.term.columns())
                .map(|x| self.term.grid()[Line(y)][Column(x)].c)
                .collect();
            lines.push(line.trim_end().to_owned());
        }
        lines.join("\n").trim_end().chars().take(16384).collect()
    }
    pub fn selected(&self) -> String {
        self.term.selection_to_string().unwrap_or_default()
    }
    pub fn has_selection(&self) -> bool {
        self.term.selection.as_ref().is_some_and(|s| !s.is_empty())
    }
    pub fn select_all(&mut self) {
        let start = Point::new(self.term.topmost_line(), Column(0));
        let end = Point::new(self.term.bottommost_line(), self.term.last_column());
        let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
        selection.update(end, Side::Right);
        self.anchor = None;
        self.term.selection = Some(selection);
        self.dirty = true;
    }
    pub fn alternate_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }
    pub fn clear_selection(&mut self) {
        self.term.selection = None;
        self.anchor = None;
        self.dirty = true;
    }
    pub fn scroll_history(&mut self, up: bool, page: bool) {
        self.term.scroll_display(match (up, page) {
            (true, true) => Scroll::PageUp,
            (false, true) => Scroll::PageDown,
            (true, false) => Scroll::Top,
            (false, false) => Scroll::Bottom,
        });
        self.dirty = true;
    }
    pub fn paste(&self, s: &str) -> String {
        let s = s.replace('\x1b', "");
        if self.term.mode().contains(TermMode::BRACKETED_PASTE) {
            format!("\x1b[200~{s}\x1b[201~")
        } else {
            s.replace("\r\n", "\r").replace('\n', "\r")
        }
    }
    pub fn mouse(&mut self, kind: i32, x: usize, y: usize) -> String {
        let x = x.min(self.term.columns() - 1);
        let y = y.min(self.term.screen_lines() - 1);
        if self.term.mode().intersects(TermMode::MOUSE_MODE)
            && self.term.mode().contains(TermMode::SGR_MOUSE)
        {
            let code = [0, 32, 0, 64, 65][kind as usize];
            let end = if kind == 2 { 'm' } else { 'M' };
            return format!("\x1b[<{code};{};{}{end}", x + 1, y + 1);
        }
        let p = Point::new(
            Line(y as i32 - self.term.grid().display_offset() as i32),
            Column(x),
        );
        match kind {
            0 => {
                self.anchor = Some(p);
                self.term.selection = None;
            }
            1 | 2 => {
                if let Some(start) = self.anchor
                    && (kind == 1 || p != start || self.term.selection.is_some())
                {
                    let mut sel = Selection::new(SelectionType::Simple, start.min(p), Side::Left);
                    sel.update(start.max(p), Side::Right);
                    self.term.selection = Some(sel);
                }
                if kind == 2 {
                    self.anchor = None;
                }
            }
            3 | 4 => self
                .term
                .scroll_display(Scroll::Delta(if kind == 3 { 3 } else { -3 })),
            _ => (),
        }
        self.dirty = true;
        String::new()
    }
    pub fn app_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }
    pub fn set_history(&mut self, history: usize) {
        self.term.set_options(Config {
            scrolling_history: history.min(50000),
            ..Default::default()
        });
        self.dirty = true;
    }
    pub fn bottom(&mut self) {
        if self.term.grid().display_offset() != 0 {
            self.term.scroll_display(Scroll::Bottom);
        }
        if self.term.selection.is_some() {
            self.dirty = true;
        }
        self.term.selection = None;
    }
    pub fn render(
        &mut self,
        theme: &Palette,
        cursor: usize,
        force: bool,
    ) -> impl Iterator<Item = &Span> {
        let rows = if force || self.dirty {
            (0..self.cache.len()).collect::<Vec<_>>()
        } else {
            match self.term.damage() {
                TermDamage::Full => (0..self.cache.len()).collect(),
                TermDamage::Partial(it) => it.map(|d| d.line).collect(),
            }
        };
        self.dirty = false;
        self.term.reset_damage();
        let vis = self.term.renderable_content();
        for y in rows {
            let Some(row) = self.cache.get_mut(y) else {
                continue;
            };
            row.clear();
            let line = Line(y as i32 - vis.display_offset as i32);
            for x in 0..self.term.columns() {
                let point = Point::new(line, Column(x));
                let cell = &self.term.grid()[point];
                if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    continue;
                }
                let mut fg = rgb(cell.fg, theme);
                let mut bg = rgb(cell.bg, theme);
                if cell.flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let selected = vis.selection.is_some_and(|s| s.contains(point));
                if selected {
                    bg = theme.selection;
                }
                let current = vis.cursor.point == point && vis.cursor.shape != CursorShape::Hidden;
                if current && cursor == 0 && !selected {
                    fg = theme.bg;
                    bg = theme.cursor;
                }
                let bar = current && cursor == 2;
                let underline = cell.flags.contains(Flags::UNDERLINE) || (current && cursor == 1);
                let bold = cell.flags.contains(Flags::BOLD);
                let n = if cell.flags.contains(Flags::WIDE_CHAR) {
                    2
                } else {
                    1
                };
                let ch = if cell.flags.contains(Flags::HIDDEN) {
                    ' '
                } else {
                    cell.c
                };
                if ch == ' ' && bg == theme.bg && !underline && !bar {
                    continue;
                }
                // The prompt renderer replaces each private-use cell with an SVG.
                let marker = |c: char| matches!(c, '\u{e000}'..='\u{e002}');
                if let Some(last) = row.last_mut().filter(|v| {
                    !marker(ch)
                        && !v.text.starts_with(marker)
                        && !v.bar
                        && !bar
                        && v.x + v.n == x
                        && v.bg == bg
                        && v.fg == fg
                        && v.underline == underline
                        && v.bold == bold
                }) {
                    last.n += n;
                    last.text.push(ch);
                } else {
                    row.push(Span {
                        x,
                        y,
                        n,
                        text: ch.to_string(),
                        fg,
                        bg,
                        bold,
                        underline,
                        bar,
                    });
                }
                if let Some(marks) = cell.zerowidth() {
                    row.last_mut().unwrap().text.extend(marks)
                }
            }
        }
        self.cache.iter().flatten()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_colors_do_not_override_truecolor() {
        let mut t = Screen::new(80, 24, 5000);
        let mut p = Palette::preset(3);
        p.ansi[1] = 0x121314;
        t.feed(b"a\x1b[31mb\x1b[38;2;1;2;3mc");
        let spans = t.render(&p, 0, true).take(4).collect::<Vec<_>>();
        assert_eq!((spans[0].bg, spans[0].fg), (p.bg, p.fg));
        assert_eq!(spans[1].fg, p.ansi[1]);
        assert_eq!(spans[2].fg, 0x010203);
        assert_eq!(spans[3].bg, p.cursor);
    }
    #[test]
    fn paste_preserves_text_and_uses_the_active_terminal_mode() {
        let mut screen = Screen::new(40, 4, 5000);
        assert_eq!(screen.paste("a\r\nб\nc"), "a\rб\rc");
        screen.feed(b"\x1b[?2004h");
        assert_eq!(screen.paste("a\nб\x1b[201~"), "\x1b[200~a\nб[201~\x1b[201~");
    }

    #[test]
    fn select_all_includes_history_and_cancels_drag() {
        let mut screen = Screen::new(40, 4, 5000);
        screen.feed("first\r\n2\r\n3\r\n4\r\nпять".as_bytes());
        screen.mouse(0, 0, 0);
        screen.select_all();
        screen.mouse(2, 1, 0);
        assert_eq!(screen.selected().trim_end(), "first\n2\n3\n4\nпять");
    }
    #[test]
    fn inclusive_selection_both_directions() {
        let mut screen = Screen::new(40, 8, 5000);
        screen.feed("╰─❯ abc".as_bytes());
        for (start, end) in [(0, 6), (6, 0), (0, 0)] {
            screen.mouse(0, start, 0);
            screen.mouse(1, end, 0);
            screen.mouse(2, end, 0);
            assert_eq!(
                screen.selected(),
                if start == end { "╰" } else { "╰─❯ abc" }
            );
            let pal = Palette::preset(0);
            assert_eq!(
                screen.render(&pal, 0, false).next().unwrap().bg,
                pal.selection
            );
        }
    }
    #[test]
    fn ansi() {
        let mut t = Screen::new(80, 24, 5000);
        t.feed("\x1b[38;2;10;20;30mПривет".as_bytes());
        let span = t.render(&Palette::preset(0), 0, false).next().unwrap();
        assert_eq!(span.fg, 0x0a141e);
        assert_eq!(span.text, "Привет");
        assert!(t.find("Привет"));
        assert_eq!(t.selected(), "Привет");
    }
}
