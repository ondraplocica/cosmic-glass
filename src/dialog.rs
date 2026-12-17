//! The kit's GlassDialog (`glass-dialog.tsx`): a pane of glass that rises over
//! the whole window. The window dims and waits behind it; the pane comes up in
//! the middle, a little past its size, then settles, and bends the window it
//! covers (undimmed: the glass pictures the page as it is, not its dim).
//!
//! It is laid out as Apple's alerts are: the title and the message lead, 22 px
//! in from the edge; the buttons are 48 px capsules 14 px in, side by side and
//! of one width with the main one last, or stacked when there are three, the
//! main one on top; the pane's corners are the buttons' grown by the room
//! around them (38 px).
//!
//! [`dialog`] has the API of libcosmic's `widget::dialog()`, so an app's
//! `Application::dialog` can return it as it is; its buttons are [`quiet`],
//! [`solid`] and [`destructive`].

use std::borrow::Cow;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::widget::{Operation, Widget};
use cosmic::iced::advanced::{Clipboard, Renderer as _, Shell, overlay, renderer};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::time::Instant;
use cosmic::iced::widget::text::LineHeight;
use cosmic::iced::{Background, Event, Length, Pixels, Rectangle, Size, Transformation, Vector, mouse, window};
use cosmic::widget::{self, button};
use cosmic::{Element, Renderer, Theme};

use crate::glass::{self, CARD_DROPS, Drop, Frame, Line, Look};
use crate::motion::{self, Spring, springs};
use crate::{Color, Kit};

/// A dialog leaves room for a form (28rem); an alert is narrower (20rem).
pub const WIDTH: f32 = 448.0;
pub const ALERT_WIDTH: f32 = 320.0;
/// The pane keeps this far from the window's edges.
const MARGIN: f32 = 16.0;
/// The pane's padding: the buttons sit 14 px in, the words 8 px further.
const PAD_TOP: f32 = 23.0;
const PAD_EDGE: f32 = 14.0;
const WORDS_IN: f32 = 8.0;
/// Between the title, the message and each control.
const GAP: f32 = 16.0;
/// The buttons: 48 px capsules 10 px apart, 10 px further from the words above.
const BUTTON_HEIGHT: f32 = 48.0;
const BUTTON_GAP: f32 = 10.0;
/// The pane stands off the page: a deeper shadow than a card's, under it.
const PANE_DROP: Drop = Drop {
    y: 28.0,
    blur: 70.0,
    alpha: 0.16,
};

/// A dialog, built as libcosmic's is.
pub struct Dialog<'a, Message> {
    kit: Kit,
    title: Option<Cow<'a, str>>,
    icon: Option<Element<'a, Message>>,
    body: Option<Cow<'a, str>>,
    controls: Vec<Element<'a, Message>>,
    note: Option<Cow<'a, str>>,
    primary_action: Option<Element<'a, Message>>,
    secondary_action: Option<Element<'a, Message>>,
    tertiary_action: Option<Element<'a, Message>>,
    width: Option<Length>,
    height: Option<Length>,
    max_width: Option<f32>,
    max_height: Option<f32>,
    alert: bool,
}

/// A dialog in the kit's glass, with the tokens of the page's tone.
pub fn dialog<'a, Message>(kit: &Kit) -> Dialog<'a, Message> {
    Dialog {
        kit: kit.clone(),
        title: None,
        icon: None,
        body: None,
        controls: Vec::new(),
        note: None,
        primary_action: None,
        secondary_action: None,
        tertiary_action: None,
        width: None,
        height: None,
        max_width: None,
        max_height: None,
        alert: false,
    }
}

