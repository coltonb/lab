//! What the byte formats and digests share. Each format is still its own, so that
//! either can change alone.

/// Where an FNV-1a hash starts.
pub const FNV: u32 = 0x811c_9dc5;

/// FNV-1a, a word at a time.
pub fn fnv(hash: u32, word: u32) -> u32 {
    (hash ^ word).wrapping_mul(0x0100_0193)
}

/// The first `N` bytes, taken off `bytes`.
pub fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*first)
}
