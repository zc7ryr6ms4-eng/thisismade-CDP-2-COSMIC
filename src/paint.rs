//! Kleiner Zeichen-Helfer über dem iced-Canvas.
//!
//! Alle Angaben in Geräteeinheiten (wie beim Cairo-Original). Der Painter rechnet
//! sie selbst in Bildschirmpunkte um (Skalierung + Versatz), damit Linienstärken
//! und Schriftgrößen bei wgpu und tiny-skia gleich aussehen.

use crate::face::{Align, Rgb};
use cosmic::iced::advanced::graphics::text::Paragraph as GParagraph;
use cosmic::iced::advanced::text::Paragraph as _;
use cosmic::iced::alignment::Vertical;
use cosmic::iced::advanced::text::{Alignment, Ellipsize, LineHeight, Shaping, Wrapping};
use cosmic::iced::font::{Family, Weight};
use cosmic::iced::{Color, Font, Pixels, Point, Radians, Rectangle, Size, Vector};
use cosmic::widget::canvas::{self, Frame, Path, Stroke};

pub type CFrame = Frame<cosmic::Renderer>;

pub const MONO: Font = Font::MONOSPACE;
pub const SANS: Font = Font {
    family: Family::Name("Inter"),
    ..Font::DEFAULT
};
pub const SANS_BOLD: Font = Font {
    family: Family::Name("Inter"),
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub fn col(c: Rgb) -> Color {
    Color::from_rgb(c.0, c.1, c.2)
}

pub fn cola(c: Rgb, a: f32) -> Color {
    Color::from_rgba(c.0, c.1, c.2, a)
}

/// Textbreite in Geräteeinheiten (bei Schriftgröße `size`).
pub fn text_width(s: &str, size: f32, font: Font) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let p = GParagraph::with_text(cosmic::iced::advanced::Text {
        content: s,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: LineHeight::default(),
        font,
        align_x: Alignment::Left,
        align_y: Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
        ellipsize: Ellipsize::None,
    });
    p.min_width() as f64
}

pub struct Painter<'a> {
    pub f: &'a mut CFrame,
    /// Skalierung Gerät → Bildschirm
    pub s: f64,
    /// Bildschirmposition des Geräte-Ursprungs
    pub ox: f64,
    pub oy: f64,
}

impl<'a> Painter<'a> {
    pub fn new(f: &'a mut CFrame, s: f64, ox: f64, oy: f64) -> Self {
        Painter { f, s, ox, oy }
    }

    #[inline]
    pub fn pt(&self, x: f64, y: f64) -> Point {
        Point::new((self.ox + x * self.s) as f32, (self.oy + y * self.s) as f32)
    }

    #[inline]
    fn len(&self, v: f64) -> f32 {
        (v * self.s) as f32
    }

