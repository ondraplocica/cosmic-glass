//! Every glass over a busy page: `cargo run --example gallery [light]`.

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::widget::{column, row, stack};
use cosmic::iced::{Alignment, Background, Length, Size};
use cosmic::widget::{self, container};
use cosmic::{Application, Element, executor};
use cosmic_glass::Tokens;
use cosmic_glass::glass::{Look, glass};

struct Gallery {
    core: Core,
    tokens: Tokens,
    dark: bool,
}

impl Application for Gallery {
    type Executor = executor::Default;
    type Flags = bool;
    type Message = ();

    const APP_ID: &'static str = "io.github.ondraplocica.CosmicGlassGallery";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, dark: bool) -> (Self, Task<()>) {
        let tokens = Tokens::default();
        let theme = cosmic_glass::theme::cosmic_theme(&tokens, dark);
        let gallery = Self { core, tokens, dark };
        (gallery, cosmic::command::set_theme(theme))
    }

    fn view(&self) -> Element<'_, ()> {
        let palette = self.tokens.palette(self.dark);
        let stripe = |r: u8, g: u8, b: u8, label: &'static str| -> Element<'_, ()> {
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

        let pill = |label: &'static str| {
            glass(
                container(widget::text::body(label))
                    .padding([0, 24])
                    .height(48)
                    .align_y(Alignment::Center),
                Look::clear(palette),
            )
        };
        let buttons = row![pill("Back"), pill("Forward"), pill("Share")].spacing(8);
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

        let controls = column![buttons, row![search, tinted].spacing(8), card]
            .spacing(24)
            .align_x(Alignment::Center);
        let over = container(controls)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);

        stack![page, over].into()
    }

    fn update(&mut self, _message: ()) -> Task<()> {
        Task::none()
    }
}

fn main() -> cosmic::iced::Result {
    let dark = std::env::args().nth(1).as_deref() != Some("light");
    let settings = Settings::default().size(Size::new(900.0, 640.0));
    cosmic::app::run::<Gallery>(settings, dark)
}
