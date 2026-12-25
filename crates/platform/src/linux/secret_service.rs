//! Keeps the key for the secrets of Meow in the Secret Service, such as the keyring of GNOME.
//!
//! The service would ask the user for a password to unlock or create a place for keys. Meow never lets
//! it: it does not start the prompts that the service returns.

use std::{
    io,
    time::{Duration, Instant},
};

use super::bus::{Bus, Call, Reader, Writer};
use crate::secret::{
    OpenedSecret, ProtectedSecret, SecretError,
    wrapping::{self, FoundKeys, Key, KeyStore},
};

/// For everything together, including the start of the service.
const PATIENCE: Duration = Duration::from_secs(5);

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
/// Stands for no object.
const NOTHING: &str = "/";
/// How the service finds the key again. Has to stay the same.
const ATTRIBUTES: [(&str, &str); 2] = [("application", "meow"), ("purpose", "protected secrets")];
/// The user sees it in the program for their passwords.
const LABEL: &str = "Meow Safe Storage";

pub(crate) fn protect_secret(secret: &[u8]) -> Result<ProtectedSecret, SecretError> {
    wrapping::protect(SecretService::connect, secret)
}

pub(crate) fn open_secret(protected: &[u8]) -> Result<OpenedSecret, SecretError> {
    wrapping::open(SecretService::connect, protected)
}

struct SecretService {
    bus: Bus,
    session: String,
}

impl KeyStore for SecretService {
    fn keys(&mut self) -> Result<FoundKeys, SecretError> {
        self.find().map_err(SecretError::Unavailable)
    }

    fn add(&mut self, key: &Key) -> Result<(), SecretError> {
        self.create(key).map_err(SecretError::Unavailable)
    }
}

impl SecretService {
    fn connect() -> Result<Self, SecretError> {
        Self::open(Instant::now() + PATIENCE).map_err(SecretError::Unavailable)
    }

    fn open(deadline: Instant) -> io::Result<Self> {
        let mut bus = Bus::connect(deadline)?;
        let mut body = Writer::default();
        // The bus belongs to the user. Whoever can listen there can ask for the key as well.
        body.string("plain").variant("s").string("");
        let call = service_call("OpenSession", "sv", "vo");
        let session = bus.call(&call, &body, |reply| {
            reply.variant("s")?;
            reply.string()?;
            reply.string()
        })?;
        Ok(Self { bus, session })
    }

    /// Looks into each open place on its own: when asked about all of them, some services let the user
    /// unlock the others first.
    fn find(&mut self) -> io::Result<FoundKeys> {
        let interface = "org.freedesktop.Secret.Service";
        let read = Reader::strings;
        let places = self.property(SERVICE_PATH, interface, "Collections", "ao", read)?;
        // Without a place for new keys, the service has not opened its usual one yet.
        let mut complete = self.place_for_new()?.is_some();
        let mut keys = Vec::new();
        for place in places {
            if self.is_locked(&place)? {
                complete = false;
                continue;
            }
            for item in self.items(&place)? {
                keys.extend(self.key(&item)?);
            }
        }
        Ok(FoundKeys { keys, complete })
    }

    fn items(&mut self, place: &str) -> io::Result<Vec<String>> {
        let mut body = Writer::default();
        attributes(&mut body);
        let call = Call {
            service: SERVICE,
            path: place,
            interface: "org.freedesktop.Secret.Collection",
            method: "SearchItems",
            takes: "a{ss}",
            returns: "ao",
        };
        self.bus.call(&call, &body, Reader::strings)
    }

    /// The key in an item. None if there is something else.
    fn key(&mut self, item: &str) -> io::Result<Option<Key>> {
        let mut body = Writer::default();
        body.string(&self.session);
        let call = Call {
            service: SERVICE,
            path: item,
            interface: "org.freedesktop.Secret.Item",
            method: "GetSecret",
            takes: "o",
            returns: "(oayays)",
        };
        self.bus.call(&call, &body, |reply| {
            reply.structure()?;
            reply.string()?;
            reply.bytes()?;
            Some(Key::new(reply.bytes()?))
        })
    }

    fn place_for_new(&mut self) -> io::Result<Option<String>> {
        let mut body = Writer::default();
        body.string("default");
        let call = service_call("ReadAlias", "s", "o");
        let place = self.bus.call(&call, &body, Reader::string)?;
        Ok(Some(place).filter(|place| place != NOTHING))
    }

    fn is_locked(&mut self, place: &str) -> io::Result<bool> {
        let interface = "org.freedesktop.Secret.Collection";
        let locked = self.property(place, interface, "Locked", "b", Reader::number)?;
        Ok(locked != 0)
    }

    fn property<Value>(
        &mut self,
        path: &str,
        interface: &str,
        name: &str,
        kind: &str,
        read: impl FnOnce(&mut Reader) -> Option<Value>,
    ) -> io::Result<Value> {
        let mut body = Writer::default();
        body.string(interface).string(name);
        let call = Call {
            service: SERVICE,
            path,
            interface: "org.freedesktop.DBus.Properties",
            method: "Get",
            takes: "ss",
            returns: "v",
        };
        self.bus.call(&call, &body, |reply| {
            reply.variant(kind)?;
            read(reply)
        })
    }

    fn create(&mut self, key: &Key) -> io::Result<()> {
        let place = self.place_for_new()?;
        let place = place.ok_or_else(|| io::Error::other("there is no place for new keys"))?;
        let mut body = Writer::default();
        body.array(8, |properties| {
            let name = "org.freedesktop.Secret.Item.Label";
            properties.structure().string(name);
            properties.variant("s").string(LABEL);
            let name = "org.freedesktop.Secret.Item.Attributes";
            properties.structure().string(name).variant("a{ss}");
            attributes(properties);
        });
        body.structure().string(&self.session);
        body.bytes(&[]).bytes(key.reveal());
        body.string("application/octet-stream");
        let replace = 0;
        body.number(replace);
        let call = Call {
            service: SERVICE,
            path: &place,
            interface: "org.freedesktop.Secret.Collection",
            method: "CreateItem",
            takes: "a{sv}(oayays)b",
            returns: "oo",
        };
        let item = self.bus.call(&call, &body, Reader::string)?;
        if item == NOTHING {
            return Err(io::Error::other("the service wants to ask the user first"));
        }
        Ok(())
    }
}

fn service_call<'a>(method: &'a str, takes: &'a str, returns: &'a str) -> Call<'a> {
    Call {
        service: SERVICE,
        path: SERVICE_PATH,
        interface: "org.freedesktop.Secret.Service",
        method,
        takes,
        returns,
    }
}

fn attributes(body: &mut Writer) {
    body.array(8, |attributes| {
        for (name, value) in ATTRIBUTES {
            attributes.structure().string(name).string(value);
        }
    });
}