    fn stroke_style(&self, color: Rgb, w: f64) -> Stroke<'static> {
        Stroke::default().with_color(col(color)).with_width(self.len(w).max(0.5))
    }

    // ---------------------------------------------------------------- Pfade
    pub fn circle_path(&self, cx: f64, cy: f64, r: f64) -> Path {
        Path::circle(self.pt(cx, cy), self.len(r))
    }

    pub fn rrect_path(&self, x: f64, y: f64, w: f64, h: f64, r: f64) -> Path {
        let r = r.min(w / 2.0).min(h / 2.0);
        Path::rounded_rectangle(self.pt(x, y), Size::new(self.len(w), self.len(h)), self.len(r).into())
    }

    pub fn rect_path(&self, x: f64, y: f64, w: f64, h: f64) -> Path {
        Path::rectangle(self.pt(x, y), Size::new(self.len(w), self.len(h)))
    }

    pub fn poly_path(&self, pts: &[(f64, f64)]) -> Path {
        Path::new(|b| {
            for (i, (x, y)) in pts.iter().enumerate() {
                let p = self.pt(*x, *y);
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close();
        })
    }

    pub fn fill(&mut self, p: &Path, c: Color) {
        self.f.fill(p, c);
    }

    pub fn stroke(&mut self, p: &Path, color: Rgb, w: f64) {
        let st = self.stroke_style(color, w);
        self.f.stroke(p, st);
    }

    // ---------------------------------------------------------------- Formen
    pub fn fill_circle(&mut self, cx: f64, cy: f64, r: f64, c: Color) {
        let p = self.circle_path(cx, cy, r);
        self.f.fill(&p, c);
    }

    pub fn stroke_circle(&mut self, cx: f64, cy: f64, r: f64, color: Rgb, w: f64) {
        let p = self.circle_path(cx, cy, r);
        self.stroke(&p, color, w);
    }

    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, c: Color) {
        self.f.fill_rectangle(self.pt(x, y), Size::new(self.len(w), self.len(h)), c);
    }

    pub fn fill_rrect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Color) {
        let p = self.rrect_path(x, y, w, h, r);
        self.f.fill(&p, c);
    }

    pub fn stroke_rrect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, color: Rgb, lw: f64) {
        let p = self.rrect_path(x, y, w, h, r);
        self.stroke(&p, color, lw);
    }

    pub fn fill_poly(&mut self, pts: &[(f64, f64)], c: Color) {
        let p = self.poly_path(pts);
        self.f.fill(&p, c);
    }

    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, color: Rgb, w: f64) {
        let p = Path::line(self.pt(x0, y0), self.pt(x1, y1));
        self.stroke(&p, color, w);
    }

    // ---------------------------------------------------------------- Text
    /// Text mit Grundlinie bei `y` (wie Cairo `show_text`).
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, x: f64, y: f64, size: f64, color: Rgb, align: Align, font: Font) {
        if s.is_empty() {
            return;
        }
        let px = self.len(size);
        let pos = self.pt(x, y - size * 0.34);
        self.f.fill_text(canvas::Text {
            content: s.to_string(),
            position: pos,
            color: col(color),
            size: Pixels(px),
            line_height: LineHeight::Absolute(Pixels(px)),
            font,
            align_x: match align {
                Align::Left => Alignment::Left,
                Align::Center => Alignment::Center,
                Align::Right => Alignment::Right,
            },
            align_y: Vertical::Center,
            shaping: Shaping::Advanced,
            ..canvas::Text::default()
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mono(&mut self, s: &str, x: f64, y: f64, size: f64, color: Rgb, align: Align) {
        self.text(s, x, y, size, color, align, MONO);
    }

    // ---------------------------------------------------------------- Bilder
    pub fn image(&mut self, x: f64, y: f64, w: f64, h: f64, handle: &cosmic::iced::advanced::image::Handle) {
        let r = Rectangle::new(self.pt(x, y), Size::new(self.len(w), self.len(h)));
        self.f.draw_image(r, cosmic::iced::advanced::image::Image::new(handle.clone()));
    }

    // ---------------------------------------------------------------- Ebenen
    /// Zeichnet mit einem um (cx, cy) um `angle` gedrehten Koordinatensystem.
    /// Im Inneren ist (0, 0) der Drehpunkt.
    pub fn rotated(&mut self, cx: f64, cy: f64, angle: f64, f: impl FnOnce(&mut Painter)) {
        let center = self.pt(cx, cy);
        let s = self.s;
        self.f.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y));
            frame.rotate(Radians(angle as f32));
            let mut inner = Painter::new(frame, s, 0.0, 0.0);
            f(&mut inner);
        });
    }

    /// Zeichnet nur innerhalb des Rechtecks (Geräteeinheiten).
    pub fn clipped(&mut self, x: f64, y: f64, w: f64, h: f64, f: impl FnOnce(&mut Painter)) {
        let r = Rectangle::new(self.pt(x, y), Size::new(self.len(w), self.len(h)));
        let (s, ox, oy) = (self.s, self.ox, self.oy);
        self.f.with_clip(r, |frame| {
            let mut inner = Painter::new(frame, s, ox, oy);
            f(&mut inner);
        });
    }
}
