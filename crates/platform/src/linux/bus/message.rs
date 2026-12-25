//! What goes over D-Bus: numbers with their lowest byte first, at positions that are multiples of their
//! size.

use zeroize::Zeroizing;

const LOWEST_BYTE_FIRST: u8 = b'l';
const VERSION: u8 = 1;
const CALL: u8 = 1;
/// Structures and the entries of dictionaries start at multiples of it.
const STRUCTURE: usize = 8;

/// A method of another program. `takes` and `returns` are the types of the values, as D-Bus writes them.
pub(crate) struct Call<'a> {
    pub(crate) service: &'a str,
    pub(crate) path: &'a str,
    pub(crate) interface: &'a str,
    pub(crate) method: &'a str,
    pub(crate) takes: &'a str,
    pub(crate) returns: &'a str,
}

impl Call<'_> {
    /// None if it is too long.
    pub(super) fn message(&self, number: u32, body: &Writer) -> Option<Zeroizing<Vec<u8>>> {
        let mut message = Writer::default();
        let no_flags = 0;
        message
            .0
            .extend([LOWEST_BYTE_FIRST, CALL, no_flags, VERSION]);
        message.number(u32::try_from(body.0.len()).ok()?);
        message.number(number);
        message.array(STRUCTURE, |fields| {
            let texts = [
                (field::PATH, "o", self.path),
                (field::INTERFACE, "s", self.interface),
                (field::METHOD, "s", self.method),
                (field::SERVICE, "s", self.service),
            ];
            for (code, kind, text) in texts {
                fields.structure().0.push(code);
                fields.variant(kind).string(text);
            }
            if !self.takes.is_empty() {
                fields.structure().0.push(field::SIGNATURE);
                fields.variant("g").signature(self.takes);
            }
        });
        message.align(STRUCTURE);
        message.0.extend_from_slice(&body.0);
        Some(message.0)
    }
}

/// The parts of a header.
mod field {
    pub(super) const PATH: u8 = 1;
    pub(super) const INTERFACE: u8 = 2;
    pub(super) const METHOD: u8 = 3;
    pub(super) const ERROR: u8 = 4;
    pub(super) const ANSWERS: u8 = 5;
    pub(super) const SERVICE: u8 = 6;
    pub(super) const SIGNATURE: u8 = 8;
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Received {
    Answer,
    Error,
    Other,
}

/// What comes before the values of a message.
#[derive(Debug)]
pub(super) struct Header {
    pub(super) kind: Received,
    /// The number of the call.
    pub(super) answers: Option<u32>,
    /// The name of the error.
    pub(super) error: String,
    pub(super) signature: String,
}

pub(super) struct Sizes {
    pub(super) header: usize,
    pub(super) body: usize,
}

impl Header {
    /// So much tells how long the message is.
    pub(super) const START_BYTES: usize = 16;

    pub(super) fn sizes(start: &[u8; Self::START_BYTES]) -> Option<Sizes> {
        let mut reader = Reader::new(start.to_vec().into());
        let order = *reader.take(4)?.first()?;
        let body = reader.length()?;
        let _number = reader.number()?;
        let fields = reader.length()?;
        let header = fields.checked_add(Self::START_BYTES)?;
        (order == LOWEST_BYTE_FIRST).then_some(Sizes {
            header: header.checked_next_multiple_of(STRUCTURE)?,
            body,
        })
    }

    pub(super) fn parse(header: Vec<u8>) -> Option<Self> {
        let mut reader = Reader::new(header.into());
        let kind = match reader.take(4)?.get(1)? {
            2 => Received::Answer,
            3 => Received::Error,
            _ => Received::Other,
        };
        let mut parsed = Self {
            kind,
            answers: None,
            error: String::new(),
            signature: String::new(),
        };
        let _body = reader.number()?;
        let _number = reader.number()?;
        let end = reader.length()?.checked_add(reader.position)?;
        while reader.position < end {
            reader.structure()?;
            let code = *reader.take(1)?.first()?;
            match reader.signature()?.as_str() {
                "u" if code == field::ANSWERS => parsed.answers = Some(reader.number()?),
                "g" if code == field::SIGNATURE => parsed.signature = reader.signature()?,
                "s" if code == field::ERROR => parsed.error = reader.string()?,
                "u" => drop(reader.number()?),
                "g" => drop(reader.signature()?),
                "s" | "o" => drop(reader.string()?),
                _ => return None,
            }
        }
        Some(parsed)
    }
}

/// Collects the values of a message. Overwrites them at the end, because there may be secrets.
pub(crate) struct Writer(Zeroizing<Vec<u8>>);

impl Default for Writer {
    fn default() -> Self {
        // Growing would leave copies behind.
        const USUAL_BYTES: usize = 1 << 10;
        Self(Zeroizing::new(Vec::with_capacity(USUAL_BYTES)))
    }
}

impl Writer {
    fn align(&mut self, size: usize) -> &mut Self {
        let length = self.0.len().next_multiple_of(size);
        self.0.resize(length, 0);
        self
    }

    pub(crate) fn number(&mut self, number: u32) -> &mut Self {
        self.align(size_of::<u32>());
        self.0.extend(number.to_le_bytes());
        self
    }

