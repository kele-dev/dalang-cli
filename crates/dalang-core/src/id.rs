//! Task ids: 26 characters of Crockford base32, sortable by time like a ULID
//! (48 bits of milliseconds, then 80 random bits).

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Builds an id from a millisecond timestamp and 80 bits of randomness.
pub fn task_id(unix_ms: u64, random: u128) -> String {
    let value: u128 =
        (u128::from(unix_ms & 0xFFFF_FFFF_FFFF) << 80) | (random & ((1u128 << 80) - 1));
    (0..26)
        .rev()
        .map(|i| ALPHABET[((value >> (i * 5)) & 0x1F) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_26_chars_and_sort_by_time() {
        let a = task_id(1_797_871_202_000, 0xFFFF_FFFF_FFFF_FFFF_FFFF);
        let b = task_id(1_797_871_202_001, 0);
        assert_eq!(a.len(), 26);
        assert!(a < b);
        assert!(a.chars().all(|c| ALPHABET.contains(&(c as u8))));
        assert_eq!(task_id(0, 0), "00000000000000000000000000");
    }
}
