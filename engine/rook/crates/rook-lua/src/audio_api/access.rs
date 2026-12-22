//! AudioDeviceInput's user ID access list (`GetUserIdAccessList` and
//! `SetUserIdAccessList`), kept in the internal `AccessList` BinaryString
//! property so it replicates like the curve properties. Studio's encoding
//! of that hidden property isn't documented, so Rook writes its own:
//! each user ID is a little-endian `i64`, in the order Studio reads them
//! back. A malformed value reads as an empty list (Approximation).

use rbx_types::BinaryString;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::Value;

/// The stored user IDs, in stored order; empty for no list.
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

/// Store the distinct `ids`, in the order of the hash set Studio keeps
/// them in (measured, docs/behavior/audio/audio-api.md).
pub fn write_access_list(dom: &mut Dom, id: InstanceId, ids: &[i64]) -> Result<(), DomError> {
    let ids = hash_order(ids);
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

const FIRST_SLOTS: usize = 4;

fn hash_order(ids: &[i64]) -> Vec<i64> {
    let mut slots = vec![None; FIRST_SLOTS];
    let mut held = 0;
    for &id in ids {
        if (held + 1) * 4 >= slots.len() * 3 {
            let mut grown = vec![None; slots.len() * 2];
            for kept in slots.into_iter().flatten() {
                place(&mut grown, kept);
            }
            slots = grown;
        }
        held += usize::from(place(&mut slots, id));
    }
    slots.into_iter().flatten().collect()
}

fn place(slots: &mut [Option<i64>], id: i64) -> bool {
    let mask = slots.len() - 1;
    let mut at = id.wrapping_mul(37) as usize & mask;
    let mut step = 0;
    while let Some(held) = slots[at] {
        if held == id {
            return false;
        }
        step += 1;
        at = (at + step) & mask;
    }
    slots[at] = Some(id);
    true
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
        assert_eq!(read_access_list(&dom, input), [0, 42, i64::MAX, 1]);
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

    #[test]
    fn ids_read_back_in_the_order_studio_gives() {
        let up_to = |last: i64| hash_order(&(1..=last).collect::<Vec<_>>());
        assert_eq!(up_to(3), [2, 1, 3]);
        assert_eq!(up_to(4), [2, 4, 1, 3]);
        assert_eq!(up_to(5), [5, 2, 4, 1, 3]);
        assert_eq!(up_to(6), [4, 1, 5, 2, 6, 3]);
        assert_eq!(up_to(8), [7, 4, 1, 8, 5, 2, 6, 3]);
        assert_eq!(up_to(12), [7, 1, 8, 2, 9, 3, 10, 4, 11, 5, 12, 6]);
        assert_eq!(
            up_to(24),
            [
                7, 14, 21, 2, 9, 16, 23, 4, 11, 18, 6, 13, 20, 1, 8, 15, 22, 3, 10, 17, 24, 5, 12,
                19
            ]
        );
        let falling: Vec<i64> = (1..=9).rev().collect();
        assert_eq!(hash_order(&falling), [7, 4, 1, 8, 5, 2, 9, 6, 3]);
    }
}
