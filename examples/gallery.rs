//! Every glass over a busy page: `cargo run --example gallery [light] [dialog] [toast]`.
//!
//! The ⋯ pill opens a menu; a right click on the page opens another; "Delete"
//! asks in a dialog; "Toast" says something at the bottom. The panel under them
//! holds the switch, checkbox and slider.

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::widget::{column, row, stack};
use cosmic::iced::{Alignment, Background, Length, Size};
use cosmic::widget::{self, container};
use cosmic::{Application, Element, executor};
use cosmic_glass::Tokens;
use cosmic_glass::controls::{checkbox, slider, toggler};
use cosmic_glass::dialog::{self, destructive, quiet};
use cosmic_glass::glass::{Look, glass};
use cosmic_glass::menu::{self, Item};
use cosmic_glass::toast::{Toast, ToastId, Toasts, toaster};

#[derive(Debug, Clone)]
enum Message {
    Ask,
    Answer(bool),
    Toast,
    Undo(ToastId),
    CloseToast(ToastId),
    Pick(&'static str),
    Grid(bool),
    Switch(usize, bool),
    Check(bool),
    Volume(u16),
}

struct Gallery {
    core: Core,
    tokens: Tokens,
    dark: bool,
    asking: bool,
    grid: bool,
    switches: [bool; 2],
    check: bool,
    volume: u16,
    toasts: Toasts<Message>,
}

struct Flags {
    dark: bool,
    dialog: bool,
    toast: bool,
}

impl Application for Gallery {
    type Executor = executor::Default;
    type Flags = Flags;
    type Message = Message;

    const APP_ID: &'static str = "io.github.ondraplocica.CosmicGlassGallery";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Flags) -> (Self, Task<Message>) {
        let tokens = Tokens::default();
        let theme = cosmic_glass::theme::cosmic_theme(&tokens, flags.dark);
        let mut gallery = Self {
            core,
            tokens,
            dark: flags.dark,
            asking: flags.dialog,
            grid: false,
            switches: [true, false],
            check: true,
            volume: 40,
            toasts: Toasts::new(Message::CloseToast),
        };
        let mut tasks = vec![cosmic::command::set_theme(theme)];
        if flags.toast {
            tasks.push(gallery.say());
        }
        (gallery, Task::batch(tasks))
    }

    fn view(&self) -> Element<'_, Message> {
        let kit = self.tokens.kit(self.dark);
        let palette = self.tokens.palette(self.dark);
        let stripe = |r: u8, g: u8, b: u8, label: &'static str| -> Element<'_, Message> {
            container(widget::text::title1(label))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([0, 24])
                .align_y(Alignment::Center)
                .class(cosmic::theme::Container::custom(move |_| container::Style {
                    background: Some(Background::Color(cosmic::iced::Color::from_rgb8(r, g, b))),
                    text_color: Some(cosmic::iced::Color::WHITE),
                    ..Default::default()
                }))
                .into()
        };
        let page = column![
            stripe(0xff, 0x6b, 0x3d, "Liquid glass, bent at the rim"),
            stripe(0x32, 0x91, 0xff, "over the page it lies on"),
            stripe(0x2e, 0xc4, 0x8a, "with a frost, a tint and a rim light"),
            stripe(0x8e, 0x4d, 0xff, "cosmic-glass gallery"),
        ];
        let page = menu::context_menu(
            &kit,
            page,
            vec![
                Item::action("Open", Message::Pick("open")).icon("document-open-symbolic"),
                Item::action("Open in new tab", Message::Pick("tab")).shortcut("Ctrl+T"),
                Item::Divider,
                Item::folder(
                    "Sort by",
                    vec![
                        Item::action("Name", Message::Pick("name")).checked(true),
                        Item::action("Date", Message::Pick("date")).checked(false),
                        Item::action("Size", Message::Pick("size")).checked(false),
                    ],
                ),
                Item::action("Copy", Message::Pick("copy")).shortcut("Ctrl+C"),
                Item::action("Paste", Message::Pick("paste")).shortcut("Ctrl+V").enabled(false),
                Item::Divider,
                Item::action("Move to trash", Message::Pick("trash")).destructive(true),
            ],
        );

