const SERVER: f64 = 1.0;
const UNSET_CLIENT: f64 = 2.0;
const UNSET_DRAWN: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Density(Option<f32>);

impl Density {
    pub(crate) fn configured(density: f32) -> Option<Self> {
        (density.is_finite() && density > 0.0).then_some(Self(Some(density)))
    }

    pub(crate) fn drawn(self) -> f32 {
        self.0.unwrap_or(UNSET_DRAWN)
    }

    pub(crate) fn measured(self, client: bool) -> f64 {
        if client {
            self.0.map_or(UNSET_CLIENT, f64::from)
        } else {
            SERVER
        }
    }
}