impl<'a, Message> Dialog<'a, Message> {
    /// What happened, in two lines at most.
    pub fn title(mut self, title: impl Into<Cow<'a, str>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// An icon over the title, at its leading edge, in a 48 px circle.
    pub fn icon(mut self, icon: impl Into<Element<'a, Message>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// What the title cannot say. Long messages scroll.
    pub fn body(mut self, body: impl Into<Cow<'a, str>>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    /// A line under the controls, such as why the main action is off ("A
    /// file with this name already exists"). Where libcosmic's dialogs put
    /// such words in the tertiary action, the kit's has no room: its third
    /// action is a button. A later note replaces an earlier one.
    pub fn note(mut self, note: impl Into<Cow<'a, str>>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The main action: last in the row, or on top of a stack.
    pub fn primary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.primary_action = Some(button.into());
        self
    }

    /// Cancel: first in the row, or at the bottom of a stack.
    pub fn secondary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.secondary_action = Some(button.into());
        self
    }

    pub fn tertiary_action(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.tertiary_action = Some(button.into());
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = Some(height.into());
        self
    }

    pub fn max_width(mut self, max_width: impl Into<Pixels>) -> Self {
        self.max_width = Some(max_width.into().0);
        self
    }

    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = Some(max_height.into().0);
        self
    }

    /// A question that must be answered: the narrower pane.
    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    /// libcosmic's flag for a dialog drawn over the app; a glass dialog always is.
    pub fn is_overlay(self, _is_overlay: bool) -> Self {
        self
    }
}

/// The colour of words on the kit's glass.
pub(crate) fn ink(kit: &Kit) -> cosmic::iced::Color {
    kit.palette.text.into()
}

pub(crate) fn words<'a>(
    content: impl Into<Cow<'a, str>>,
    size: f32,
    line: f32,
    color: cosmic::iced::Color,
    strong: bool,
) -> widget::Text<'a, Theme> {
    let mut text = widget::text(content.into())
        .size(size)
        .line_height(LineHeight::Absolute(line.into()))
        .class(cosmic::theme::Text::Color(color));
    if strong {
        text = text.font(cosmic::font::semibold());
    }
    text
}

impl<'a, Message: Clone + 'static> From<Dialog<'a, Message>> for Element<'a, Message> {
    fn from(dialog: Dialog<'a, Message>) -> Self {
        let kit = dialog.kit;
        let ink = ink(&kit);

        let mut words_col = widget::column::with_capacity(4 + dialog.controls.len());
        let mut above = false;
        if let Some(icon) = dialog.icon {
            let well = kit.palette.text.iced(0.08);
            words_col = words_col.push(
                widget::container(icon)
                    .center(Length::Fixed(48.0))
                    .class(cosmic::theme::Container::custom(move |_| widget::container::Style {
                        background: Some(Background::Color(well)),
                        border: cosmic::iced::Border {
                            radius: 24.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })),
            );
            // The icon sits 4 px closer to the title than the gap.
            words_col = words_col.push(widget::space::vertical().height(Length::Fixed(GAP - 4.0)));
        }
        if let Some(title) = dialog.title {
            words_col = words_col.push(words(title, 17.0, 22.0, ink, true).width(Length::Fill));
            above = true;
        }
        if let Some(body) = dialog.body {
            if above {
                // The message hugs the title: the gap less 10 px.
                words_col = words_col.push(widget::space::vertical().height(Length::Fixed(GAP - 10.0)));
            }
            let mut muted = ink;
            muted.a *= 0.7;
            words_col = words_col.push(
                widget::container(widget::scrollable(words(body, 15.0, 20.0, muted, false).width(Length::Fill)))
                    .max_height(300.0),
            );
            above = true;
        }
        for control in dialog.controls {
            if above {
                words_col = words_col.push(widget::space::vertical().height(Length::Fixed(GAP)));
            }
            words_col = words_col.push(control);
            above = true;
        }
        if let Some(note) = dialog.note {
            if above {
                words_col = words_col.push(widget::space::vertical().height(Length::Fixed(GAP - 8.0)));
            }
            let mut muted = ink;
            muted.a *= 0.7;
            words_col = words_col.push(words(note, 13.0, 18.0, muted, false).width(Length::Fill));
            above = true;
        }

        // The answers, written as a row is read: Cancel first, the main action last.
        let mut answers: Vec<Element<'a, Message>> = [dialog.tertiary_action, dialog.secondary_action, dialog.primary_action]
            .into_iter()
            .flatten()
            .collect();
        let footer: Option<Element<'a, Message>> = match answers.len() {
            0 => None,
            1 | 2 => Some(
                widget::row::with_children(answers)
                    .spacing(BUTTON_GAP)
                    .width(Length::Fill)
                    .into(),
            ),
            _ => {
                // Three stack: the main one on top, Cancel at the bottom.
                answers.reverse();
                Some(
                    widget::column::with_children(answers)
                        .spacing(BUTTON_GAP)
                        .width(Length::Fill)
                        .into(),
                )
            }
        };

        let mut pane = widget::column::with_capacity(3)
            .push(widget::container(words_col).padding([0.0, WORDS_IN]).width(Length::Fill));
        if let Some(footer) = footer {
            if above {
                pane = pane.push(widget::space::vertical().height(Length::Fixed(GAP + 10.0)));
            }
            pane = pane.push(footer);
        }

        let width = dialog
            .width
            .unwrap_or(Length::Fixed(if dialog.alert { ALERT_WIDTH } else { WIDTH }));
        let mut pane = widget::container(pane)
            .padding([PAD_TOP, PAD_EDGE, PAD_EDGE, PAD_EDGE])
            .width(width);
        if let Some(height) = dialog.height {
            pane = pane.height(height);
        }
        if let Some(max_width) = dialog.max_width {
            pane = pane.max_width(max_width);
        }
        if let Some(max_height) = dialog.max_height {
            pane = pane.max_height(max_height);
        }

        let mut look = Look::pane(&kit.palette);
        if kit.dark {
            // The card's faint black outline on the very edge of dark glass.
            look.outline = Some(Line {
                color: Color::rgb(0, 0, 0),
                alpha: 0.17,
                width: 0.1,
            });
        }
        look.drops = [CARD_DROPS[0], CARD_DROPS[1], Some(PANE_DROP)];

        Element::new(Modal {
            pane: pane.into(),
            look,
            radius: f32::from(kit.radius.dialog),
            reduce: kit.motion.reduce,
            pace: kit.pace(),
        })
    }
}

