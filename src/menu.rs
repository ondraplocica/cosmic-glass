//! The kit's GlassMenu (`glass-menu.tsx`, `glass-popup.tsx` with `opening: 'grow'`):
//! a menu its button grows into. Pressed, the button's outline is thrown towards
//! where the menu lies, swells into it, lands a little past it and settles; its
//! clear glass gives way to the glass of every surface that opens over the page,
//! and the items come into focus under it. Closing, it shrinks back into the
//! button. A right-click menu has no button: it grows from the pointer.
//!
//! [`menu_button`] puts a menu on a trigger; [`context_menu`] on the right click
//! of any content. Both draw the menu inside the window, so it is real glass
//! over what the window shows. Submenus open beside their row on the same glass.
//!
//! Rows are 40 px with 16 px corners, 14 px in; the surface has 6 px of padding,
//! 24 px corners and is at least 176 px wide. Shortcuts sit at the row's end at
//! half strength, separators are hairlines at 15%.
//!
//! Left out from the kit: typeahead, radio groups and group labels, and the
//! light a press lets into the glass.

use std::time::Instant;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::svg::{self, Renderer as _, Svg};
use cosmic::iced::advanced::text::{self, Paragraph as _, Renderer as _};
use cosmic::iced::advanced::widget::tree::{self, Tree};
use cosmic::iced::advanced::widget::{Operation, Widget};
use cosmic::iced::advanced::{Clipboard, Renderer as _, Shell, overlay, renderer};
use cosmic::iced::alignment::Vertical;
use cosmic::iced::font::Weight;
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::{Background, Border, Event, Font, Length, Point, Rectangle, Size, Transformation, Vector, mouse, window};
use cosmic::{Element, Renderer, Theme};

use crate::Kit;
use crate::glass::{self, Drop, Frame, Look};
use crate::motion::{self, Spring, Tuning, menu as m, smooth};

const ROW: f32 = 40.0;
const ROW_IN: f32 = 14.0;
const PAD: f32 = 6.0;
const MIN_WIDTH: f32 = 176.0;
/// A separator: a hairline with 4 px either side.
const DIVIDER: f32 = 9.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 10.0;
/// Room before a shortcut, and before a check or a submenu's arrow.
const SHORTCUT_GAP: f32 = 24.0;
const MARK_GAP: f32 = 16.0;
const LABEL_SIZE: f32 = 15.0;
const SHORTCUT_SIZE: f32 = 13.0;
/// The menu lies 8 px from its button; a submenu 8 px clear of its menu, its
/// first row level with the row that opened it.
const SIDE_OFFSET: f32 = 8.0;
const SUB_OFFSET: f32 = 8.0;
/// Menus keep this far from the window's edges.
const MARGIN: f32 = 8.0;
/// A right-click menu grows from a box this big about the pointer.
const POINTER_BOX: f32 = 24.0;
/// The content shows this much larger than it is, from the edge by the button,
/// and settles to its size from this share of the way.
const CONTENT_ZOOM: f32 = 0.22;
const CONTENT_ZOOM_FROM: f32 = 0.45;

/// One thing in a menu.
#[derive(Debug, Clone)]
pub enum Item<Message> {
    Action(Action<Message>),
    /// A submenu.
    Folder(String, Vec<Item<Message>>),
    Divider,
}

/// A row that does something when chosen.
#[derive(Debug, Clone)]
pub struct Action<Message> {
    pub label: String,
    pub icon: Option<svg::Handle>,
    /// The keys that do the same, shown at the row's end.
    pub shortcut: String,
    /// `Some`: an option that is on or off, with a check at the end when on.
    pub checked: Option<bool>,
    pub enabled: bool,
    /// Paints the row red.
    pub destructive: bool,
    pub message: Message,
}

impl<Message> Item<Message> {
    pub fn action(label: impl Into<String>, message: Message) -> Self {
        Self::Action(Action {
            label: label.into(),
            icon: None,
            shortcut: String::new(),
            checked: None,
            enabled: true,
            destructive: false,
            message,
        })
    }

    pub fn folder(label: impl Into<String>, items: Vec<Item<Message>>) -> Self {
        Self::Folder(label.into(), items)
    }

    fn with(mut self, f: impl FnOnce(&mut Action<Message>)) -> Self {
        if let Self::Action(action) = &mut self {
            f(action);
        }
        self
    }

    pub fn shortcut(self, shortcut: impl Into<String>) -> Self {
        let shortcut = shortcut.into();
        self.with(|a| a.shortcut = shortcut)
    }

    pub fn checked(self, checked: bool) -> Self {
        self.with(|a| a.checked = Some(checked))
    }

    pub fn enabled(self, enabled: bool) -> Self {
        self.with(|a| a.enabled = enabled)
    }

    pub fn destructive(self, destructive: bool) -> Self {
        self.with(|a| a.destructive = destructive)
    }