        let pill = |label: &'static str, on: Option<Message>| {
            let face = container(widget::text::body(label))
                .padding([0, 24])
                .height(48)
                .align_y(Alignment::Center);
            let face: Element<'_, Message> = match on {
                Some(message) => widget::mouse_area(face).on_press(message).into(),
                None => face.into(),
            };
            glass(face, Look::clear(palette))
        };
        let more = menu::menu_button(
            &kit,
            pill("⋯", None),
            vec![
                Item::action("New window", Message::Pick("window")).shortcut("Ctrl+N"),
                Item::action("Show hidden files", Message::Grid(!self.grid)).checked(self.grid),
                Item::Divider,
                Item::action("Settings", Message::Pick("settings")).icon("preferences-system-symbolic"),
                Item::action("About", Message::Pick("about")),
            ],
        )
        .align_end(true);
        let buttons = row![
            pill("Delete", Some(Message::Ask)),
            pill("Toast", Some(Message::Toast)),
            more
        ]
        .spacing(8);
        let search = glass(
            container(widget::text::body("Search"))
                .padding([0, 20])
                .width(280)
                .height(48)
                .align_y(Alignment::Center),
            Look::search(palette),
        );
        let tinted = glass(
            container(widget::text::body("Save"))
                .padding([0, 24])
                .height(48)
                .align_y(Alignment::Center),
            Look::tinted(palette, palette.accent),
        );
        let card = glass(
            container(widget::text::title3("A rounded card"))
                .padding(24)
                .width(360)
                .height(140),
            Look::clear(palette).swell(false).blur(3.0).tint(0.3),
        )
        .radius(24.0);

        let label = |words: String| widget::text::body(words).width(Length::Fixed(120.0));
        let settings = container(
            column![
                row![
                    label("Switches".into()),
                    toggler(&kit, self.switches[0]).on_toggle(|on| Message::Switch(0, on)),
                    toggler(&kit, self.switches[1]).on_toggle(|on| Message::Switch(1, on)),
                    toggler::<Message>(&kit, true),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
                row![
                    label("Checkboxes".into()),
                    checkbox(&kit, self.check).label("Remember this device").on_toggle(Message::Check),
                    checkbox::<Message>(&kit, true).label("Off limits"),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
                row![
                    label(format!("Volume {}", self.volume)),
                    slider(&kit, 0..=100, self.volume, Message::Volume).step(5u16),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            ]
            .spacing(20),
        )
        .padding([20, 24])
        .width(560)
        .class(cosmic::theme::Container::custom(move |_| container::Style {
            background: Some(Background::Color(palette.surface.iced(1.0))),
            text_color: Some(palette.text.iced(1.0)),
            border: cosmic::iced::Border {
                radius: 20.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }));

        let controls = column![buttons, row![search, tinted].spacing(8), card, settings]
            .spacing(24)
            .align_x(Alignment::Center);
        let over = container(controls)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);

        toaster(&kit, &self.toasts, stack![page, over])
    }

    fn dialog(&self) -> Option<Element<'_, Message>> {
        if !self.asking {
            return None;
        }
        let kit = self.tokens.kit(self.dark);
        Some(
            dialog::dialog(&kit)
                .title("Delete “Holiday photos”?")
                .body("The folder and the 214 items in it will be gone for good. This can’t be undone.")
                .primary_action(destructive(&kit, "Delete").on_press(Message::Answer(true)))
                .secondary_action(quiet(&kit, "Cancel").on_press(Message::Answer(false)))
                .into(),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Ask => self.asking = true,
            Message::Answer(delete) => {
                self.asking = false;
                if delete {
                    return self.say();
                }
            }
            Message::Toast => return self.say(),
            Message::Undo(id) | Message::CloseToast(id) => self.toasts.remove(id),
            Message::Pick(what) => println!("picked {what}"),
            Message::Grid(on) => self.grid = on,
            Message::Switch(i, on) => self.switches[i] = on,
            Message::Check(on) => self.check = on,
            Message::Volume(v) => self.volume = v,
        }
        Task::none()
    }
}

impl Gallery {
    fn say(&mut self) -> Task<Message> {
        self.toasts.push(Toast::new("Moved “Holiday photos” to the trash").action("Undo".into(), Message::Undo))
            .map(cosmic::Action::App)
    }
}

fn main() -> cosmic::iced::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |word: &str| args.iter().any(|arg| arg == word);
    let flags = Flags {
        dark: !has("light"),
        dialog: has("dialog"),
        toast: has("toast"),
    };
    let settings = Settings::default().size(Size::new(900.0, 640.0));
    cosmic::app::run::<Gallery>(settings, flags)
}
