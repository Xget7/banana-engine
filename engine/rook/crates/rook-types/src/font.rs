//! The legacy text enums in terms of today's: each `Enum.Font` item as the
//! `FontFace` it stands for, and each `Enum.FontSize` item as a `TextSize`.

use rbx_types::{Font, FontStyle, FontWeight};

pub const FAMILY_FOLDER: &str = "rbxasset://fonts/families/";
const FACE_FOLDER: &str = "rbxasset://fonts/";

/// Each `Enum.Font` item's family file, weight and style, as
/// `Font.fromEnum` gives them (measured in Studio 0.743, every item).
/// `Unknown` has none.
pub const LEGACY_FONTS: &[(&str, &str, FontWeight, FontStyle, &str)] = {
    use FontStyle::{Italic, Normal};
    use FontWeight::{Bold, ExtraBold, Heavy, Light, Medium, Regular, SemiBold};
    &[
        (
            "Legacy",
            "LegacyArial",
            Regular,
            Normal,
            "Arimo-Regular.ttf",
        ),
        ("Arial", "Arial", Regular, Normal, "Arimo-Regular.ttf"),
        ("ArialBold", "Arial", Bold, Normal, "Arimo-Bold.ttf"),
        (
            "SourceSans",
            "SourceSansPro",
            Regular,
            Normal,
            "SourceSansPro-Regular.ttf",
        ),
        (
            "SourceSansBold",
            "SourceSansPro",
            Bold,
            Normal,
            "SourceSansPro-Bold.ttf",
        ),
        (
            "SourceSansLight",
            "SourceSansPro",
            Light,
            Normal,
            "SourceSansPro-Light.ttf",
        ),
        (
            "SourceSansItalic",
            "SourceSansPro",
            Regular,
            Italic,
            "SourceSansPro-It.ttf",
        ),
        (
            "Bodoni",
            "AccanthisADFStd",
            Regular,
            Normal,
            "AccanthisADFStd-Regular.otf",
        ),
        ("Garamond", "Guru", Regular, Normal, "Guru-Regular.otf"),
        (
            "Cartoon",
            "ComicNeueAngular",
            Regular,
            Normal,
            "ComicNeue-Angular-Bold.ttf",
        ),
        (
            "Code",
            "Inconsolata",
            Regular,
            Normal,
            "Inconsolata-Regular.ttf",
        ),
        ("Highway", "HighwayGothic", Regular, Normal, "HWYGOTH.ttf"),
        ("SciFi", "Zekton", Regular, Normal, "zekton_rg.ttf"),
        (
            "Arcade",
            "PressStart2P",
            Regular,
            Normal,
            "PressStart2P-Regular.ttf",
        ),
        (
            "Fantasy",
            "Balthazar",
            Regular,
            Normal,
            "Balthazar-Regular.ttf",
        ),
        (
            "Antique",
            "RomanAntique",
            Regular,
            Normal,
            "RomanAntique.otf",
        ),
        (
            "SourceSansSemibold",
            "SourceSansPro",
            SemiBold,
            Normal,
            "SourceSansPro-Semibold.ttf",
        ),
        (
            "Gotham",
            "GothamSSm",
            Regular,
            Normal,
            "Montserrat-Regular.ttf",
        ),
        (
            "GothamMedium",
            "GothamSSm",
            Medium,
            Normal,
            "Montserrat-Medium.ttf",
        ),
        (
            "GothamBold",
            "GothamSSm",
            Bold,
            Normal,
            "Montserrat-Bold.ttf",
        ),
        (
            "GothamBlack",
            "GothamSSm",
            Heavy,
            Normal,
            "Montserrat-Black.ttf",
        ),
        (
            "AmaticSC",
            "AmaticSC",
            Regular,
            Normal,
            "AmaticSC-Regular.ttf",
        ),
        ("Bangers", "Bangers", Regular, Normal, "Bangers-Regular.ttf"),
        (
            "Creepster",
            "Creepster",
            Regular,
            Normal,
            "Creepster-Regular.ttf",
        ),
        ("DenkOne", "DenkOne", Regular, Normal, "DenkOne-Regular.ttf"),
        (
            "Fondamento",
            "Fondamento",
            Regular,
            Normal,
            "Fondamento-Regular.ttf",
        ),
        (
            "FredokaOne",
            "FredokaOne",
            Regular,
            Normal,
            "FredokaOne-Regular.ttf",
        ),
        (
            "GrenzeGotisch",
            "GrenzeGotisch",
            Regular,
            Normal,
            "GrenzeGotisch-Regular.ttf",
        ),
        (
            "IndieFlower",
            "IndieFlower",
            Regular,
            Normal,
            "IndieFlower-Regular.ttf",
        ),
        (
            "JosefinSans",
            "JosefinSans",
            Regular,
            Normal,
            "JosefinSans-Regular.ttf",
        ),
        ("Jura", "Jura", Regular, Normal, "Jura-Regular.ttf"),
        ("Kalam", "Kalam", Regular, Normal, "Kalam-Regular.ttf"),
        (
            "LuckiestGuy",
            "LuckiestGuy",
            Regular,
            Normal,
            "LuckiestGuy-Regular.ttf",
        ),
        (
            "Merriweather",
            "Merriweather",
            Regular,
            Normal,
            "Merriweather-Regular.ttf",
        ),
        (
            "Michroma",
            "Michroma",
            Regular,
            Normal,
            "Michroma-Regular.ttf",
        ),
        ("Nunito", "Nunito", Regular, Normal, "Nunito-Regular.ttf"),
        ("Oswald", "Oswald", Regular, Normal, "Oswald-Regular.ttf"),
        (
            "PatrickHand",
            "PatrickHand",
            Regular,
            Normal,
            "PatrickHand-Regular.ttf",
        ),
        (
            "PermanentMarker",
            "PermanentMarker",
            Regular,
            Normal,
            "PermanentMarker-Regular.ttf",
        ),
        ("Roboto", "Roboto", Regular, Normal, "Roboto-Regular.ttf"),
        (
            "RobotoCondensed",
            "RobotoCondensed",
            Regular,
            Normal,
            "RobotoCondensed-Regular.ttf",
        ),
        (
            "RobotoMono",
            "RobotoMono",
            Regular,
            Normal,
            "RobotoMono-Regular.ttf",
        ),
        (
            "Sarpanch",
            "Sarpanch",
            Regular,
            Normal,
            "Sarpanch-Regular.ttf",
        ),
        (
            "SpecialElite",
            "SpecialElite",
            Regular,
            Normal,
            "SpecialElite-Regular.ttf",
        ),
        (
            "TitilliumWeb",
            "TitilliumWeb",
            Regular,
            Normal,
            "TitilliumWeb-Regular.ttf",
        ),
        ("Ubuntu", "Ubuntu", Regular, Normal, "Ubuntu-Regular.ttf"),
        (
            "BuilderSans",
            "BuilderSans",
            Regular,
            Normal,
            "BuilderSans-Regular.otf",
        ),
        (
            "BuilderSansMedium",
            "BuilderSans",
            Medium,
            Normal,
            "BuilderSans-Medium.otf",
        ),
        (
            "BuilderSansBold",
            "BuilderSans",
            Bold,
            Normal,
            "BuilderSans-Bold.otf",
        ),
        (
            "BuilderSansExtraBold",
            "BuilderSans",
            ExtraBold,
            Normal,
            "BuilderSans-ExtraBold.otf",
        ),
        ("Arimo", "Arimo", Regular, Normal, "Arimo-Regular.ttf"),
        ("ArimoBold", "Arimo", Bold, Normal, "Arimo-Bold.ttf"),
    ]
};

