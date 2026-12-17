//! The desktop's dark-mode preference, read through the freedesktop Settings portal.

use std::fmt::Display;

use ashpd::desktop::settings::{ColorScheme as PortalScheme, Settings};
use cosmic::iced::futures::channel::mpsc;
use cosmic::iced::futures::{SinkExt, StreamExt};
use cosmic::iced::{Subscription, stream};

/// What the desktop asks apps to look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorScheme {
    Dark,
    Light,
    NoPreference,
}

/// Dark or light for an app that follows the system: the desktop's preference, or
/// `fallback_dark` when it states none.
pub fn resolve_dark(scheme: ColorScheme, fallback_dark: bool) -> bool {
    match scheme {
        ColorScheme::Dark => true,
        ColorScheme::Light => false,
        ColorScheme::NoPreference => fallback_dark,
    }
}

fn from_portal<E: Display>(result: Result<PortalScheme, E>) -> ColorScheme {
    match result {
        Ok(PortalScheme::PreferDark) => ColorScheme::Dark,
        Ok(PortalScheme::PreferLight) => ColorScheme::Light,
        Ok(PortalScheme::NoPreference) => ColorScheme::NoPreference,
        Err(err) => {
            log::warn!("reading the desktop's colour scheme: {err}");
            ColorScheme::NoPreference
        }
    }
}

/// The desktop's preference now, then each time it changes. Without the portal it gives
/// `NoPreference` once and nothing more.
pub fn color_scheme() -> Subscription<ColorScheme> {
    Subscription::run(|| {
        stream::channel(4, |mut output: mpsc::Sender<ColorScheme>| async move {
            let settings = match Settings::new().await {
                Ok(settings) => settings,
                Err(err) => {
                    let _ = output.send(from_portal(Err(err))).await;
                    return;
                }
            };
            // Subscribe before reading, so that a change made meanwhile isn't missed.
            let changes = settings.receive_color_scheme_changed().await;
            if output.send(from_portal(settings.color_scheme().await)).await.is_err() {
                return;
            }
            let mut changes = match changes {
                Ok(changes) => changes,
                Err(err) => {
                    log::warn!("watching the desktop's colour scheme: {err}");
                    return;
                }
            };
            while let Some(scheme) = changes.next().await {
                if output.send(from_portal::<ashpd::Error>(Ok(scheme))).await.is_err() {
                    return;
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_dark_follows_portal() {
        assert!(resolve_dark(ColorScheme::Dark, false));
        assert!(!resolve_dark(ColorScheme::Light, true));
    }

    #[test]
    fn resolve_dark_falls_back_without_preference() {
        assert!(resolve_dark(ColorScheme::NoPreference, true));
        assert!(!resolve_dark(ColorScheme::NoPreference, false));
    }

    #[test]
    fn portal_values_map() {
        use ashpd::desktop::settings::ColorScheme as P;
        assert_eq!(from_portal::<&str>(Ok(P::PreferDark)), ColorScheme::Dark);
        assert_eq!(from_portal::<&str>(Ok(P::PreferLight)), ColorScheme::Light);
        assert_eq!(from_portal::<&str>(Ok(P::NoPreference)), ColorScheme::NoPreference);
    }

    #[test]
    fn portal_error_means_no_preference() {
        assert_eq!(from_portal(Err("no portal")), ColorScheme::NoPreference);
    }
}
