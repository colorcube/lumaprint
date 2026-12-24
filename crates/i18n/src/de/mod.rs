//! German translations (English source text -> German), one table per area of the program.

mod cms;
mod cups;
mod doc;
mod engine;
mod kde;
mod kde_color;
mod kde_layout;
mod kde_output;
mod kde_printer;
mod kde_studio;
mod ui;

pub(crate) static TABLES: &[&[(&str, &str)]] = &[
    cms::DE,
    cups::DE,
    doc::DE,
    engine::DE,
    ui::DE,
    kde::DE,
    kde_printer::DE,
    kde_layout::DE,
    kde_color::DE,
    kde_output::DE,
    kde_studio::DE,
];
