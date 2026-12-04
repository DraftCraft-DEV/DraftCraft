//! One frame's pixels and the primitives both the chrome and the drawing use.
//!
//! The buffer is `0xAARRGGBB`, row-major: the same layout the C shim converts to Serenity's RGBA8888 in one pass.
//! Coordinates are pixels from the window's top-left. Everything is clipped twice — to the buffer, and to the clip
//! rectangle a caller can set (the chrome paints first and then forbids the drawing from painting over it).

use crate::Theme;

/// A pixel buffer the window hands over, one `0xAARRGGBB` per entry, row-major.
pub struct Frame<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    /// the drawing area inside the chrome; the view maps into this rectangle
    canvas: (f64, f64, f64, f64),
    /// when set, pixels outside this rectangle are dropped
    clip: Option<(i64, i64, i64, i64)>,
    /// the theme in force for helper drawing
    theme: Theme,
}

impl<'a> Frame<'a> {
    pub fn new(pixels: &'a mut [u32], width: usize, height: usize) -> Frame<'a> {
        Frame { pixels, width, height, canvas: (0.0, 0.0, width as f64, height as f64), clip: None, theme: Theme::default() }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn theme(&self) -> Theme {
        self.theme
    }

    pub fn set_clip(&mut self, x: i64, y: i64, w: i64, h: i64) {
        self.clip = Some((x, y, w, h));
    }

    pub fn clear_clip(&mut self) {
        self.clip = None;
    }

    pub fn set_canvas(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.canvas = (x, y, w.max(1.0), h.max(1.0));
    }

    pub fn canvas(&self) -> (f64, f64, f64, f64) {
        self.canvas
    }

    fn usable(&self) -> usize {
        self.pixels.len().min(self.width.saturating_mul(self.height))
    }

    #[inline]
    fn put(&mut self, x: i64, y: i64, rgb: u32) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return;
        }
        if let Some((cx, cy, cw, ch)) = self.clip
            && (x < cx || y < cy || x >= cx + cw || y >= cy + ch)
        {
            return;
        }
        let idx = y as usize * self.width + x as usize;
        if idx < self.usable() {
            self.pixels[idx] = 0xFF00_0000 | (rgb & 0x00FF_FFFF);
        }
    }