    /// An icon from the icon theme, before the label.
    pub fn icon(self, name: &str) -> Self {
        let icon = icon(name);
        self.with(|a| a.icon = icon)
    }

    fn enabled_row(&self) -> bool {
        match self {
            Self::Action(a) => a.enabled,
            Self::Folder(_, items) => !items.is_empty(),
            Self::Divider => false,
        }
    }
}

/// A symbolic icon from the icon theme, as an SVG to draw.
pub fn icon(name: &str) -> Option<svg::Handle> {
    cosmic::widget::icon::from_name(name)
        .size(16)
        .symbolic(true)
        .path()
        .map(svg::Handle::from_path)
}

/// The items worth drawing: no separator at either end, nor two in a row.
fn tidy<Message>(items: &[Item<Message>]) -> Vec<usize> {
    let mut rows: Vec<usize> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let divider = matches!(item, Item::Divider);
        if divider && rows.last().is_none_or(|&j| matches!(items[j], Item::Divider)) {
            continue;
        }
        rows.push(i);
    }
    while rows.last().is_some_and(|&j| matches!(items[j], Item::Divider)) {
        rows.pop();
    }
    rows
}

fn label_font() -> Font {
    Font {
        weight: Weight::Medium,
        ..cosmic::font::default()
    }
}

fn text_width(_renderer: &Renderer, content: &str, size: f32, font: Font) -> f32 {
    let paragraph = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
        ellipsize: text::Ellipsize::None,
    });
    paragraph.min_width()
}

/// A menu laid out: its size, and each drawn item's index and box (from the
/// surface's top left).
#[derive(Debug, Clone, Default)]
struct Sheet {
    size: Size,
    rows: Vec<(usize, Rectangle)>,
}

fn sheet<Message>(renderer: &Renderer, items: &[Item<Message>]) -> Sheet {
    let mut widest: f32 = 0.0;
    let mut y = PAD;
    let mut rows = Vec::new();
    for i in tidy(items) {
        let (height, width) = match &items[i] {
            Item::Divider => (DIVIDER, 0.0),
            Item::Action(a) => {
                let mut w = 2.0 * ROW_IN + text_width(renderer, &a.label, LABEL_SIZE, label_font());
                if a.icon.is_some() {
                    w += ICON + ICON_GAP;
                }
                if !a.shortcut.is_empty() {
                    w += SHORTCUT_GAP + text_width(renderer, &a.shortcut, SHORTCUT_SIZE, cosmic::font::default());
                }
                if a.checked.is_some() {
                    w += MARK_GAP + ICON;
                }
                (ROW, w)
            }
            Item::Folder(label, _) => (
                ROW,
                2.0 * ROW_IN + text_width(renderer, label, LABEL_SIZE, label_font()) + MARK_GAP + ICON,
            ),
        };
        widest = widest.max(width);
        rows.push((i, Rectangle::new(Point::new(PAD, y), Size::new(0.0, height))));
        y += height;
    }
    let width = (widest + 2.0 * PAD).max(MIN_WIDTH).ceil();
    for (_, row) in &mut rows {
        row.width = width - 2.0 * PAD;
    }
    Sheet {
        size: Size::new(width, y + PAD),
        rows,
    }
}

/// Where a menu came from: a button's box, or the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Origin {
    Button { align_end: bool },
    Pointer,
}

/// A menu's motion and what is under the pointer or the keys. Shared by the
/// button and the right-click menu.
struct State {
    glass: u64,
    sub_glass: u64,
    /// Asked to be open; shown while open or on its way back in.
    open: bool,
    shown: bool,
    origin: Origin,
    /// The box it grows out of, in the window.
    anchor: Rectangle,
    grow: Spring,
    edge_along: Spring,
    size_along: Spring,
    edge_across: Spring,
    size_across: Spring,
    /// Seconds since closing began, and how much of the content showed then.
    closing: f32,
    fade_from: f32,
    last: Option<Instant>,
    hover: Option<usize>,
    sub: Option<usize>,
    sub_age: f32,
    sub_hover: Option<usize>,
    /// The keys are in the submenu.
    in_sub: bool,
    scroll: f32,
    /// Laid out by the overlay: the menu and its submenu, in the window.
    menu: Rectangle,
    rows: Vec<(usize, Rectangle)>,
    sub_box: Rectangle,
    sub_rows: Vec<(usize, Rectangle)>,
    sub_left: bool,
}

impl State {
    fn new() -> Self {
        Self {
            glass: glass::new_id(),
            sub_glass: glass::new_id(),
            open: false,
            shown: false,
            origin: Origin::Pointer,
            anchor: Rectangle::default(),
            grow: Spring::default(),
            edge_along: Spring::default(),
            size_along: Spring::default(),
            edge_across: Spring::default(),
            size_across: Spring::default(),
            closing: 0.0,
            fade_from: 1.0,
            last: None,
            hover: None,
            sub: None,
            sub_age: 0.0,
            sub_hover: None,
            in_sub: false,
            scroll: 0.0,
            menu: Rectangle::default(),
            rows: Vec::new(),
            sub_box: Rectangle::default(),
            sub_rows: Vec::new(),
            sub_left: false,
        }
    }

