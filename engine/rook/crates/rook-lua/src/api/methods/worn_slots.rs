pub const ACCESSORY_SLOTS: [(&str, u64, &str); 8] = [
    ("HatAccessory", 8, "Hat"),
    ("HairAccessory", 41, "Hair"),
    ("FaceAccessory", 42, "Face"),
    ("NeckAccessory", 43, "Neck"),
    ("ShouldersAccessory", 44, "Shoulder"),
    ("FrontAccessory", 45, "Front"),
    ("BackAccessory", 46, "Back"),
    ("WaistAccessory", 47, "Waist"),
];

pub const SINGLE_SLOTS: [(&str, &[u64]); 10] = [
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

pub const LAYERED_SLOTS: [(&str, &str); 9] = [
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    Accessory(u8),
    Single(u8),
    Layered(u8),
}

impl Slot {
    pub const SHIRT: Self = Self::Single(0);
    pub const PANTS: Self = Self::Single(1);
    pub const GRAPHIC: Self = Self::Single(2);
    pub const FACE: Self = Self::Single(3);
    pub const HEAD: Self = Self::Single(4);

    pub fn property(self) -> &'static str {
        match self {
            Self::Accessory(i) => ACCESSORY_SLOTS[usize::from(i)].0,
            Self::Single(i) => SINGLE_SLOTS[usize::from(i)].0,
            Self::Layered(i) => LAYERED_SLOTS[usize::from(i)].0,
        }
    }

    pub fn is_body(self) -> bool {
        matches!(self, Self::Single(i) if i >= 4)
    }
}
