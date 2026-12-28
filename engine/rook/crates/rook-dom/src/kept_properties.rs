use crate::{Dom, InstanceId};

#[derive(Clone, Debug)]
pub struct KeptProperty {
    pub property: String,
    pub type_name: String,
    pub stored: Vec<u8>,
}

impl Dom {
    pub fn keep_property(&mut self, id: InstanceId, value: KeptProperty) {
        self.kept_properties.entry(id).or_default().push(value);
    }

    pub fn kept_properties(&self, id: InstanceId) -> &[KeptProperty] {
        self.kept_properties.get(&id).map_or(&[], Vec::as_slice)
    }
}
