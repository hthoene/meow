use super::*;

/// A system with these keys.
#[derive(Default)]
struct System {
    keys: Vec<Vec<u8>>,
    locked: bool,
    added: usize,
}

impl KeyStore for &mut System {
    fn keys(&mut self) -> Result<FoundKeys, SecretError> {
        let keys = self.keys.iter().filter_map(|key| Key::new(key)).collect();
        let keys = if self.locked { Vec::new() } else { keys };
        let complete = !self.locked;
        Ok(FoundKeys { keys, complete })
    }

    fn add(&mut self, key: &Key) -> Result<(), SecretError> {
        self.keys.push(key.reveal().to_owned());
        self.added += 1;
        Ok(())
    }
}

fn missing() -> Result<&'static mut System, SecretError> {
    Err(SecretError::Unavailable(io::ErrorKind::NotFound.into()))
}

#[test]
fn all_secrets_share_one_key_of_the_system() {
    let mut system = System::default();
    for secret in [&b"first"[..], b"second", b""] {
        let protected = protect(|| Ok(&mut system), secret).unwrap();
        assert_eq!(protected.protection, Protection::System);
        let opened = open(|| Ok(&mut system), &protected.bytes).unwrap();
        assert_eq!(*opened.secret, secret);
        assert_eq!(opened.protection, Protection::System);
    }
    assert_eq!(system.added, 1);
}

#[test]
fn a_missing_system_leads_to_weak_protection() {
    let protected = protect(missing, b"secret").unwrap();
    assert_eq!(protected.protection, Protection::Weak);
    let opened = open(missing, &protected.bytes).unwrap();
    assert_eq!(*opened.secret, b"secret");
    assert_eq!(opened.protection, Protection::Weak);
}

#[test]
fn a_locked_system_gets_no_second_key() {
    let mut system = System::default();
    let protected = protect(|| Ok(&mut system), b"secret").unwrap();
    system.locked = true;
    let second = protect(|| Ok(&mut system), b"secret").unwrap();
    assert_eq!(second.protection, Protection::Weak);
    assert_eq!(system.added, 1);
    let opened = open(|| Ok(&mut system), &protected.bytes);
    assert!(matches!(opened, Err(SecretError::Unavailable(_))));
    system.locked = false;
    assert!(open(|| Ok(&mut system), &protected.bytes).is_ok());
}

#[test]
fn a_missing_key_differs_from_a_missing_system() {
    let mut system = System::default();
    let protected = protect(|| Ok(&mut system), b"secret").unwrap();
    let opened = open(missing, &protected.bytes);
    assert!(matches!(opened, Err(SecretError::Unavailable(_))));

    let mut new = System::default();
    let opened = open(|| Ok(&mut new), &protected.bytes);
    assert!(matches!(opened, Err(SecretError::Lost)));
    protect(|| Ok(&mut new), b"other").unwrap();
    let opened = open(|| Ok(&mut new), &protected.bytes);
    assert!(matches!(opened, Err(SecretError::Lost)));

    // The right key among others.
    new.keys.append(&mut system.keys);
    assert!(open(|| Ok(&mut new), &protected.bytes).is_ok());
}

#[test]
fn changed_and_cut_secrets_are_damaged() {
    let mut system = System::default();
    let strong = protect(|| Ok(&mut system), b"secret").unwrap().bytes;
    let weak = protect(missing, b"secret").unwrap().bytes;
    for bytes in [strong, weak] {
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        for damaged in [&*changed, &bytes[..bytes.len() - 1], &bytes[..1]] {
            let opened = open(|| Ok(&mut system), damaged);
            assert!(matches!(opened, Err(SecretError::Damaged)));
        }
    }
}
