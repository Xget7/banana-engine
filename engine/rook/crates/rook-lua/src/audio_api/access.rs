//! AudioDeviceInput's user ID access list (`GetUserIdAccessList` and
//! `SetUserIdAccessList`), kept in the internal `AccessList` BinaryString
//! property so it replicates like the curve properties. Studio's encoding
//! of that hidden property isn't documented, so Rook writes its own:
//! each user ID is a little-endian `i64` in list order. A malformed value
//! reads as an empty list (Approximation).

use rbx_types::BinaryString;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;

/// The stored user IDs, in list order; empty for no list.
pub fn read_access_list(dom: &Dom, id: InstanceId) -> Vec<i64> {
    let Some(bytes) = dom.binary_property(id, "AccessList") else {
        return Vec::new();
    };
    let bytes: &[u8] = &bytes;
    if !bytes.len().is_multiple_of(8) {
        return Vec::new();
    }
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| i64::from_le_bytes(*c))
        .collect()
}

/// Store `ids` in list order.
pub fn write_access_list(dom: &mut Dom, id: InstanceId, ids: &[i64]) -> Result<(), DomError> {
    let mut bytes = Vec::with_capacity(ids.len() * 8);
    for id in ids {
        bytes.extend_from_slice(&id.to_le_bytes());
    }
    dom.set_property_by_name(
        id,
        "AccessList",
        Value::BinaryString(BinaryString::from(bytes)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_list_round_trips_and_rejects_malformed_bytes() {
        let mut dom = Dom::new();
        let input = dom.create_by_name("AudioDeviceInput").unwrap();
        assert_eq!(read_access_list(&dom, input), Vec::<i64>::new());
        write_access_list(&mut dom, input, &[1, 42, 0, i64::MAX]).unwrap();
        assert_eq!(read_access_list(&dom, input), [1, 42, 0, i64::MAX]);
        write_access_list(&mut dom, input, &[]).unwrap();
        assert!(read_access_list(&dom, input).is_empty());
        dom.set_property_by_name(
            input,
            "AccessList",
            Value::BinaryString(BinaryString::from(vec![1, 2, 3])),
        )
        .unwrap();
        assert!(read_access_list(&dom, input).is_empty());
    }
}
