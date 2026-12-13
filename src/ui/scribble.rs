//! The scribble overlay: draw with a pen or a highlighter over a pasted
//! image. Strokes are kept in image pixel coordinates; the store burns them
//! into the PNG (the original is kept, so scribbles stay editable).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Bounds, Context, EventEmitter, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, Pixels, Render, StatefulInteractiveElement, Styled, Window, canvas, div, img, point,
    prelude::FluentBuilder, px, size,
};

use calepin::i18n::tr;
use calepin::scribble::PALETTE;
use calepin::store::Stroke;

use super::theme::{alpha, frame, icon, radius, round, th};

pub enum ScribbleEvent {
    /// Save these strokes.
    Done(Vec<Stroke>),
    Cancel,
}

pub struct Scribble {
    pub image_id: String,
    original: Arc<gpui::Image>,
    /// Image size in pixels.
    w: f32,
    h: f32,
    strokes: Vec<Stroke>,
    current: Option<Stroke>,
    color: u32,
    width: f32,
    highlighter: bool,
    /// The drawing area, measured at paint time.
    area: Rc<Cell<Bounds<Pixels>>>,
}

impl EventEmitter<ScribbleEvent> for Scribble {}

fn rgba(c: u32) -> Hsla {
    let [r, g, b, a] = c.to_be_bytes();
    gpui::Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a as f32 / 255. }.into()
}

impl Scribble {
    pub fn new(image_id: String, original_png: Vec<u8>, strokes: Vec<Stroke>) -> Self {
        let (w, h) = image::load_from_memory(&original_png)
            .map(|i| (i.width() as f32, i.height() as f32))
            .unwrap_or((800., 600.));
        Scribble {
            image_id,
            original: Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, original_png)),
            w,
            h,
            strokes,
            current: None,
            color: PALETTE[0],
            width: 6.,
            highlighter: false,
            area: Rc::new(Cell::new(Bounds::default())),
        }
    }

    /// Where the image sits inside the area (contain), and its scale.
    fn fit(&self) -> (Bounds<Pixels>, f32) {
        let a = self.area.get();
        let (aw, ah) = (f32::from(a.size.width).max(1.), f32::from(a.size.height).max(1.));
        let s = (aw / self.w).min(ah / self.h).min(1.5);
        let (dw, dh) = (self.w * s, self.h * s);
        let origin = point(a.origin.x + px((aw - dw) / 2.), a.origin.y + px((ah - dh) / 2.));
        (Bounds { origin, size: size(px(dw), px(dh)) }, s)
    }

    fn to_image(&self, p: gpui::Point<Pixels>) -> (f32, f32) {
        let (b, s) = self.fit();
        let x = (f32::from(p.x - b.origin.x) / s).clamp(0., self.w);
        let y = (f32::from(p.y - b.origin.y) / s).clamp(0., self.h);
        (x, y)
    }

    fn pen_down(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let p = self.to_image(e.position);
        // Widths are in screen pixels: convert to image pixels.
        let (_, s) = self.fit();
        let w = if self.highlighter { self.width * 3. } else { self.width } / s.max(0.01);
        self.current = Some(Stroke { color: self.color, width: w, highlighter: self.highlighter, points: vec![p] });
        cx.notify();
    }

    fn pen_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if e.pressed_button != Some(MouseButton::Left) {
            if let Some(s) = self.current.take() {
                self.strokes.push(s);
                cx.notify();
            }
            return;
        }
        let p = self.to_image(e.position);
        if let Some(s) = self.current.as_mut() {
            s.points.push(p);
            cx.notify();
        }
    }

    fn pen_up(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.current.take() {
            self.strokes.push(s);
            cx.notify();
        }
    }

    fn tool_button(id: &'static str, icon_name: &str, label: &str, on: bool) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(6.))
            .rounded(radius(8.))
            .cursor_pointer()
            .bg(if on { th().selected } else { th().surface })
            .when(!on, |d| d.shadow(frame(false)))
            .hover(|s| s.bg(th().hover))
            .child(icon(icon_name, 16., if on { th().text_strong } else { th().icon }))
            .when(!label.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(th().text).child(label.to_string())))
    }
}

impl Render for Scribble {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (fit, scale) = self.fit();
        let area = self.area.clone();
        let strokes: Vec<Stroke> = self.strokes.iter().chain(self.current.iter()).cloned().collect();