pub fn font_from_enum(item: &str) -> Option<Font> {
    LEGACY_FONTS
        .iter()
        .find(|(name, ..)| *name == item)
        .map(|&(_, family, weight, style, face)| {
            let mut font = Font::new(&format!("{FAMILY_FOLDER}{family}.json"), weight, style);
            font.cached_face_id = Some(format!("{FACE_FOLDER}{face}"));
            font
        })
}

/// The `Enum.Font` item a `FontFace` is, `"Unknown"` when it's none of
/// them (Inference: Studio reads `Font` as Unknown for other faces).
pub fn enum_of_font(font: &Font) -> &'static str {
    LEGACY_FONTS
        .iter()
        .find(|&&(_, family, weight, style, _)| {
            font.weight == weight
                && font.style == style
                && font.family.strip_prefix(FAMILY_FOLDER) == Some(&format!("{family}.json"))
        })
        .map_or("Unknown", |(name, ..)| name)
}

pub const FONT_SIZES: &[(&str, f32)] = &[
    ("Size8", 8.0),
    ("Size9", 9.0),
    ("Size10", 10.0),
    ("Size11", 11.0),
    ("Size12", 12.0),
    ("Size14", 14.0),
    ("Size18", 18.0),
    ("Size24", 24.0),
    ("Size36", 36.0),
    ("Size48", 48.0),
    ("Size28", 28.0),
    ("Size32", 32.0),
    ("Size42", 42.0),
    ("Size60", 60.0),
    ("Size96", 96.0),
];

pub fn text_size_of(item: &str) -> Option<f32> {
    FONT_SIZES.iter().find(|(n, _)| *n == item).map(|&(_, s)| s)
}

/// The `Enum.FontSize` item a `TextSize` reads as: the smallest no smaller
/// than it (measured: 13 reads Size14), or the biggest.
pub fn font_size_of(text_size: f32) -> &'static str {
    FONT_SIZES
        .iter()
        .filter(|&&(_, s)| s >= text_size)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or("Size96", |(n, _)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_round_trips() {
        for (name, ..) in LEGACY_FONTS {
            let font = font_from_enum(name).unwrap();
            assert_eq!(enum_of_font(&font), *name);
        }
        let other = Font::new(
            "rbxassetid://12187365364",
            FontWeight::Regular,
            FontStyle::Normal,
        );
        assert_eq!(enum_of_font(&other), "Unknown");
        assert_eq!(font_size_of(13.0), "Size14");
        assert_eq!(font_size_of(500.0), "Size96");
        assert_eq!(text_size_of("Size24"), Some(24.0));
    }
}