    fn open_at(&mut self, anchor: Rectangle, origin: Origin) {
        if !self.shown {
            for s in [
                &mut self.grow,
                &mut self.edge_along,
                &mut self.size_along,
                &mut self.edge_across,
                &mut self.size_across,
            ] {
                *s = Spring::default();
            }
            self.scroll = 0.0;
        }
        self.open = true;
        self.shown = true;
        self.origin = origin;
        self.anchor = anchor;
        self.hover = None;
        self.sub = None;
        self.sub_hover = None;
        self.in_sub = false;
        self.last = Some(Instant::now());
    }

    fn close(&mut self) {
        if self.open {
            self.fade_from = self.content();
            self.closing = 0.0;
            self.open = false;
            self.sub = None;
            self.last = Some(Instant::now());
        }
    }

    /// How much of the content shows (0-1).
    fn content(&self) -> f32 {
        if self.open {
            smooth(m::CONTENT_FROM, m::CONTENT_TO, self.grow.x)
        } else {
            self.fade_from * (1.0 - self.closing / m::CLOSE_FADE).clamp(0.0, 1.0)
        }
    }

    /// Steps the motion by `dt` seconds; true while anything still moves.
    fn step(&mut self, dt: f32, reduce: bool) -> bool {
        let goal = if self.open { 1.0 } else { 0.0 };
        if reduce {
            for s in [
                &mut self.grow,
                &mut self.edge_along,
                &mut self.size_along,
                &mut self.edge_across,
                &mut self.size_across,
            ] {
                s.snap(goal);
            }
            self.sub_age = m::SUB_FADE;
            self.closing = m::CLOSE_FADE;
            if !self.open {
                self.shown = false;
            }
            return false;
        }
        let spring = if self.open {
            Tuning::period(m::OPEN, m::OPEN_BOUNCE)
        } else {
            Tuning::period(m::CLOSE, m::CLOSE_BOUNCE)
        };
        let own = |period: f32, bounce: f32| if goal > 0.5 { Tuning::period(period, bounce) } else { spring };
        let mut moving = self.grow.step(goal, spring, dt);
        moving |= self.edge_along.step(goal, own(m::REACH, m::REACH_BOUNCE), dt);
        moving |= self.size_along.step(goal, own(m::SIZE, m::SIZE_BOUNCE), dt);
        moving |= self.edge_across.step(goal, own(m::REACH_ACROSS, m::REACH_ACROSS_BOUNCE), dt);
        moving |= self.size_across.step(goal, own(m::SIZE_ACROSS, m::SIZE_ACROSS_BOUNCE), dt);
        if self.sub.is_some() && self.sub_age < m::SUB_FADE {
            self.sub_age += dt;
            moving = true;
        }
        if !self.open {
            self.closing += dt;
            // Back on the button, as good as still: the menu leaves.
            if self.grow.x <= 0.012 && self.grow.v.abs() <= 0.15 {
                self.shown = false;
                return false;
            }
            moving = true;
        }
        moving
    }

    /// The glass's box on its way from the anchor to the menu.
    fn shape(&self) -> (Rectangle, f32) {
        let a = self.anchor;
        let c = self.menu;
        let apart_y = c.y >= a.y + a.height - 0.5 || c.y + c.height <= a.y + 0.5;
        let apart_x = c.x >= a.x + a.width - 0.5 || c.x + c.width <= a.x + 0.5;
        let (bc, cc) = (a.center(), c.center());
        let off_x = (cc.x - bc.x).abs() / c.width.max(1.0);
        let off_y = (cc.y - bc.y).abs() / c.height.max(1.0);
        let along_y = if apart_y == apart_x { off_y >= off_x } else { apart_y };
        // One axis: the edge on the menu's side goes by `e` and the size by `s`.
        let axis = |c0: f32, h0: f32, c1: f32, h1: f32, e: f32, s: f32| {
            let dh = h1 - h0;
            let w = ((c1 - c0).abs() / dh.abs().max(1.0)).clamp(0.0, 1.0);
            let q = e + (s - e) * w;
            let half = (h0 + dh * q).max(0.5);
            let mid = c0 + (c1 - c0) * e + w * (c1 - c0).signum() * dh * (e - q);
            (mid, half)
        };
        let (ea, sa, ex, sx) = (self.edge_along.x, self.size_along.x, self.edge_across.x, self.size_across.x);
        let (cx, hx) = axis(
            bc.x,
            a.width / 2.0,
            cc.x,
            c.width / 2.0,
            if along_y { ex } else { ea },
            if along_y { sx } else { sa },
        );
        let (cy, hy) = axis(
            bc.y,
            a.height / 2.0,
            cc.y,
            c.height / 2.0,
            if along_y { ea } else { ex },
            if along_y { sa } else { sx },
        );
        let rect = Rectangle::new(Point::new(cx - hx, cy - hy), Size::new(2.0 * hx, 2.0 * hy));
        (rect, if along_y { 1.0 } else { 0.0 })
    }
}