        let mut colors = div().flex().gap(px(6.));
        for (i, col) in PALETTE.iter().enumerate() {
            let col = *col;
            colors = colors.child(
                div()
                    .id(("couleur", i))
                    .size(px(24.))
                    .rounded(round())
                    .cursor_pointer()
                    .bg(rgba(col))
                    .border_2()
                    .border_color(if self.color == col { th().text_strong } else { th().rule })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.color = col;
                        cx.notify();
                    })),
            );
        }

        let toolbar = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(10.))
            .bg(th().rail)
            .rounded(radius(12.))
            .child(
                Self::tool_button("stylo", "pen", tr("Stylo", "Pen"), !self.highlighter)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.highlighter = false;
                        cx.notify();
                    })),
            )
            .child(
                Self::tool_button("surligneur", "highlighter", tr("Surligneur", "Highlighter"), self.highlighter)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.highlighter = true;
                        cx.notify();
                    })),
            )
            .child(colors)
            .child(
                Self::tool_button("fin", "minus", "", self.width <= 3.).on_click(cx.listener(|this, _, _, cx| {
                    this.width = 3.;
                    cx.notify();
                })),
            )
            .child(
                Self::tool_button("moyen", "equal", "", self.width > 3. && self.width < 10.).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.width = 6.;
                        cx.notify();
                    },
                )),
            )
            .child(
                Self::tool_button("epais", "menu", "", self.width >= 10.).on_click(cx.listener(|this, _, _, cx| {
                    this.width = 12.;
                    cx.notify();
                })),
            )
            .child(div().flex_1())
            .child(Self::tool_button("annuler-trait", "undo-2", tr("Annuler", "Undo"), false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.strokes.pop();
                    cx.notify();
                },
            )))
            .child(Self::tool_button("effacer", "eraser", tr("Tout effacer", "Clear"), false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.strokes.clear();
                    cx.notify();
                },
            )))
            .child(Self::tool_button("fermer", "x", tr("Fermer", "Close"), false).on_click(cx.listener(|_, _, _, cx| {
                cx.emit(ScribbleEvent::Cancel);
            })))
            .child(
                div()
                    .id("termine")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(radius(8.))
                    .cursor_pointer()
                    .bg(th().accent_fill)
                    .text_color(th().on_accent)
                    .text_size(px(13.))
                    .child(icon("check", 16., th().on_accent))
                    .child(tr("Terminé", "Done"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let s = std::mem::take(&mut this.strokes);
                        cx.emit(ScribbleEvent::Done(s));
                    })),
            );

        // The image, placed where `fit` says, with the strokes painted over it.
        let picture = div()
            .absolute()
            .left(fit.origin.x - area.get().origin.x)
            .top(fit.origin.y - area.get().origin.y)
            .w(fit.size.width)
            .h(fit.size.height)
            .child(img(self.original.clone()).size_full())
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        for s in &strokes {
                            if s.points.is_empty() {
                                continue;
                            }
                            let [r, g, b, a] = s.color.to_be_bytes();
                            let a = if s.highlighter { a as f32 * 0.4 } else { a as f32 };
                            let color: Hsla =
                                gpui::Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a / 255. }.into();
                            let mut pb = gpui::PathBuilder::stroke(px((s.width * scale).max(1.)));
                            let at = |(x, y): (f32, f32)| point(bounds.origin.x + px(x * scale), bounds.origin.y + px(y * scale));
                            pb.move_to(at(s.points[0]));
                            if s.points.len() == 1 {
                                let (x, y) = s.points[0];
                                pb.line_to(at((x + 0.5, y + 0.5)));
                            }
                            for p in &s.points[1..] {
                                pb.line_to(at(*p));
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, color);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            );

        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(24.))
            .bg(alpha(th().main, 0.92))
            .child(toolbar)
            .child(
                div()
                    .id("zone-dessin")
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .cursor_crosshair()
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                // The picture is laid out from the last
                                // measured area: redraw once when it changes.
                                if area.get() != bounds {
                                    area.set(bounds);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(picture)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.pen_down(e, cx)))
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| this.pen_move(e, cx)))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.pen_up(cx)))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.pen_up(cx))),
            )
    }
}
