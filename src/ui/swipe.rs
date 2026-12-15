//! Tasks without a box: slide the row one way to mark it done, the other way
//! to send it to the bottom of its list. Box or slide, and which way does
//! what, are chosen in the settings and kept on this device.

use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use calepin::analysis;
use calepin::i18n::tr;
use calepin::store::Store;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, Div, InteractiveElement as _, IntoElement as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};

use super::super::theme::{alpha, icon, radius, round, th};
use super::{Calepin, button};

const META_STYLE: &str = "taches_style";
const META_SIDE: &str = "taches_sens";
const SLIDE: &str = "glisser";
const LEFT: &str = "gauche";

/// Read by every task row.
static SLIDING: AtomicBool = AtomicBool::new(false);
static DONE_LEFT: AtomicBool = AtomicBool::new(false);

/// Moved this far, the row is being slid (under it, it is a click).
const START: f32 = 6.;
/// Let go past this, the slide counts.
const COUNTS: f32 = 80.;
const FARTHEST: f32 = 140.;

pub(super) fn load(store: &Store) {
    SLIDING.store(store.meta(META_STYLE).as_deref() == Some(SLIDE), Ordering::Relaxed);
    DONE_LEFT.store(store.meta(META_SIDE).as_deref() == Some(LEFT), Ordering::Relaxed);
}

pub(super) fn on() -> bool {
    SLIDING.load(Ordering::Relaxed)
}

fn done_left() -> bool {
    DONE_LEFT.load(Ordering::Relaxed)
}

/// What a slide does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    /// Done, or to do again.
    Toggle,
    /// To the bottom of its list.
    Bottom,
}

pub(super) type OnSlide = Rc<dyn Fn(&mut Calepin, Act, &mut Window, &mut Context<Calepin>)>;

/// The row under the pointer, from the press to the release.
pub(super) struct Slide {
    key: SharedString,
    from: Point<Pixels>,
    dx: f32,
    moving: bool,
}

/// What sliding by `dx` means.
fn act_for(dx: f32, done_left: bool) -> Act {
    if (dx < 0.) == done_left { Act::Toggle } else { Act::Bottom }
}

/// How far the row follows the pointer: not at all where nothing awaits it.
fn follow(dx: f32, done_left: bool, can_bottom: bool) -> f32 {
    if act_for(dx, done_left) == Act::Bottom && !can_bottom { 0. } else { dx.clamp(-FARTHEST, FARTHEST) }
}

/// At the left of a task: its box or, for tasks that slide, a dot, then a check.
pub(super) fn task_mark(done: bool, k: f32) -> AnyElement {
    if !on() {
        return icon(if done { "square-check" } else { "square" }, 17. * k, if done { th().success } else { th().icon }).into_any_element();
    }
    if done {
        return icon("check", 17. * k, th().success).into_any_element();
    }
    div()
        .flex_none()
        .size(px(17. * k))
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(6. * k)).rounded(round()).bg(th().icon))
        .into_any_element()
}