/// Keeps a menu of `size` inside the window, preferring `at`.
fn place(size: Size, at: Point, window: Size) -> Point {
    Point::new(
        at.x.clamp(MARGIN, (window.width - size.width - MARGIN).max(MARGIN)),
        at.y.clamp(MARGIN, (window.height - size.height - MARGIN).max(MARGIN)),
    )
}

/// Lays out the menu and its submenu in a window of `window`.
fn lay_out<Message>(state: &mut State, items: &[Item<Message>], renderer: &Renderer, window: Size) {
    let main = sheet(renderer, items);
    let size = Size::new(main.size.width, main.size.height.min(window.height - 2.0 * MARGIN));
    let a = state.anchor;
    let at = match state.origin {
        Origin::Pointer => {
            let p = a.center();
            let x = if p.x + size.width > window.width - MARGIN { p.x - size.width } else { p.x };
            let y = if p.y + size.height > window.height - MARGIN { p.y - size.height } else { p.y };
            Point::new(x, y)
        }
        Origin::Button { align_end } => {
            let x = if align_end { a.x + a.width - size.width } else { a.x };
            let below = a.y + a.height + SIDE_OFFSET;
            let y = if below + size.height > window.height - MARGIN && a.y - SIDE_OFFSET - size.height >= MARGIN {
                a.y - SIDE_OFFSET - size.height
            } else {
                below
            };
            Point::new(x, y)
        }
    };
    let at = place(size, at, window);
    state.menu = Rectangle::new(at, size);
    let overflow = (main.size.height - size.height).max(0.0);
    state.scroll = state.scroll.clamp(0.0, overflow);
    state.rows = main
        .rows
        .into_iter()
        .map(|(i, r)| (i, Rectangle::new(Point::new(at.x + r.x, at.y + r.y - state.scroll), r.size())))
        .collect();

    state.sub_rows.clear();
    let Some(sub) = state.sub else { return };
    let (Some(Item::Folder(_, children)), Some(row)) =
        (items.get(sub), state.rows.iter().find(|(i, _)| *i == sub).map(|(_, r)| *r))
    else {
        state.sub = None;
        return;
    };
    let sheet = sheet(renderer, children);
    let size = Size::new(sheet.size.width, sheet.size.height.min(window.height - 2.0 * MARGIN));
    let right = state.menu.x + state.menu.width + SUB_OFFSET;
    state.sub_left = right + size.width > window.width - MARGIN;
    let x = if state.sub_left { state.menu.x - SUB_OFFSET - size.width } else { right };
    let at = place(size, Point::new(x, row.y - PAD), window);
    state.sub_box = Rectangle::new(at, size);
    state.sub_rows = sheet
        .rows
        .into_iter()
        .map(|(i, r)| (i, Rectangle::new(Point::new(at.x + r.x, at.y + r.y), r.size())))
        .collect();
}

fn row_at(rows: &[(usize, Rectangle)], p: Point) -> Option<usize> {
    rows.iter().find(|(_, r)| r.contains(p)).map(|(i, _)| *i)
}

/// The glass a menu wears: the surface's, with its soft CSS shadow.
fn surface_look(kit: &Kit) -> Look {
    let mut look = Look::pane(&kit.palette);
    look.drops = if kit.dark {
        [Some(Drop { y: 22.0, blur: 55.0, alpha: 0.34 }), None, None]
    } else {
        [
            Some(Drop { y: 20.0, blur: 48.0, alpha: 0.105 }),
            Some(Drop { y: 3.0, blur: 10.0, alpha: 0.045 }),
            None,
        ]
    };
    look
}

/// A submenu wears a card of the same glass.
fn card_look(kit: &Kit) -> Look {
    let mut look = Look::pane(&kit.palette);
    look.drops = glass::CARD_DROPS;
    look
}