/// The kit's three answers, as their looks: Cancel and every other answer
/// (`Quiet`), the main action (`Solid`), and words of a loss the user didn't
/// set out to make (`Destructive`, red on the quiet button). Confirming a loss
/// the user chose, such as emptying the trash, is `Solid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Quiet,
    Solid,
    Destructive,
}

/// A dialog's button: a 48 px capsule as wide as its share of the row.
pub fn answer<'a, Message: Clone + 'a>(kit: &Kit, label: impl Into<Cow<'a, str>>, look: Answer) -> button::Button<'a, Message> {
    let dark = kit.dark;
    let ink = kit.palette.text;
    let (fill, letters): (cosmic::iced::Color, cosmic::iced::Color) = match look {
        Answer::Quiet => (ink.iced(0.10), ink.into()),
        Answer::Solid => (kit.palette.dialog_primary.into(), cosmic::iced::Color::WHITE),
        Answer::Destructive => (
            if dark {
                cosmic::iced::Color::from_rgba(1.0, 1.0, 1.0, 0.10)
            } else {
                Color::rgb(0x17, 0x17, 0x17).iced(0.10)
            },
            kit.palette.destructive.into(),
        ),
    };
    let hovered = move |fill: cosmic::iced::Color| match look {
        // A little darker on a light page, a little brighter on a dark one.
        Answer::Solid if dark => scale_rgb(fill, 1.1),
        Answer::Solid => scale_rgb(fill, 0.95),
        // The soft fill goes from 10% to 15%.
        Answer::Quiet | Answer::Destructive => cosmic::iced::Color { a: fill.a * 1.5, ..fill },
    };
    let style = move |fill: cosmic::iced::Color, words: cosmic::iced::Color| button::Style {
        background: Some(Background::Color(fill)),
        border_radius: (BUTTON_HEIGHT / 2.0).into(),
        text_color: Some(words),
        icon_color: Some(words),
        ..button::Style::new()
    };
    let faded = |c: cosmic::iced::Color| cosmic::iced::Color { a: c.a * 0.4, ..c };

    let label = words(label, 15.0, 20.0, letters, true)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);
    widget::button::custom(widget::container(label).center(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(BUTTON_HEIGHT))
        .padding([0, 20])
        .class(cosmic::theme::Button::Custom {
            active: Box::new(move |_, _| style(fill, letters)),
            disabled: Box::new(move |_| style(faded(fill), faded(letters))),
            hovered: Box::new(move |_, _| style(hovered(fill), letters)),
            pressed: Box::new(move |_, _| style(hovered(fill), letters)),
        })
}

/// Cancel, and every answer that is neither the main one nor a loss.
pub fn quiet<'a, Message: Clone + 'a>(kit: &Kit, label: impl Into<Cow<'a, str>>) -> button::Button<'a, Message> {
    answer(kit, label, Answer::Quiet)
}

/// The main action.
pub fn solid<'a, Message: Clone + 'a>(kit: &Kit, label: impl Into<Cow<'a, str>>) -> button::Button<'a, Message> {
    answer(kit, label, Answer::Solid)
}

/// A loss the user didn't set out to make ("Don't save").
pub fn destructive<'a, Message: Clone + 'a>(kit: &Kit, label: impl Into<Cow<'a, str>>) -> button::Button<'a, Message> {
    answer(kit, label, Answer::Destructive)
}

fn scale_rgb(c: cosmic::iced::Color, k: f32) -> cosmic::iced::Color {
    cosmic::iced::Color {
        r: (c.r * k).min(1.0),
        g: (c.g * k).min(1.0),
        b: (c.b * k).min(1.0),
        a: c.a,
    }
}

/// The pane over the dimmed window.
struct Modal<'a, Message> {
    pane: Element<'a, Message>,
    look: Look,
    radius: f32,
    reduce: bool,
    pace: f32,
}

struct State {
    id: u64,
    rise: Spring,
    /// Seconds since the pane began to rise.
    age: f32,
    last: Option<Instant>,
    started: bool,
}

impl State {
    fn moving(&self) -> bool {
        self.age < motion::dialog::FADE || (self.rise.x - 1.0).abs() > 1e-3 || self.rise.v.abs() > 1e-3
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Modal<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            id: glass::new_id(),
            rise: Spring::default(),
            age: 0.0,
            last: None,
            started: false,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.pane)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.pane));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        let room = Size::new(
            (size.width - 2.0 * MARGIN).max(0.0),
            (size.height - 2.0 * MARGIN).max(0.0),
        );
        let pane = self
            .pane
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, room));
        let at = cosmic::iced::Point::new(
            ((size.width - pane.size().width) / 2.0).round(),
            ((size.height - pane.size().height) / 2.0).round(),
        );
        layout::Node::with_children(size, vec![pane.move_to(at)])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.pane.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.pane.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<State>();
            if self.reduce {
                state.rise.snap(1.0);
                state.age = motion::dialog::FADE;
                state.started = true;
                return;
            }
            if !state.started {
                state.started = true;
                state.last = Some(*now);
                shell.request_redraw();
                return;
            }
            if let Some(last) = state.last {
                let dt = now.saturating_duration_since(last).as_secs_f32().min(1.0 / 20.0) * self.pace;
                state.age += dt;
                state.rise.step(1.0, springs::RISE, dt);
                if state.moving() {
                    state.last = Some(*now);
                    shell.request_redraw();
                } else {
                    state.rise.snap(1.0);
                    state.last = None;
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.pane.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let window = layout.bounds();
        let pane_layout = layout.children().next().unwrap();
        let pane = pane_layout.bounds();
        let (opacity, scale) = if state.started {
            (
                motion::ease_out(state.age / motion::dialog::FADE),
                motion::dialog::FROM + (1.0 - motion::dialog::FROM) * state.rise.x,
            )
        } else {
            (0.0, motion::dialog::FROM)
        };
        if opacity <= 0.0 {
            return;
        }
        let center = pane.center();
        // The glass covers the whole window: it dims what lies around the pane.
        let frame = Frame {
            center: [center.x, center.y],
            half: [pane.width / 2.0 * scale, pane.height / 2.0 * scale],
            rest_height: pane.height * scale,
            corners: Some([self.radius * scale; 4]),
            canvas: [window.x, window.y, window.width, window.height],
            press: 0.0,
            pointer: None,
            opacity,
            dim: motion::dialog::DIM,
        };
        glass::draw(renderer, state.id, self.look, frame, &window);
        renderer.with_layer(window, |renderer| {
            let grow = Transformation::translate(center.x, center.y)
                * Transformation::scale(scale)
                * Transformation::translate(-center.x, -center.y);
            renderer.with_transformation(grow, |renderer| {
                self.pane.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    pane_layout,
                    cursor,
                    &window,
                );
            });
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.pane.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}
