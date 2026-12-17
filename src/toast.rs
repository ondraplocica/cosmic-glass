//! The kit's GlassToast (`glass-toast.tsx`): news that arrives over the page,
//! on the glass of every surface that opens over it. Each toast comes up from
//! 80% of its size on the spring Dialog's pane rises on, as it fades in, and
//! carries its words, an action such as Undo on a soft pill, and a close button.
//! They stand at the bottom centre, 16 px from the edge, the newest lowest.
//!
//! [`Toasts`] and [`Toast`] have the API of libcosmic's toaster: pushing a
//! toast returns the task that closes it when its time is up.
//!
//! Left out from the kit: the page leaning in as a toast arrives, the pile and
//! the list it opens into, and swiping a toast away.

use std::collections::VecDeque;
use std::rc::Rc;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::widget::{Operation, Widget};
use cosmic::iced::advanced::{Clipboard, Renderer as _, Shell, overlay, renderer};
use cosmic::iced::time::Instant;
use cosmic::iced::{Alignment, Background, Event, Length, Point, Rectangle, Size, Transformation, Vector, mouse, window};
use cosmic::widget::{self, button};
use cosmic::{Element, Renderer, Task, Theme};
use slotmap::{SlotMap, new_key_type};

use crate::Kit;
use crate::dialog::words;
use crate::glass::{self, Drop, Frame, Look};
use crate::motion::{self, Spring, springs};

/// The stack keeps this far from the window's edges.
const OFFSET: f32 = 16.0;
/// A toast is 22.5rem wide at most, and 10 px from the next.
const WIDTH: f32 = 360.0;
const GAP: f32 = 10.0;
/// `0 10px 30px rgb(0 0 0 / 0.1)`.
const DROP: Drop = Drop {
    y: 10.0,
    blur: 30.0,
    alpha: 0.1,
};

/// How long a toast stays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Duration {
    /// Five seconds.
    #[default]
    Short,
    /// Fifteen seconds.
    Long,
    Custom(std::time::Duration),
}

impl Duration {
    fn time(&self) -> std::time::Duration {
        match self {
            Self::Short => std::time::Duration::from_millis(5000),
            Self::Long => std::time::Duration::from_millis(15000),
            Self::Custom(duration) => *duration,
        }
    }
}

impl From<std::time::Duration> for Duration {
    fn from(value: std::time::Duration) -> Self {
        Self::Custom(value)
    }
}

/// What a toast's button does, such as Undo.
#[derive(Clone)]
pub struct Action<Message> {
    pub description: String,
    pub message: Rc<dyn Fn(ToastId) -> Message>,
}

impl<Message> std::fmt::Debug for Action<Message> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Action").field("description", &self.description).finish()
    }
}

/// One toast: what it says, an action, and how long it stays.
#[derive(Debug, Clone)]
pub struct Toast<Message> {
    message: String,
    action: Option<Action<Message>>,
    duration: Duration,
}

impl<Message> Toast<Message> {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            action: None,
            duration: Duration::default(),
        }
    }

    #[must_use]
    pub fn action(mut self, description: String, message: impl Fn(ToastId) -> Message + 'static) -> Self {
        self.action = Some(Action {
            description,
            message: Rc::new(message),
        });
        self
    }

    #[must_use]
    pub fn duration(mut self, duration: impl Into<Duration>) -> Self {
        self.duration = duration.into();
        self
    }
}

new_key_type! { pub struct ToastId; }

/// The toasts on show, oldest first, five at most.
#[derive(Debug, Clone)]
pub struct Toasts<Message> {
    toasts: SlotMap<ToastId, Toast<Message>>,
    queue: VecDeque<ToastId>,
    on_close: fn(ToastId) -> Message,
    limit: usize,
}