/// Draws the rows of `items` in `rows`, at `alpha`.
#[allow(clippy::too_many_arguments)]
fn draw_rows<Message>(
    renderer: &mut Renderer,
    kit: &Kit,
    items: &[Item<Message>],
    rows: &[(usize, Rectangle)],
    hover: Option<usize>,
    open_row: Option<usize>,
    alpha: f32,
    clip: Rectangle,
) {
    let ink = kit.palette.text;
    let radius = f32::from(kit.radius.menu_item);
    for &(i, r) in rows {
        if r.intersection(&clip).is_none() {
            continue;
        }
        let item = &items[i];
        if let Item::Divider = item {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(Point::new(r.x + ROW_IN, r.center_y() - 0.5), Size::new(r.width - 2.0 * ROW_IN, 1.0)),
                    ..Default::default()
                },
                Background::Color(ink.iced(0.15 * alpha)),
            );
            continue;
        }
        let enabled = item.enabled_row();
        if enabled && (hover == Some(i) || open_row == Some(i)) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: r,
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                Background::Color(ink.iced(0.10 * alpha)),
            );
        }
        let strength = if enabled { alpha } else { alpha * 0.4 };
        let (label, icon, end_icon, shortcut, color) = match item {
            Item::Action(a) => {
                let color = if a.destructive { kit.palette.destructive } else { ink };
                let mark = (a.checked == Some(true)).then(|| icon("object-select-symbolic")).flatten();
                (a.label.as_str(), a.icon.clone(), mark, a.shortcut.as_str(), color)
            }
            Item::Folder(label, _) => (label.as_str(), None, icon("go-next-symbolic"), "", ink),
            Item::Divider => unreachable!(),
        };
        let mut x = r.x + ROW_IN;
        let mid = r.center_y();
        if let Some(handle) = icon {
            renderer.draw_svg(
                Svg::new(handle).color(color.iced(1.0)).opacity(strength),
                Rectangle::new(Point::new(x, mid - ICON / 2.0), Size::new(ICON, ICON)),
                clip,
            );
            x += ICON + ICON_GAP;
        }
        renderer.fill_text(
            text::Text {
                content: label.to_string(),
                bounds: Size::new(r.x + r.width - x, ROW),
                size: LABEL_SIZE.into(),
                line_height: text::LineHeight::default(),
                font: label_font(),
                align_x: text::Alignment::Left,
                align_y: Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
                ellipsize: text::Ellipsize::None,
            },
            Point::new(x, mid),
            color.iced(strength),
            clip,
        );
        let mut end = r.x + r.width - ROW_IN;
        if let Some(handle) = end_icon {
            let folder = matches!(item, Item::Folder(..));
            renderer.draw_svg(
                Svg::new(handle)
                    .color(ink.iced(1.0))
                    .opacity(if folder { strength * 0.5 } else { strength }),
                Rectangle::new(Point::new(end - ICON, mid - ICON / 2.0), Size::new(ICON, ICON)),
                clip,
            );
            end -= ICON + MARK_GAP;
        } else if matches!(item, Item::Action(a) if a.checked.is_some()) {
            end -= ICON + MARK_GAP;
        }
        if !shortcut.is_empty() {
            renderer.fill_text(
                text::Text {
                    content: shortcut.to_string(),
                    bounds: Size::new(r.width, ROW),
                    size: SHORTCUT_SIZE.into(),
                    line_height: text::LineHeight::default(),
                    font: cosmic::font::default(),
                    align_x: text::Alignment::Right,
                    align_y: Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                    ellipsize: text::Ellipsize::None,
                },
                Point::new(end, mid),
                ink.iced(strength * 0.5),
                clip,
            );
        }
    }
}

/// The menu over the window.
struct Popup<'a, 'b, Message> {
    state: &'b mut State,
    items: &'b [Item<Message>],
    kit: &'a Kit,
    from: Look,
}

impl<Message: Clone> Popup<'_, '_, Message> {
    fn choose(&mut self, index: usize, in_sub: bool, shell: &mut Shell<'_, Message>) {
        let item = if in_sub {
            match self.state.sub.and_then(|s| self.items.get(s)) {
                Some(Item::Folder(_, children)) => children.get(index),
                _ => None,
            }
        } else {
            self.items.get(index)
        };
        match item {
            Some(Item::Action(a)) if a.enabled => {
                shell.publish(a.message.clone());
                self.state.close();
            }
            Some(Item::Folder(_, children)) if !in_sub && !children.is_empty() => {
                self.state.sub = Some(index);
                self.state.sub_age = 0.0;
                self.state.in_sub = true;
                self.state.sub_hover = None;
            }
            _ => return,
        }
        self.state.last.get_or_insert_with(Instant::now);
        shell.request_redraw();
    }

    /// Moves the keys' row by `by` (1 down, -1 up) among the enabled rows.
    fn walk(&mut self, by: i32) {
        let (rows, current) = if self.state.in_sub {
            (&self.state.sub_rows, self.state.sub_hover)
        } else {
            (&self.state.rows, self.state.hover)
        };
        let items: &[Item<Message>] = if self.state.in_sub {
            match self.state.sub.and_then(|s| self.items.get(s)) {
                Some(Item::Folder(_, children)) => children,
                _ => return,
            }
        } else {
            self.items
        };
        let usable: Vec<usize> = rows.iter().map(|(i, _)| *i).filter(|&i| items[i].enabled_row()).collect();
        if usable.is_empty() {
            return;
        }
        let at = current.and_then(|c| usable.iter().position(|&i| i == c));
        let next = match at {
            None if by > 0 => 0,
            None => usable.len() - 1,
            Some(p) => (p as i32 + by).rem_euclid(usable.len() as i32) as usize,
        };
        if self.state.in_sub {
            self.state.sub_hover = Some(usable[next]);
        } else {
            self.state.hover = Some(usable[next]);
        }
    }
}

