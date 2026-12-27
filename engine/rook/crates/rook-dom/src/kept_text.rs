use crate::{Dom, InstanceId};

impl Dom {
    pub fn keep_text(&mut self, id: InstanceId, property: String, stored: Vec<u8>) {
        self.kept_text
            .entry(id)
            .or_default()
            .push((property, stored));
    }

    pub fn kept_text(&self, id: InstanceId) -> &[(String, Vec<u8>)] {
        self.kept_text.get(&id).map_or(&[], Vec::as_slice)
    }
}