impl<Message: Clone + Send + 'static> Toasts<Message> {
    pub fn new(on_close: fn(ToastId) -> Message) -> Self {
        let limit = 5;
        Self {
            toasts: SlotMap::with_capacity_and_key(limit),
            queue: VecDeque::new(),
            on_close,
            limit,
        }
    }

    /// Shows `toast`; the task closes it once its time is up.
    pub fn push(&mut self, toast: Toast<Message>) -> Task<Message> {
        while self.toasts.len() >= self.limit {
            if let Some(oldest) = self.queue.pop_front() {
                self.toasts.remove(oldest);
            }
        }
        let time = toast.duration.time();
        let id = self.toasts.insert(toast);
        self.queue.push_back(id);
        let on_close = self.on_close;
        cosmic::task::future(async move {
            tokio::time::sleep(time).await;
            on_close(id)
        })
    }

    pub fn remove(&mut self, id: ToastId) {
        self.toasts.remove(id);
        if let Some(at) = self.queue.iter().position(|key| *key == id) {
            self.queue.remove(at);
        }
    }

}

impl<Message> Toasts<Message> {
    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }
}

/// `content`, with `toasts` over it at the bottom centre of the window.
pub fn toaster<'a, Message: Clone + 'static>(
    kit: &Kit,
    toasts: &'a Toasts<Message>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let ink = crate::dialog::ink(kit);
    let mut look = Look::pane(&kit.palette);
    look.drops = [Some(DROP), None, None];
    let radius = f32::from(kit.radius.toast);
    let soft = kit.palette.text.iced(0.10);
    let softer = kit.palette.text.iced(0.15);
    let pill = move |fill: cosmic::iced::Color| button::Style {
        background: Some(Background::Color(fill)),
        border_radius: 16.0.into(),
        text_color: Some(ink),
        icon_color: Some(ink),
        ..button::Style::new()
    };

    let toast = |(id, toast): (ToastId, &'a Toast<Message>)| -> Element<'a, Message> {
        let mut row = widget::row::with_capacity(3)
            .align_y(Alignment::Center)
            .spacing(12)
            .push(words(&toast.message, 14.0, 19.0, ink, true).width(Length::Fill));
        if let Some(action) = &toast.action {
            row = row.push(
                widget::button::custom(words(&action.description, 13.0, 16.0, ink, true))
                    .padding([8, 14])
                    .height(Length::Fixed(32.0))
                    .on_press((action.message)(id))
                    .class(cosmic::theme::Button::Custom {
                        active: Box::new(move |_, _| pill(soft)),
                        disabled: Box::new(move |_| pill(soft)),
                        hovered: Box::new(move |_, _| pill(softer)),
                        pressed: Box::new(move |_, _| pill(softer)),
                    }),
            );
        }
        let mut faint = ink;
        faint.a *= 0.7;
        row = row.push(
            widget::button::custom(widget::icon::from_name("window-close-symbolic").size(16).icon())
                .padding(8)
                .on_press((toasts.on_close)(id))
                .class(cosmic::theme::Button::Custom {
                    active: Box::new(move |_, _| button::Style {
                        icon_color: Some(faint),
                        ..button::Style::new()
                    }),
                    disabled: Box::new(move |_| button::Style::new()),
                    hovered: Box::new(move |_, _| pill(soft)),
                    pressed: Box::new(move |_, _| pill(softer)),
                }),
        );
        Element::new(Rise {
            content: widget::container(row).padding([12, 12, 12, 16]).width(Length::Fill).into(),
            look,
            radius,
            reduce: kit.motion.reduce,
            pace: kit.pace(),
        })
    };

    let stack = toasts
        .queue
        .iter()
        .filter_map(|id| Some((*id, toasts.toasts.get(*id)?)))
        .map(toast)
        .fold(widget::column::with_capacity(toasts.queue.len()).spacing(GAP), |col, t| col.push(t))
        .width(Length::Fixed(WIDTH));

    Element::new(Toaster {
        content: content.into(),
        stack: stack.into(),
        empty: toasts.is_empty(),
    })
}

/// A surface that comes up from `toast::FROM` of its size on a spring as it
/// fades in, on the glass under it.
struct Rise<'a, Message> {
    content: Element<'a, Message>,
    look: Look,
    radius: f32,
    reduce: bool,
    pace: f32,
}