impl<Message: Clone> overlay::Overlay<Message, Theme, Renderer> for Popup<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        lay_out(self.state, self.items, renderer, bounds);
        layout::Node::new(bounds)
    }

    fn update(
        &mut self,
        event: &Event,
        _layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if !self.state.open {
            return;
        }
        let state = &mut *self.state;
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(p) = cursor.position() else { return };
                let (hover, sub_hover) = (state.hover, state.sub_hover);
                if state.sub.is_some() && state.sub_box.contains(p) {
                    state.sub_hover = row_at(&state.sub_rows, p);
                    state.in_sub = true;
                } else if state.menu.contains(p) {
                    state.hover = row_at(&state.rows, p);
                    state.in_sub = false;
                    // A folder under the pointer opens; another row closes it.
                    match state.hover {
                        Some(i) if matches!(self.items.get(i), Some(Item::Folder(_, c)) if !c.is_empty()) => {
                            if state.sub != Some(i) {
                                state.sub = Some(i);
                                state.sub_age = 0.0;
                                state.sub_hover = None;
                            }
                        }
                        Some(_) => state.sub = None,
                        None => {}
                    }
                }
                if (hover, sub_hover) != (state.hover, state.sub_hover) {
                    state.last.get_or_insert_with(Instant::now);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let p = cursor.position().unwrap_or(Point::new(-1.0, -1.0));
                if state.sub.is_some() && state.sub_box.contains(p) {
                    if let (mouse::Button::Left, Some(i)) = (button, row_at(&state.sub_rows, p)) {
                        self.choose(i, true, shell);
                    }
                } else if state.menu.contains(p) {
                    if let (mouse::Button::Left, Some(i)) = (button, row_at(&state.rows, p)) {
                        self.choose(i, false, shell);
                    }
                } else {
                    state.close();
                    shell.request_redraw();
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(p) = cursor.position()
                    && state.menu.contains(p)
                {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y * ROW,
                        mouse::ScrollDelta::Pixels { y, .. } => *y,
                    };
                    state.scroll -= dy;
                    shell.invalidate_layout();
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                match key {
                    keyboard::Key::Named(Named::Escape) => {
                        if state.in_sub && state.sub.is_some() {
                            state.sub = None;
                            state.in_sub = false;
                        } else {
                            state.close();
                        }
                    }
                    keyboard::Key::Named(Named::ArrowDown) => self.walk(1),
                    keyboard::Key::Named(Named::ArrowUp) => self.walk(-1),
                    keyboard::Key::Named(Named::ArrowRight) => {
                        if !state.in_sub
                            && let Some(i) = state.hover
                        {
                            self.choose(i, false, shell);
                            self.walk(1);
                        }
                    }
                    keyboard::Key::Named(Named::ArrowLeft) => {
                        if state.in_sub {
                            state.sub = None;
                            state.in_sub = false;
                        }
                    }
                    keyboard::Key::Named(Named::Enter) => {
                        let (i, in_sub) = if state.in_sub {
                            (state.sub_hover, true)
                        } else {
                            (state.hover, false)
                        };
                        if let Some(i) = i {
                            self.choose(i, in_sub, shell);
                            if in_sub || matches!(self.items.get(i), Some(Item::Folder(..))) {
                                self.walk(1);
                            }
                        }
                    }
                    _ => {}
                }
                self.state.last.get_or_insert_with(Instant::now);
                shell.invalidate_layout();
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Window(window::Event::Unfocused) => {
                state.close();
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, _layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &Renderer) -> mouse::Interaction {
        let Some(p) = cursor.position() else {
            return mouse::Interaction::None;
        };
        let over = |rows: &[(usize, Rectangle)], items: &[Item<Message>]| {
            row_at(rows, p).is_some_and(|i| items.get(i).is_some_and(Item::enabled_row))
        };
        let sub_items: &[Item<Message>] = match self.state.sub.and_then(|s| self.items.get(s)) {
            Some(Item::Folder(_, children)) => children,
            _ => &[],
        };
        if (self.state.sub.is_some() && over(&self.state.sub_rows, sub_items)) || over(&self.state.rows, self.items) {
            mouse::Interaction::Pointer
        } else if self.state.menu.contains(p) || (self.state.sub.is_some() && self.state.sub_box.contains(p)) {
            mouse::Interaction::Idle
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(&self, renderer: &mut Renderer, _theme: &Theme, _style: &renderer::Style, layout: Layout<'_>, _cursor: mouse::Cursor) {
        let state = &*self.state;
        if !state.shown {
            return;
        }
        let window = layout.bounds();
        let t = state.grow.x;
        let (shape, along_y) = state.shape();
        let to = surface_look(self.kit);
        let look = Look::mix(&self.from, &to, smooth(m::FROST_FROM, m::FROST_TO.max(m::FROST_FROM + 0.01), t.clamp(0.0, 1.0)));

        // Corners: from the button's (a pill) to the menu's own, and no tighter
        // than a pill on the way.
        let half = shape.width.min(shape.height) / 2.0;
        let far = t.clamp(0.0, 1.0);
        let a = state.anchor;
        let panel = f32::from(self.kit.radius.menu);
        let own = a.width.min(a.height) / 2.0 + (panel.min(half) - a.width.min(a.height) / 2.0) * far;
        let round = half.min(own.max(2.0 * m::ROUND * half));
        let r = half.min(own + (round - own) * (1.0 - smooth(m::ROUND_FROM, m::ROUND_UNTIL.max(m::ROUND_FROM + 0.01), far)));

        let mut frame = Frame::still(&look, [shape.x, shape.y, shape.width, shape.height], Some([r; 4]));
        frame.rest_height = a.height.max(1.0);
        glass::draw(renderer, state.glass, look, frame, &window);

        let alpha = state.content();
        if alpha > 0.0 {
            // The content shows larger than it is, from the edge by the button.
            let zoom = 1.0 + CONTENT_ZOOM * (1.0 - smooth(CONTENT_ZOOM_FROM, 1.0, far));
            let menu = state.menu;
            let below = menu.center_y() >= a.center_y();
            let right = menu.center_x() >= a.center_x();
            let origin = if along_y > 0.5 {
                Point::new(menu.center_x(), if below { menu.y } else { menu.y + menu.height })
            } else {
                Point::new(if right { menu.x } else { menu.x + menu.width }, menu.center_y())
            };
            let clip = shape.intersection(&menu).unwrap_or(menu);
            renderer.with_layer(clip, |renderer| {
                let grow = Transformation::translate(origin.x, origin.y)
                    * Transformation::scale(zoom)
                    * Transformation::translate(-origin.x, -origin.y);
                renderer.with_transformation(grow, |renderer| {
                    draw_rows(renderer, self.kit, self.items, &state.rows, state.hover, state.sub, alpha, menu);
                });
            });
        }

        // The submenu: a card of the same glass beside its row.
        if let Some(Item::Folder(_, children)) = state.sub.and_then(|s| self.items.get(s))
            && state.open
        {
            let p = (state.sub_age / m::SUB_FADE).clamp(0.0, 1.0);
            let eased = motion::cubic_bezier(0.23, 1.0, 0.32, 1.0, p);
            let scale = m::SUB_FROM + (1.0 - m::SUB_FROM) * eased;
            let b = state.sub_box;
            let origin = Point::new(if state.sub_left { b.x + b.width } else { b.x }, b.y);
            let sub_look = card_look(self.kit);
            let mut frame = Frame::still(&sub_look, [b.x, b.y, b.width, b.height], Some([panel; 4]));
            frame.center = [
                origin.x + (frame.center[0] - origin.x) * scale,
                origin.y + (frame.center[1] - origin.y) * scale,
            ];
            frame.half = [frame.half[0] * scale, frame.half[1] * scale];
            frame.opacity = eased;
            glass::draw(renderer, state.sub_glass, sub_look, frame, &window);
            renderer.with_layer(b, |renderer| {
                let grow = Transformation::translate(origin.x, origin.y)
                    * Transformation::scale(scale)
                    * Transformation::translate(-origin.x, -origin.y);
                renderer.with_transformation(grow, |renderer| {
                    draw_rows(renderer, self.kit, children, &state.sub_rows, state.sub_hover, None, eased, b);
                });
            });
        }
    }
}

/// Steps a menu's motion on a redraw; true when it asked for another frame.
fn animate<Message>(state: &mut State, event: &Event, kit: &Kit, shell: &mut Shell<'_, Message>) {
    if let Event::Window(window::Event::RedrawRequested(now)) = event
        && let Some(last) = state.last
    {
        let dt = now.saturating_duration_since(last).as_secs_f32().min(1.0 / 20.0) * kit.pace();
        if state.step(dt, kit.motion.reduce) {
            state.last = Some(*now);
            shell.request_redraw();
        } else {
            state.last = None;
        }
    }
}

/// A button that opens a menu: its glass grows into it.
pub struct MenuButton<'a, Message> {
    trigger: Element<'a, Message>,
    items: Vec<Item<Message>>,
    kit: Kit,
    align_end: bool,
}

/// `trigger` (put it on clear glass) opens `items` when pressed.
pub fn menu_button<'a, Message>(kit: &Kit, trigger: impl Into<Element<'a, Message>>, items: Vec<Item<Message>>) -> MenuButton<'a, Message> {
    MenuButton {
        trigger: trigger.into(),
        items,
        kit: kit.clone(),
        align_end: false,
    }
}

impl<Message> MenuButton<'_, Message> {
    /// Lines the menu's end up with the button's, for a button at the end of a row.
    pub fn align_end(mut self, align_end: bool) -> Self {
        self.align_end = align_end;
        self
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for MenuButton<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.trigger.as_widget().size()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.trigger)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.trigger));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.trigger
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.trigger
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
        self.trigger.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        animate(state, event, &self.kit, shell);
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && !state.shown
            && cursor.is_over(layout.bounds())
        {
            state.open_at(
                layout.bounds(),
                Origin::Button {
                    align_end: self.align_end,
                },
            );
            shell.invalidate_layout();
            shell.request_redraw();
            shell.capture_event();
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
        if cursor.is_over(layout.bounds()) {
            return mouse::Interaction::Pointer;
        }
        self.trigger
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
        self.trigger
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
        let state = tree.state.downcast_mut::<State>();
        if !state.shown {
            return self.trigger.as_widget_mut().overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            );
        }
        // The button may have moved since it was pressed.
        state.anchor = layout.bounds() + translation;
        let from = Look::clear(&self.kit.palette);
        Some(overlay::Element::new(Box::new(Popup {
            state,
            items: &self.items,
            kit: &self.kit,
            from,
        })))
    }
}