    /// Also for paths of objects.
    pub(crate) fn string(&mut self, text: &str) -> &mut Self {
        self.bytes(text.as_bytes());
        self.0.push(0);
        self
    }

    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.array(1, |array| array.0.extend_from_slice(bytes))
    }

    fn signature(&mut self, text: &str) -> &mut Self {
        self.0.extend(u8::try_from(text.len()));
        self.0.extend_from_slice(text.as_bytes());
        self.0.push(0);
        self
    }

    /// The value follows.
    pub(crate) fn variant(&mut self, kind: &str) -> &mut Self {
        self.signature(kind)
    }

    /// The values in it follow.
    pub(crate) fn structure(&mut self) -> &mut Self {
        self.align(STRUCTURE)
    }

    /// `alignment` is that of the elements, which `write` adds.
    pub(crate) fn array(&mut self, alignment: usize, write: impl FnOnce(&mut Self)) -> &mut Self {
        self.number(0);
        let length_end = self.0.len();
        self.align(alignment);
        let start = self.0.len();
        write(self);
        let length = u32::try_from(self.0.len() - start).unwrap_or(u32::MAX);
        let place = self.0.get_mut(length_end - size_of::<u32>()..length_end);
        if let Some(place) = place {
            place.copy_from_slice(&length.to_le_bytes());
        }
        self
    }
}

/// Takes the values out of a message. None if there is something else.
pub(crate) struct Reader {
    bytes: Zeroizing<Vec<u8>>,
    position: usize,
}

impl Reader {
    pub(super) fn new(bytes: Zeroizing<Vec<u8>>) -> Self {
        Self { bytes, position: 0 }
    }

    fn align(&mut self, size: usize) -> Option<()> {
        self.position = self.position.checked_next_multiple_of(size)?;
        Some(())
    }

    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let end = self.position.checked_add(count)?;
        let taken = self.bytes.get(self.position..end)?;
        self.position = end;
        Some(taken)
    }

    pub(crate) fn number(&mut self) -> Option<u32> {
        self.align(size_of::<u32>())?;
        Some(u32::from_le_bytes(*self.take(4)?.as_array()?))
    }

    fn length(&mut self) -> Option<usize> {
        usize::try_from(self.number()?).ok()
    }

    pub(crate) fn string(&mut self) -> Option<String> {
        let text = self.bytes()?.to_vec();
        self.take(1)?;
        String::from_utf8(text).ok()
    }

    pub(crate) fn bytes(&mut self) -> Option<&[u8]> {
        let length = self.length()?;
        self.take(length)
    }

    fn signature(&mut self) -> Option<String> {
        let length = usize::from(*self.take(1)?.first()?);
        let text = self.take(length)?.to_vec();
        self.take(1)?;
        String::from_utf8(text).ok()
    }

    /// The value follows. None if it has another type.
    pub(crate) fn variant(&mut self, kind: &str) -> Option<()> {
        (self.signature()? == kind).then_some(())
    }

    /// The values in it follow.
    pub(crate) fn structure(&mut self) -> Option<()> {
        self.align(STRUCTURE)
    }

    /// An array of strings or paths.
    pub(crate) fn strings(&mut self) -> Option<Vec<String>> {
        let end = self.length()?.checked_add(self.position)?;
        let mut strings = Vec::new();
        while self.position < end {
            strings.push(self.string()?);
        }
        Some(strings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back() {
        let mut writer = Writer::default();
        writer.string("a").number(7).bytes(b"secret").variant("ao");
        writer.array(4, |paths| {
            paths.string("/first").string("/second");
        });
        writer.structure().string("");
        let mut reader = Reader::new(writer.0);
        assert_eq!(reader.string().unwrap(), "a");
        assert_eq!(reader.number(), Some(7));
        assert_eq!(reader.bytes(), Some(&b"secret"[..]));
        reader.variant("ao").unwrap();
        assert_eq!(reader.strings().unwrap(), ["/first", "/second"]);
        reader.structure().unwrap();
        assert_eq!(reader.string().unwrap(), "");
        assert_eq!(reader.number(), None);
    }

    #[test]
    fn a_header_tells_its_length_and_the_types() {
        let call = Call {
            service: "org.example",
            path: "/",
            interface: "org.example.Interface",
            method: "Method",
            takes: "s",
            returns: "",
        };
        let mut body = Writer::default();
        body.string("text");
        let message = call.message(3, &body).unwrap();
        let sizes = Header::sizes(message.first_chunk().unwrap()).unwrap();
        assert_eq!(sizes.header + sizes.body, message.len());
        let header = Header::parse(message[..sizes.header].to_vec()).unwrap();
        assert_eq!(header.kind, Received::Other);
        assert_eq!(header.signature, "s");
        assert_eq!(header.answers, None);
    }

    #[test]
    fn wrong_lengths_are_no_values() {
        for bytes in [&[255; 8][..], &[4, 0, 0, 0, 1], &[]] {
            assert_eq!(Reader::new(bytes.to_vec().into()).string(), None);
            assert_eq!(Reader::new(bytes.to_vec().into()).strings(), None);
        }
    }
}