impl Calepin {
    /// A task row that slides; `can_bottom`: its list has a bottom to go to.
    pub(super) fn slide_row(&self, key: impl Into<SharedString>, done: bool, can_bottom: bool, row: Stateful<Div>, act: OnSlide, cx: &mut Context<Self>) -> AnyElement {
        let key: SharedString = key.into();
        let held = self.slide.as_ref().filter(|s| s.key == key);
        let dx = held.filter(|s| s.moving).map_or(0., |s| follow(s.dx, done_left(), can_bottom));
        let k = self.task_scale();
        let held = held.is_some();
        let view = cx.entity();
        div()
            .relative()
            .overflow_hidden()
            .rounded(radius(8.))
            .when(dx != 0., |d| d.child(behind(dx, done, k)))
            .child(div().relative().left(px(dx)).when(dx != 0., |d| d.bg(th().surface).rounded(radius(8.))).child(row))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.slide = Some(Slide { key: key.clone(), from: e.position, dx: 0., moving: false });
                    cx.notify();
                }),
            )
            // While held, the pointer is followed wherever it goes.
            .when(held, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let v = view.clone();
                            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if phase.bubble() {
                                    v.update(cx, |this, cx| this.slide_to(e, cx));
                                }
                            });
                            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                                if !phase.bubble() || e.button != MouseButton::Left {
                                    return;
                                }
                                view.update(cx, |this, cx| {
                                    let Some(s) = this.slide.take() else { return };
                                    cx.notify();
                                    if !s.moving {
                                        return;
                                    }
                                    // A slide is not a click on the row.
                                    cx.stop_propagation();
                                    let dx = follow(s.dx, done_left(), can_bottom);
                                    if dx.abs() >= COUNTS {
                                        act(this, act_for(dx, done_left()), window, cx);
                                    }
                                });
                            });
                        },
                    )
                    .absolute()
                    .size_0(),
                )
            })
            .into_any_element()
    }

    fn slide_to(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        // Let go outside the window: forget it.
        if e.pressed_button != Some(MouseButton::Left) {
            self.slide = None;
            cx.notify();
            return;
        }
        let Some(s) = self.slide.as_mut() else { return };
        s.dx = f32::from(e.position.x - s.from.x);
        s.moving |= s.dx.abs() > START && s.dx.abs() > f32::from(e.position.y - s.from.y).abs();
        if s.moving {
            cx.notify();
        }
    }

    /// The action of a note's task.
    pub(super) fn slide_task(note_id: &str, line: usize) -> OnSlide {
        let id = note_id.to_string();
        Rc::new(move |this, act, window, cx| match act {
            Act::Toggle => this.toggle_task(&id, line, window, cx),
            Act::Bottom => this.task_to_bottom(&id, line, window, cx),
        })
    }

    /// The settings' part: box or slide, which way, and tasks to try it on.
    pub(super) fn task_style_setting(&self, cx: &mut Context<Self>) -> AnyElement {
        let choice = |id: &'static str, label: &'static str, selected: bool, key: &'static str, value: &'static str| {
            button(id, label, selected).on_click(cx.listener(move |this, _, _, cx| {
                let _ = this.store.set_meta(key, value);
                load(&this.store);
                cx.notify();
            }))
        };
        let line = || div().flex().flex_wrap().gap(px(8.));
        let left = done_left();
        let mut col = div().flex().flex_col().gap(px(10.)).child(
            line()
                .child(choice("taches-case", tr("Case à cocher", "Checkbox"), !on(), META_STYLE, "case"))
                .child(choice("taches-glisser", tr("Glisser la tâche", "Slide the task"), on(), META_STYLE, SLIDE)),
        );
        if on() {
            col = col.child(
                line()
                    .child(choice("sens-droite", tr("Fait à droite, au bas à gauche", "Done right, bottom left"), !left, META_SIDE, "droite"))
                    .child(choice("sens-gauche", tr("Fait à gauche, au bas à droite", "Done left, bottom right"), left, META_SIDE, LEFT)),
            );
        }
        let mut tries = div().flex().flex_col().gap(px(2.));
        for t in analysis::tasks(&self.slide_sample) {
            let at = t.line;
            let row = super::task_row(("tache-essai", at), &t, self.task_scale());
            let act: OnSlide = Rc::new(move |this, act, _, cx| {
                this.slide_sample = match act {
                    Act::Toggle => analysis::toggle_task(&this.slide_sample, at),
                    Act::Bottom => analysis::task_to_bottom(&this.slide_sample, at),
                };
                cx.notify();
            });
            tries = tries.child(self.task_item(format!("essai-{at}"), t.done, row, act, cx));
        }
        col.child(tries).into_any_element()
    }

    /// A task row as the settings want it: it slides, or a click checks it.
    pub(super) fn task_item(&self, key: impl Into<SharedString>, done: bool, row: Stateful<Div>, act: OnSlide, cx: &mut Context<Self>) -> AnyElement {
        if on() {
            self.slide_row(key, done, true, row, act, cx)
        } else {
            row.on_click(cx.listener(move |this, _, window, cx| act(this, Act::Toggle, window, cx))).into_any_element()
        }
    }
}

pub(super) fn sample() -> String {
    tr("- [ ] Appeler Julie\n- [ ] Acheter du pain\n- [ ] Arroser les plantes", "- [ ] Call Julie\n- [ ] Buy bread\n- [ ] Water the plants").to_string()
}

/// What shows where the row was: full color once letting go counts.
fn behind(dx: f32, done: bool, k: f32) -> Div {
    let (name, label, color) = match (act_for(dx, done_left()), done) {
        (Act::Toggle, false) => ("check", tr("Fait", "Done"), th().success),
        (Act::Toggle, true) => ("undo-2", tr("À faire", "To do"), th().warn),
        (Act::Bottom, _) => ("arrow-down-to-line", tr("Au bas", "Bottom"), th().accent),
    };
    let counts = dx.abs() >= COUNTS;
    let text = if !counts {
        color
    } else if th().ega {
        gpui::black()
    } else {
        gpui::white()
    };
    div()
        .absolute()
        .inset_0()
        .rounded(radius(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .when(dx < 0., |d| d.justify_end())
        .bg(if counts { color } else { alpha(color, 0.18) })
        .text_color(text)
        .text_size(px(13. * k))
        .child(icon(name, 15. * k, text))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_has_its_action() {
        assert_eq!(act_for(90., false), Act::Toggle);
        assert_eq!(act_for(-90., false), Act::Bottom);
        assert_eq!(act_for(90., true), Act::Bottom);
        assert_eq!(act_for(-90., true), Act::Toggle);
    }

    #[test]
    fn no_bottom_no_slide_that_way() {
        assert_eq!(follow(-90., false, false), 0.);
        assert_eq!(follow(90., false, false), 90.);
        assert_eq!(follow(500., false, true), FARTHEST);
    }
}
