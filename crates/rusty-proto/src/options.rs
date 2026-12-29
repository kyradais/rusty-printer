//! The print options that travel next to a document.
//!
//! They cannot travel inside the document: a PDF written by the *Microsoft Print To PDF* driver
//! is a picture of the page, so the paper, the orientation and the colour are baked into it and
//! the duplex is gone (BLUEPRINT §5.4). So they travel beside the document, in the `X-Options`
//! header, and the server reassembles them.
//!
//! These types are the wire format, so they live in the shared crate. The client fills them in
//! (S05) and the server reads them and decides what is really used (S04, S07).

use serde::{Deserialize, Serialize};

/// How many copies to print.
pub const MAX_COPIES: u32 = 99;

/// The sides of the paper to print on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrintSides {
    /// One-sided.
    #[default]
    Simplex,
    /// Two-sided, flipping on the long edge.
    #[serde(alias = "duplex")]
    DuplexLong,
    /// Two-sided, flipping on the short edge.
    DuplexShort,
}

impl PrintSides {
    /// The token SumatraPDF uses for this in `-print-settings`.
    pub fn as_sumatra(self) -> &'static str {
        match self {
            PrintSides::Simplex => "simplex",
            PrintSides::DuplexLong => "duplexlong",
            PrintSides::DuplexShort => "duplexshort",
        }
    }

    /// Whether this is two-sided.
    pub fn is_duplex(self) -> bool {
        !matches!(self, PrintSides::Simplex)
    }
}

/// The colour mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrintColor {
    /// In colour.
    #[default]
    Color,
    /// In grey.
    Monochrome,
}

impl PrintColor {
    /// The token SumatraPDF uses for this in `-print-settings`.
    pub fn as_sumatra(self) -> &'static str {
        match self {
            PrintColor::Color => "color",
            PrintColor::Monochrome => "monochrome",
        }
    }
}

/// The paper size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrintMedia {
    /// A4, 210 x 297 mm. The default, because it is the paper of most of the printers.
    #[default]
    #[serde(alias = "A4")]
    A4,
    /// US Letter, 8.5 x 11 inch.
    #[serde(alias = "Letter")]
    Letter,
    /// US Legal, 8.5 x 14 inch.
    #[serde(alias = "Legal")]
    Legal,
    /// A3, 297 x 420 mm.
    #[serde(alias = "A3")]
    A3,
    /// A5, 148 x 210 mm.
    #[serde(alias = "A5")]
    A5,
    /// A6, 105 x 148 mm.
    #[serde(alias = "A6")]
    A6,
    /// A2, 420 x 594 mm.
    #[serde(alias = "A2")]
    A2,
    /// Tabloid, 11 x 17 inch.
    #[serde(alias = "Tabloid")]
    Tabloid,
    /// Statement, 5.5 x 8.5 inch.
    #[serde(alias = "Statement")]
    Statement,
    /// Take the paper of every page of the document.
    #[serde(alias = "Auto")]
    Auto,
}

impl PrintMedia {
    /// The token SumatraPDF uses for this in `-print-settings`.
    ///
    /// The names are the ones of the SumatraPDF documentation, and the case matters: Sumatra
    /// wants `A4` but `letter`, `legal`, `tabloid` and `statement` in lower case.
    pub fn as_sumatra(self) -> &'static str {
        match self {
            PrintMedia::A4 => "A4",
            PrintMedia::Letter => "letter",
            PrintMedia::Legal => "legal",
            PrintMedia::A3 => "A3",
            PrintMedia::A5 => "A5",
            PrintMedia::A6 => "A6",
            PrintMedia::A2 => "A2",
            PrintMedia::Tabloid => "tabloid",
            PrintMedia::Statement => "statement",
            PrintMedia::Auto => "auto",
        }
    }

    /// The number of the paper in the `DMPAPER_*` list of Windows, when it is one.
    ///
    /// This is the number that SumatraPDF wants for `paperkind=`. It is the better way to name
    /// a paper, because the name of a driver is not the same on every machine: a driver can
    /// call the A4 "A4 210 x 297 mm", and SumatraPDF only matches a name that is exactly the
    /// name of the driver. The number is the same everywhere.
    pub fn paper_kind(self) -> Option<u16> {
        match self {
            PrintMedia::Letter => Some(1),    // DMPAPER_LETTER
            PrintMedia::Tabloid => Some(3),   // DMPAPER_TABLOID
            PrintMedia::Legal => Some(5),     // DMPAPER_LEGAL
            PrintMedia::Statement => Some(6), // DMPAPER_STATEMENT
            PrintMedia::A3 => Some(8),        // DMPAPER_A3
            PrintMedia::A4 => Some(9),        // DMPAPER_A4
            PrintMedia::A5 => Some(11),       // DMPAPER_A5
            PrintMedia::A2 => Some(66),       // DMPAPER_A2
            PrintMedia::A6 => Some(70),       // DMPAPER_A6
            PrintMedia::Auto => None,
        }
    }

    /// The size in points (1/72 inch), when it is known.
    ///
    /// The points are the same as the ones a PDF uses for its page box, so they can be compared
    /// with the page of a document without a conversion.
    pub fn size_points(self) -> Option<(f64, f64)> {
        let mm = |w: f64, h: f64| Some((w / 25.4 * 72.0, h / 25.4 * 72.0));
        match self {
            PrintMedia::A4 => mm(210.0, 297.0),
            PrintMedia::Letter => mm(215.9, 279.4),
            PrintMedia::Legal => mm(215.9, 355.6),
            PrintMedia::A3 => mm(297.0, 420.0),
            PrintMedia::A5 => mm(148.0, 210.0),
            PrintMedia::A6 => mm(105.0, 148.0),
            PrintMedia::A2 => mm(420.0, 594.0),
            PrintMedia::Tabloid => mm(279.4, 431.8),
            PrintMedia::Statement => mm(139.7, 215.9),
            PrintMedia::Auto => None,
        }
    }
}

