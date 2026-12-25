//! Toolkit-independent model of the LumaPrint GUI shells (`L6`).
//!
//! The egui shell and the native KDE/Qt shell draw different widgets but must behave the same.
//! Everything that is not drawing lives here: frame drag geometry ([`drag`]), the template
//! studio ([`studio`]), size and color presets ([`presets`]), and for the KDE shell the
//! interactive controller ([`controller`]) with its JSON view models ([`vm`]) and long jobs
//! (print, export, import) on their own threads ([`jobs`]).
#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unimplemented,
        clippy::todo,
        clippy::unreachable
    )
)]

pub mod controller;
pub mod drag;
pub mod guide;
pub mod images;
pub mod jobs;
pub mod presets;
pub mod studio;
pub mod vm;
