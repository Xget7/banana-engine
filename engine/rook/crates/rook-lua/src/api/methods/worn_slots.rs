/// HumanoidDescription's accessory properties, each a comma-separated list
/// of asset ids (Confirmed: creator-docs HumanoidDescription.HatAccessory),
/// with the avatar API's asset type ids that go in each and the
/// `Enum.AccessoryType` item an accessory put on from it gets.
pub(crate) const ACCESSORY_SLOTS: [(&str, u64, &str); 8] = [
    ("HatAccessory", 8, "Hat"),
    ("HairAccessory", 41, "Hair"),
    ("FaceAccessory", 42, "Face"),
    ("NeckAccessory", 43, "Neck"),
    ("ShouldersAccessory", 44, "Shoulder"),
    ("FrontAccessory", 45, "Front"),
    ("BackAccessory", 46, "Back"),
    ("WaistAccessory", 47, "Waist"),
];

/// HumanoidDescription's single-asset properties, with the avatar API's
/// asset type ids that go in each: 79 is a dynamic head, which a
/// description holds as its Head (Inference: the API lists no type 17
/// beside it).
pub(crate) const SINGLE_SLOTS: [(&str, &[u64]); 10] = [
    ("Shirt", &[11]),
    ("Pants", &[12]),
    ("GraphicTShirt", &[2]),
    ("Face", &[18]),
    ("Head", &[17, 79]),
    ("Torso", &[27]),
    ("LeftArm", &[29]),
    ("RightArm", &[28]),
    ("LeftLeg", &[30]),
    ("RightLeg", &[31]),
];

pub(crate) const LAYERED_SLOTS: [(&str, &str); 9] = [
    ("TShirtAccessory", "TShirt"),
    ("ShirtAccessory", "Shirt"),
    ("PantsAccessory", "Pants"),
    ("JacketAccessory", "Jacket"),
    ("SweaterAccessory", "Sweater"),
    ("ShortsAccessory", "Shorts"),
    ("LeftShoeAccessory", "LeftShoe"),
    ("RightShoeAccessory", "RightShoe"),
    ("DressSkirtAccessory", "DressSkirt"),
];

/// Where a worn asset goes on a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Slot {
    /// An [`ACCESSORY_SLOTS`] index.
    Accessory(u8),
    /// A [`SINGLE_SLOTS`] index.
    Single(u8),
    Layered(u8),
}

impl Slot {
    pub(crate) const SHIRT: Self = Self::Single(0);
    pub(crate) const PANTS: Self = Self::Single(1);
    pub(crate) const GRAPHIC: Self = Self::Single(2);
    pub(crate) const FACE: Self = Self::Single(3);
    pub(crate) const HEAD: Self = Self::Single(4);

    /// The description property it comes from.
    pub(crate) fn property(self) -> &'static str {
        match self {
            Self::Accessory(i) => ACCESSORY_SLOTS[usize::from(i)].0,
            Self::Single(i) => SINGLE_SLOTS[usize::from(i)].0,
            Self::Layered(i) => LAYERED_SLOTS[usize::from(i)].0,
        }
    }

    /// Whether it's a body part (the head included).
    pub(crate) fn is_body(self) -> bool {
        matches!(self, Self::Single(i) if i >= 4)
    }
}
