//! Burning scribbles (pen and highlighter strokes) into a pasted image.

use anyhow::{Context as _, Result};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke as SkStroke, Transform};

use crate::store::Stroke;

/// The pen colors offered in the scribble overlay (RGBA).
pub const PALETTE: [u32; 6] = [0xff453aff, 0xffd60aff, 0x30d158ff, 0x2f6bffff, 0xffffffff, 0x000000ff];

/// Draws `strokes` over the PNG `original` and returns the new PNG.
pub fn render(original: &[u8], strokes: &[Stroke]) -> Result<Vec<u8>> {
    let mut pix = Pixmap::decode_png(original).context("decoding PNG")?;
    for s in strokes {
        draw(&mut pix, s);
    }
    pix.encode_png().context("encoding PNG")
}

fn draw(pix: &mut Pixmap, s: &Stroke) {
    let Some(&(x0, y0)) = s.points.first() else { return };
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    if s.points.len() == 1 {
        // A dot: a zero-length segment with round caps.
        pb.line_to(x0 + 0.01, y0);
    }
    for &(x, y) in &s.points[1..] {
        pb.line_to(x, y);
    }
    let Some(path) = pb.finish() else { return };
    let [r, g, b, a] = s.color.to_be_bytes();
    let a = if s.highlighter { (a as f32 * 0.4) as u8 } else { a };
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint.anti_alias = true;
    let stroke = SkStroke {
        width: s.width,
        line_cap: if s.highlighter { LineCap::Square } else { LineCap::Round },
        line_join: LineJoin::Round,
        ..Default::default()
    };
    pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}