    /// Fill a rectangle (clipped). Negative or zero sizes draw nothing.
    pub fn fill_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, rgb);
            }
        }
    }

    /// Make a rectangle fully transparent: the alpha-0 pixels an icon's cut corners need.
    pub fn cut_rect(&mut self, x: i64, y: i64, w: i64, h: i64) {
        for yy in y..y + h {
            for xx in x..x + w {
                if xx < 0 || yy < 0 || xx >= self.width as i64 || yy >= self.height as i64 {
                    continue;
                }
                let idx = yy as usize * self.width + xx as usize;
                if idx < self.usable() {
                    self.pixels[idx] = 0;
                }
            }
        }
    }

    /// A one-pixel rectangle outline.
    pub fn stroke_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.put_run(x, y, w, rgb);
        self.put_run(x, y + h - 1, w, rgb);
        for yy in y..y + h {
            self.put(x, yy, rgb);
            self.put(x + w - 1, yy, rgb);
        }
    }

    /// One horizontal run of one colour, for a rule or a caret.
    pub fn put_run(&mut self, x: i64, y: i64, w: i64, rgb: u32) {
        for xx in x..x + w {
            self.put(xx, y, rgb);
        }
    }

    /// A one-pixel line (Bresenham), for the chrome and the icons.
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, rgb: u32) {
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return;
        }
        let (mut x0, mut y0) = (x0.round() as i64, y0.round() as i64);
        let (x1, y1) = (x1.round() as i64, y1.round() as i64);
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.put(x0, y0, rgb);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// A filled circle of `r` pixels.
    pub fn dot(&mut self, cx: f64, cy: f64, r: f64, rgb: u32) {
        if !(cx.is_finite() && cy.is_finite() && r.is_finite()) || r < 0.5 {
            return;
        }
        let r = r.min(32.0).round() as i64;
        let (cx, cy) = (cx.round() as i64, cy.round() as i64);
        for dy in -r..=r {
            let half = ((r * r - dy * dy) as f64).sqrt().round() as i64;
            self.put_run(cx - half, cy + dy, half * 2 + 1, rgb);
        }
    }

    /// Text: recorded for the window's own painter on the target, blitted from the bitmap face on the host.
    /// `align` is (0 left, 1 centre, 2 right) × (0 baseline, 1/3 top, 2 middle).
    pub fn text_at(&mut self, x: f64, y: f64, s: &str, rgb: u32, size: f64, bold: bool) {
        self.text_aligned(x, y, s, rgb, size, bold, (0, 3));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_aligned(&mut self, x: f64, y: f64, s: &str, rgb: u32, size: f64, bold: bool, align: (u8, u8)) {
        if s.is_empty() || !(size.is_finite() && size >= 1.0) {
            return;
        }
        if crate::text::records_runs() {
            crate::text::push(crate::text::TextRun {
                x,
                y,
                size,
                rot: 0.0,
                align,
                text: s.to_string(),
                rgb: rgb & 0x00FF_FFFF,
                bold,
                clip: self.clip,
            });
            return;
        }
        let w = crate::font::text_width(s, size);
        let x0 = match align.0 {
            1 => x - w / 2.0,
            2 => x - w,
            _ => x,
        };
        let y0 = match align.1 {
            2 => y - size / 2.0,
            _ => y,
        };
        self.bitmap_text(x0, y0, s, rgb, size, bold);
    }

    /// The host's fallback: blit the 5×7 face scaled to `size`. `bold` thickens each stem by one device pixel.
    fn bitmap_text(&mut self, x: f64, y: f64, s: &str, rgb: u32, size: f64, bold: bool) {
        let scale = (size / crate::font::GLYPH_H as f64).max(1.0);
        let step = crate::font::advance(size);
        let mut pen = x;
        for c in s.chars() {
            // the face has uppercase glyphs only; the status strip and the labels are written either way
            if let Some(rows) = crate::font::glyph(c.to_ascii_uppercase()) {
                for (row, bits) in rows.iter().enumerate() {
                    for col in 0..crate::font::GLYPH_W {
                        if bits & (1 << (crate::font::GLYPH_W - 1 - col)) != 0 {
                            let px = pen + col as f64 * scale;
                            let py = y + row as f64 * scale;
                            let px = px.round() as i64;
                            let py = py.round() as i64;
                            let w = scale.round().max(1.0) as i64 + i64::from(bold);
                            let h = scale.round().max(1.0) as i64;
                            self.fill_rect(px, py, w, h, rgb);
                        }
                    }
                }
            }
            pen += step;
        }
    }

    /// Blit an RGBA8888 image (tiny-skia's output) into this frame, compositing over what is there and clipping to
    /// the canvas. `w`×`h` is the image's size; the top-left is `(x, y)`.
    pub fn blit_rgba(&mut self, x: i64, y: i64, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < w.saturating_mul(h).saturating_mul(4) {
            return;
        }
        for row in 0..h {
            let dy = y + row as i64;
            if dy < 0 || dy >= self.height as i64 {
                continue;
            }
            for col in 0..w {
                let dx = x + col as i64;
                if dx < 0 || dx >= self.width as i64 {
                    continue;
                }
                if let Some((cx, cy, cw, ch)) = self.clip
                    && (dx < cx || dy < cy || dx >= cx + cw || dy >= cy + ch)
                {
                    continue;
                }
                let s = (row * w + col) * 4;
                let a = u32::from(rgba[s + 3]);
                let idx = dy as usize * self.width + dx as usize;
                if idx >= self.usable() {
                    continue;
                }
                // tiny-skia writes premultiplied RGBA; composite over the destination when the pixel is not opaque
                let (r, g, b) = if a == 0 {
                    continue;
                } else if a == 255 {
                    (u32::from(rgba[s]), u32::from(rgba[s + 1]), u32::from(rgba[s + 2]))
                } else {
                    let d = self.pixels[idx];
                    let (dr, dg, db) = ((d >> 16) & 0xFF, (d >> 8) & 0xFF, d & 0xFF);
                    (
                        u32::from(rgba[s]) + dr * (255 - a) / 255,
                        u32::from(rgba[s + 1]) + dg * (255 - a) / 255,
                        u32::from(rgba[s + 2]) + db * (255 - a) / 255,
                    )
                };
                self.pixels[idx] = 0xFF00_0000 | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF);
            }
        }
    }

    pub fn clear(&mut self, colour: u32) {
        let n = self.usable();
        self.pixels[..n].fill(colour);
    }
}
