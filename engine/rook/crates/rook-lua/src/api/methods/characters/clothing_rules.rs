use super::rule_settings::{Category, Setting};
use super::worn::Slot;

const CLASSIC: [(&str, Slot); 3] = [
    ("ClassicShirtsAccessoryOverride", Slot::SHIRT),
    ("ClassicPantsAccessoryOverride", Slot::PANTS),
    ("ClassicTShirtsAccessoryOverride", Slot::GRAPHIC),
];

const LAYERED: [&str; 9] = [
    "TShirtAccessoryOverride",
    "ShirtAccessoryOverride",
    "PantsAccessoryOverride",
    "JacketAccessoryOverride",
    "SweaterAccessoryOverride",
    "ShortsAccessoryOverride",
    "LeftShoesAccessoryOverride",
    "RightShoesAccessoryOverride",
    "DressSkirtAccessoryOverride",
];

#[derive(Debug, Clone, Copy)]
pub(super) struct ClothingRules {
    classic: [i64; CLASSIC.len()],
    layered: [i64; LAYERED.len()],
}

impl Default for ClothingRules {
    fn default() -> Self {
        Self {
            classic: [-1; CLASSIC.len()],
            layered: [-1; LAYERED.len()],
        }
    }
}

impl Category for ClothingRules {
    const CLASS: &'static str = "AvatarClothingRules";

    fn read(&mut self, name: &str, setting: Setting) -> Option<()> {
        if let Some(i) = CLASSIC.iter().position(|(n, _)| *n == name) {
            self.classic[i] = setting.asset()?;
        } else if let Some(i) = LAYERED.iter().position(|n| *n == name) {
            self.layered[i] = setting.asset()?;
        } else {
            match name {
                "ClothingMode" => (setting.item()? == "PlayerChoice").then_some(())?,
                "LimitBounds" => _ = setting.percentages()?,
                _ => return None,
            }
        }
        Some(())
    }
}

impl ClothingRules {
    pub(super) fn overrides(&self, r15: bool) -> impl Iterator<Item = (Slot, i64)> {
        let classic = CLASSIC
            .iter()
            .zip(self.classic)
            .map(|((_, s), id)| (*s, id));
        let layered = (0u8..)
            .zip(self.layered)
            .map(|(i, id)| (Slot::Layered(i), id))
            .filter(move |_| r15);
        classic.chain(layered).filter(|&(_, id)| id >= 0)
    }
}