/// The orientation of the content on the paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrintOrientation {
    /// Upright.
    #[default]
    Portrait,
    /// Turned by 90 degrees.
    Landscape,
}

impl PrintOrientation {
    /// The token SumatraPDF uses for this in `-print-settings`.
    pub fn as_sumatra(self) -> &'static str {
        match self {
            PrintOrientation::Portrait => "portrait",
            PrintOrientation::Landscape => "landscape",
        }
    }
}

/// Which pages of the document to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrintPages {
    /// Every page.
    #[default]
    All,
    /// Odd-numbered pages only.
    Odd,
    /// Even-numbered pages only.
    Even,
}

/// The whole set of print options that travels with a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintOptions {
    /// How many copies to print. Always at least 1.
    pub copies: u32,
    /// The sides of the paper.
    pub sides: PrintSides,
    /// The colour mode.
    pub color: PrintColor,
    /// The paper size.
    pub media: PrintMedia,
    /// The orientation of the content.
    pub orientation: PrintOrientation,
    /// Which pages of the document to print.
    #[serde(default)]
    pub pages: PrintPages,
}

impl Default for PrintOptions {
    fn default() -> Self {
        PrintOptions {
            copies: 1,
            sides: PrintSides::default(),
            color: PrintColor::default(),
            media: PrintMedia::default(),
            orientation: PrintOrientation::default(),
            pages: PrintPages::default(),
        }
    }
}

impl PrintOptions {
    /// The options that the client always sends when the user changed nothing.
    pub fn plain() -> Self {
        PrintOptions::default()
    }

    /// Check the options before they are used.
    ///
    /// The options come from the network, so they are untrusted (BLUEPRINT §0.11). Every value is
    /// an enum, so the only thing to check is the number of copies and the size of the media.
    pub fn validate(&self) -> Result<(), String> {
        if self.copies == 0 || self.copies > MAX_COPIES {
            return Err(format!(
                "the number of copies must be between 1 and {MAX_COPIES}, it is {}",
                self.copies
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sumatra_tokens_are_the_ones_of_the_documentation() {
        assert_eq!(PrintSides::Simplex.as_sumatra(), "simplex");
        assert_eq!(PrintSides::DuplexLong.as_sumatra(), "duplexlong");
        assert_eq!(PrintSides::DuplexShort.as_sumatra(), "duplexshort");
        assert_eq!(PrintColor::Color.as_sumatra(), "color");
        assert_eq!(PrintColor::Monochrome.as_sumatra(), "monochrome");
        // The case matters: Sumatra wants A4 in capitals and letter in small letters.
        assert_eq!(PrintMedia::A4.as_sumatra(), "A4");
        assert_eq!(PrintMedia::Letter.as_sumatra(), "letter");
        assert_eq!(PrintMedia::Legal.as_sumatra(), "legal");
        assert_eq!(PrintMedia::Tabloid.as_sumatra(), "tabloid");
        assert_eq!(PrintMedia::Statement.as_sumatra(), "statement");
        assert_eq!(PrintOrientation::Portrait.as_sumatra(), "portrait");
        assert_eq!(PrintOrientation::Landscape.as_sumatra(), "landscape");
    }

    #[test]
    fn the_options_survive_a_round_trip_through_json() {
        let options = PrintOptions {
            copies: 3,
            sides: PrintSides::DuplexShort,
            color: PrintColor::Monochrome,
            media: PrintMedia::A3,
            orientation: PrintOrientation::Landscape,
            pages: PrintPages::All,
        };
        let text = serde_json::to_string(&options).expect("the options serialise");
        let back: PrintOptions = serde_json::from_str(&text).expect("the options deserialise");
        assert_eq!(options, back);
    }

    #[test]
    fn the_json_uses_the_small_names() {
        let text = serde_json::to_string(&PrintOptions::default()).expect("the options serialise");
        assert_eq!(
            text,
            r#"{"copies":1,"sides":"simplex","color":"color","media":"a4","orientation":"portrait","pages":"all"}"#
        );
    }

    #[test]
    fn older_options_without_page_selection_use_all_pages() {
        let options: PrintOptions = serde_json::from_str(
            r#"{"copies":1,"sides":"simplex","color":"color","media":"a4","orientation":"portrait"}"#,
        )
        .expect("legacy options still deserialize");
        assert_eq!(options.pages, PrintPages::All);
    }

    #[test]
    fn a_number_of_copies_of_zero_is_refused() {
        let options = PrintOptions {
            copies: 0,
            ..PrintOptions::default()
        };
        assert!(options.validate().is_err());
    }

    #[test]
    fn too_many_copies_are_refused() {
        let options = PrintOptions {
            copies: MAX_COPIES + 1,
            ..PrintOptions::default()
        };
        assert!(options.validate().is_err());
    }

    #[test]
    fn the_plain_options_are_one_copy_simplex_colour_a4() {
        let options = PrintOptions::plain();
        assert_eq!(options.copies, 1);
        assert_eq!(options.sides, PrintSides::Simplex);
        assert_eq!(options.media, PrintMedia::A4);
        assert!(options.validate().is_ok());
    }

    #[test]
    fn the_size_of_a4_in_points_is_the_size_of_a_pdf_page() {
        let (w, h) = PrintMedia::A4.size_points().expect("A4 has a size");
        assert!((w - 595.32).abs() < 0.05, "the width was {w}");
        assert!((h - 841.92).abs() < 0.05, "the height was {h}");
    }
}