impl<'a, Message: Clone + 'a> From<MenuButton<'a, Message>> for Element<'a, Message> {
    fn from(button: MenuButton<'a, Message>) -> Self {
        Element::new(button)
    }
}

/// Content with a menu on its right click, growing from the pointer.
pub struct ContextMenu<'a, Message> {
    content: Element<'a, Message>,
    items: Vec<Item<Message>>,
    kit: Kit,
}

/// `items` open where `content` is right-clicked. The content sees the click
/// first, so it can select what was clicked before the menu shows.
pub fn context_menu<'a, Message>(kit: &Kit, content: impl Into<Element<'a, Message>>, items: Vec<Item<Message>>) -> ContextMenu<'a, Message> {
    ContextMenu {
        content: content.into(),
        items,
        kit: kit.clone(),
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for ContextMenu<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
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
        let state = tree.state.downcast_mut::<State>();
        animate(state, event, &self.kit, shell);
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) = event
            && let Some(p) = cursor.position_over(layout.bounds())
        {
            let anchor = Rectangle::new(
                Point::new(p.x - POINTER_BOX / 2.0, p.y - POINTER_BOX / 2.0),
                Size::new(POINTER_BOX, POINTER_BOX),
            );
            if state.shown {
                // Right-clicked again elsewhere: the menu starts over there.
                state.shown = false;
            }
            state.open_at(anchor, Origin::Pointer);
            shell.invalidate_layout();
            shell.request_redraw();
            shell.capture_event();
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
        let state = tree.state.downcast_mut::<State>();
        let content = self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        );
        if !state.shown {
            return content;
        }
        let from = Look::pane(&self.kit.palette);
        let popup = overlay::Element::new(Box::new(Popup {
            state,
            items: &self.items,
            kit: &self.kit,
            from,
        }));
        Some(match content {
            Some(content) => overlay::Group::with_children(vec![content, popup]).overlay(),
            None => popup,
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

impl<'a, Message: Clone + 'a> From<ContextMenu<'a, Message>> for Element<'a, Message> {
    fn from(menu: ContextMenu<'a, Message>) -> Self {
        Element::new(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separators_never_lead_trail_or_double() {
        let items: Vec<Item<u8>> = vec![
            Item::Divider,
            Item::action("a", 1),
            Item::Divider,
            Item::Divider,
            Item::action("b", 2),
            Item::Divider,
        ];
        assert_eq!(tidy(&items), vec![1, 2, 4]);
    }

    #[test]
    fn a_menu_grows_out_of_its_button_and_lands_on_its_box() {
        let mut state = State::new();
        state.open_at(Rectangle::new(Point::new(400.0, 12.0), Size::new(48.0, 48.0)), Origin::Button { align_end: true });
        state.menu = Rectangle::new(Point::new(248.0, 68.0), Size::new(200.0, 300.0));
        // At rest it is the button.
        let (shape, along_y) = state.shape();
        assert_eq!(along_y, 1.0);
        assert!((shape.x - 400.0).abs() < 1e-3 && (shape.width - 48.0).abs() < 1e-3);
        // Settled, it is the menu.
        for _ in 0..600 {
            state.step(1.0 / 120.0, false);
        }
        let (shape, _) = state.shape();
        assert!((shape.x - 248.0).abs() < 0.05 && (shape.height - 300.0).abs() < 0.05, "{shape:?}");
        assert_eq!(state.content(), 1.0);
        // Closed, it goes back in and leaves.
        state.close();
        for _ in 0..600 {
            state.step(1.0 / 120.0, false);
        }
        assert!(!state.shown);
    }
}