struct RiseState {
    id: u64,
    rise: Spring,
    age: f32,
    last: Option<Instant>,
    started: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Rise<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RiseState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(RiseState {
            id: glass::new_id(),
            rise: Spring::default(),
            age: 0.0,
            last: None,
            started: false,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(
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
        self.content.as_widget_mut().update(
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
            let state = tree.state.downcast_mut::<RiseState>();
            if self.reduce {
                state.rise.snap(1.0);
                state.age = motion::toast::FADE;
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
                let moving = state.rise.step(1.0, springs::RISE, dt);
                if moving || state.age < motion::toast::FADE {
                    state.last = Some(*now);
                    shell.request_redraw();
                } else {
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
        self.content.as_widget().mouse_interaction(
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
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<RiseState>();
        if !state.started {
            return;
        }
        let bounds = layout.bounds();
        let opacity = motion::ease_out(state.age / motion::toast::FADE);
        let scale = motion::toast::FROM + (1.0 - motion::toast::FROM) * state.rise.x;
        let center = bounds.center();
        let mut frame = Frame::still(
            &self.look,
            [bounds.x, bounds.y, bounds.width, bounds.height],
            Some([self.radius * scale; 4]),
        );
        frame.half = [bounds.width / 2.0 * scale, bounds.height / 2.0 * scale];
        frame.opacity = opacity;
        glass::draw(renderer, state.id, self.look, frame, viewport);
        let [x, y, width, height] = frame.canvas;
        renderer.with_layer(Rectangle { x, y, width, height }, |renderer| {
            let grow = Transformation::translate(center.x, center.y)
                * Transformation::scale(scale)
                * Transformation::translate(-center.x, -center.y);
            renderer.with_transformation(grow, |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout.children().next().unwrap(),
                    cursor,
                    viewport,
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

/// Content, with the stack of toasts in an overlay over the window.
struct Toaster<'a, Message> {
    content: Element<'a, Message>,
    stack: Element<'a, Message>,
    empty: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Toaster<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.stack)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.content, &mut self.stack]);
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget()
            .draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let (content_tree, stack_tree) = tree.children.split_at_mut(1);
        let content = self
            .content
            .as_widget_mut()
            .overlay(&mut content_tree[0], layout, renderer, viewport, translation);
        if self.empty {
            return content;
        }
        // The content's own overlays (menus, popovers) stay with the toasts.
        let stack = overlay::Element::new(Box::new(Stack {
            tree: &mut stack_tree[0],
            stack: &mut self.stack,
        }));
        Some(match content {
            Some(content) => overlay::Group::with_children(vec![content, stack]).overlay(),
            None => stack,
        })
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        dnd_rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        self.content
            .as_widget()
            .drag_destinations(&tree.children[0], layout, renderer, dnd_rectangles);
    }
}

impl<'a, Message: 'a> From<Toaster<'a, Message>> for Element<'a, Message> {
    fn from(toaster: Toaster<'a, Message>) -> Self {
        Element::new(toaster)
    }
}

struct Stack<'a, 'b, Message> {
    tree: &'b mut Tree,
    stack: &'b mut Element<'a, Message>,
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Stack<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let room = Size::new((bounds.width - 2.0 * OFFSET).max(0.0), bounds.height);
        let node = self
            .stack
            .as_widget_mut()
            .layout(self.tree, renderer, &layout::Limits::new(Size::ZERO, room));
        let size = node.size();
        node.move_to(Point::new(
            ((bounds.width - size.width) / 2.0).round(),
            (bounds.height - size.height - OFFSET).round(),
        ))
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor) {
        let bounds = layout.bounds();
        self.stack
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        self.stack
            .as_widget_mut()
            .update(self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds);
    }

    fn mouse_interaction(&self, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        let bounds = layout.bounds();
        self.stack
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &bounds, renderer)
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.stack.as_widget_mut().operate(self.tree, layout, renderer, operation);
    }
}
