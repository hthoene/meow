//! A set of several hundred thousand domains in little memory.

use sha2::{Digest, Sha256};

const HASH_SIZE_BYTES: usize = 8;
/// How many hashes share an entry of the index on average.
const HASHES_PER_BUCKET: usize = 8;

/// The part of a cryptographic digest that stands for a domain. With a simpler one, someone could register
/// a domain that shares its hash with a well-known website and get that website listed.
pub(crate) fn hash(domain: &str) -> u64 {
    let digest: [u8; 32] = Sha256::digest(domain.as_bytes()).into();
    digest
        .first_chunk()
        .map_or(0, |start| u64::from_le_bytes(*start))
}

/// The hashes in ascending order, and where those with the same first bits begin.
#[derive(Default)]
pub(crate) struct Domains {
    hashes: Vec<u64>,
    starts: Vec<u32>,
    index_bits: u32,
}

impl Domains {
    /// Reads what [`Self::to_bytes`] returned. Returns none if it is damaged.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (hashes, rest) = bytes.as_chunks::<HASH_SIZE_BYTES>();
        let hashes: Vec<u64> = hashes.iter().copied().map(u64::from_le_bytes).collect();
        (rest.is_empty() && hashes.is_sorted()).then(|| Self::with_index(hashes))
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        self.hashes
            .iter()
            .flat_map(|hash| hash.to_le_bytes())
            .collect()
    }

    pub(crate) fn len(&self) -> usize {
        self.hashes.len()
    }

    pub(crate) fn contains(&self, hash: u64) -> bool {
        let bucket = self.bucket(hash);
        let bound = |bucket| {
            let start = self.starts.get(bucket).copied();
            start.and_then(|start| usize::try_from(start).ok())
        };
        let range = bound(bucket).zip(bound(bucket + 1));
        range
            .and_then(|(start, end)| self.hashes.get(start..end))
            .is_some_and(|hashes| hashes.contains(&hash))
    }

    fn with_index(hashes: Vec<u64>) -> Self {
        let buckets = (hashes.len() / HASHES_PER_BUCKET)
            .next_power_of_two()
            .max(2);
        let mut domains = Self {
            starts: Vec::with_capacity(buckets + 1),
            index_bits: buckets.trailing_zeros(),
            hashes,
        };
        let mut start = 0;
        for bucket in 0..=buckets {
            let rest = domains.hashes.get(start..).unwrap_or_default();
            start += rest
                .iter()
                .take_while(|hash| domains.bucket(**hash) < bucket)
                .count();
            domains
                .starts
                .push(u32::try_from(start).unwrap_or(u32::MAX));
        }
        domains
    }

    fn bucket(&self, hash: u64) -> usize {
        usize::try_from(hash >> (u64::BITS - self.index_bits.max(1))).unwrap_or(usize::MAX)
    }
}

impl<'a> FromIterator<&'a str> for Domains {
    fn from_iter<T: IntoIterator<Item = &'a str>>(domains: T) -> Self {
        let mut hashes: Vec<u64> = domains.into_iter().map(hash).collect();
        hashes.sort_unstable();
        hashes.dedup();
        hashes.shrink_to_fit();
        Self::with_index(hashes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_the_added_domains_are_found_even_after_a_restart() {
        for count in [0, 1, 7, 5000] {
            let names: Vec<String> = (0..count).map(|index| format!("{index}.example")).collect();
            let added: Domains = names.iter().map(String::as_str).collect();
            let loaded = Domains::from_bytes(&added.to_bytes()).unwrap();

            for domains in [&added, &loaded] {
                assert_eq!(domains.len(), count);
                assert!(names.iter().all(|name| domains.contains(hash(name))));
                assert!((0..5000).all(|index| !domains.contains(hash(&format!("{index}.other")))));
            }
        }
    }

    #[test]
    fn damaged_files_are_recognized() {
        let domains: Domains = ["a.example", "b.example"].into_iter().collect();
        let mut bytes = domains.to_bytes();
        bytes.rotate_left(HASH_SIZE_BYTES);

        assert!(Domains::from_bytes(&bytes).is_none());
        assert!(Domains::from_bytes(&bytes[1..]).is_none());
    }
}
