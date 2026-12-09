//! Sentinel framing for serial links (`UxAS.Common.Sentinel_Serial_Buffers`).
//!
//! A payload is framed as
//!
//! ```text
//! +=+=+=+= <payload size> #@#@#@#@ <payload> !%!%!%!% <checksum> ?^?^?^?^
//! ```
//!
//! (without the spaces), where the size is the decimal payload length in bytes
//! and the checksum is the decimal sum of all payload bytes. A
//! [`SentinelSerialBuffer`] accumulates received chunks and extracts one
//! complete, valid payload at a time.
//!
//! The Ada package only implements the checksum; its other operations are
//! unimplemented stubs (they raise `Program_Error`). This port implements all
//! of them following the C++ original (`UxAS_SentinelSerialBuffer.cpp`). The
//! static C++ functions are free functions here. Unlike the C++ `std::string`
//! and the Ada `Dynamic_String` (bounded to 2048 characters) the buffer works
//! on byte slices, so payloads need not be valid UTF-8, and its size is not
//! bounded.

/// Type name used when logging.
pub const TYPE_NAME: &str = "SerialStringSentinel";

/// Capacity of the Ada buffer. Informational only: the Rust buffer is not
/// bounded.
pub const SENTINEL_BUFFER_MAX_CAPACITY: usize = 2 * 1024;

/// Sentinel preceding the payload size.
pub const SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE: &str = "+=+=+=+=";
/// Length of [`SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE`].
pub const SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_SIZE: usize =
    SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE.len();
/// Repeating unit of [`SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE`].
pub const SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_BASE: &str = "+=";
/// Length of [`SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_BASE`].
pub const SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_BASE_SIZE: usize =
    SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_BASE.len();

/// Sentinel following the payload size.
pub const SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE: &str = "#@#@#@#@";
/// Length of [`SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE`].
pub const SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_SIZE: usize = SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE.len();
/// Repeating unit of [`SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE`].
pub const SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_BASE: &str = "#@";
/// Length of [`SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_BASE`].
pub const SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_BASE_SIZE: usize =
    SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_BASE.len();

/// Sentinel preceding the checksum.
pub const SERIAL_SENTINEL_BEFORE_CHECKSUM: &str = "!%!%!%!%";
/// Length of [`SERIAL_SENTINEL_BEFORE_CHECKSUM`].
pub const SERIAL_SENTINEL_BEFORE_CHECKSUM_SIZE: usize = SERIAL_SENTINEL_BEFORE_CHECKSUM.len();
/// Repeating unit of [`SERIAL_SENTINEL_BEFORE_CHECKSUM`].
pub const SERIAL_SENTINEL_BEFORE_CHECKSUM_BASE: &str = "!%";
/// Length of [`SERIAL_SENTINEL_BEFORE_CHECKSUM_BASE`].
pub const SERIAL_SENTINEL_BEFORE_CHECKSUM_BASE_SIZE: usize =
    SERIAL_SENTINEL_BEFORE_CHECKSUM_BASE.len();

/// Sentinel following the checksum.
pub const SERIAL_SENTINEL_AFTER_CHECKSUM: &str = "?^?^?^?^";
/// Length of [`SERIAL_SENTINEL_AFTER_CHECKSUM`].
pub const SERIAL_SENTINEL_AFTER_CHECKSUM_SIZE: usize = SERIAL_SENTINEL_AFTER_CHECKSUM.len();
/// Repeating unit of [`SERIAL_SENTINEL_AFTER_CHECKSUM`].
pub const SERIAL_SENTINEL_AFTER_CHECKSUM_BASE: &str = "?^";
/// Length of [`SERIAL_SENTINEL_AFTER_CHECKSUM_BASE`].
pub const SERIAL_SENTINEL_AFTER_CHECKSUM_BASE_SIZE: usize =
    SERIAL_SENTINEL_AFTER_CHECKSUM_BASE.len();

/// The base strings of the four sentinels, in framing order.
const SENTINEL_BASES: [&str; 4] = [
    SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_BASE,
    SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE_BASE,
    SERIAL_SENTINEL_BEFORE_CHECKSUM_BASE,
    SERIAL_SENTINEL_AFTER_CHECKSUM_BASE,
];

/// The characters allowed in the payload size and checksum fields.
pub const VALID_INTEGER_DIGITS: &str = "1234567890";

/// First index of `needle` in `hay`. `needle` must not be empty.
fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Last index of `needle` in `hay` starting at or before `pos`, like C++
/// `std::string::rfind`. `None` for `pos` stands for `std::string::npos`
/// (search the whole string).
fn rfind(hay: &[u8], needle: &[u8], pos: Option<usize>) -> Option<usize> {
    let n = needle.len();
    if n > hay.len() {
        return None;
    }
    let max_start = hay.len() - n;
    let start = pos.map_or(max_start, |p| p.min(max_start));
    (0..=start).rev().find(|&i| hay[i..i + n] == *needle)
}

/// `buf[start..end]`, or an empty slice if the range is invalid.
fn slice(buf: &[u8], start: usize, end: usize) -> &[u8] {
    buf.get(start..end).unwrap_or_default()
}

/// Parse a size or checksum field: only decimal digits are allowed, and the
/// value must fit in an `i32` (the C++ original uses `std::stoi`).
fn parse_digits(text: &[u8]) -> Option<i32> {
    if !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(text).ok()?.parse().ok()
}

fn frame_is_valid(size_digits: &[u8], checksum_digits: &[u8], payload: &[u8]) -> bool {
    match (parse_digits(size_digits), parse_digits(checksum_digits)) {
        (Some(size), Some(checksum)) => {
            let size_ok = i32::try_from(payload.len()).is_ok_and(|len| len == size);
            let calculated = calculated_checksum(payload) as i32;
            size_ok && calculated == checksum
        }
        _ => false,
    }
}

/// Sum of all bytes of `data`, wrapping on overflow
/// (`Calculated_Checksum`, `calculateChecksum`).
pub fn calculated_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for &byte in data {
        sum = sum.wrapping_add(u32::from(byte));
    }
    sum
}

/// Wrap `data` in the sentinel framing (`Create_Sentinelized_String`).
///
/// Data containing the sentinel base strings is still framed (the C++
/// original only logs a notice); see [`get_detect_sentinel_base_strings_message`].
pub fn create_sentinelized_string(data: &[u8]) -> Vec<u8> {
    let mut framed = Vec::with_capacity(data.len() + 64);
    framed.extend_from_slice(SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE.as_bytes());
    framed.extend_from_slice(data.len().to_string().as_bytes());
    framed.extend_from_slice(SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE.as_bytes());
    framed.extend_from_slice(data);
    framed.extend_from_slice(SERIAL_SENTINEL_BEFORE_CHECKSUM.as_bytes());
    framed.extend_from_slice(calculated_checksum(data).to_string().as_bytes());
    framed.extend_from_slice(SERIAL_SENTINEL_AFTER_CHECKSUM.as_bytes());
    framed
}

/// Describe which sentinel base strings occur in `data`, or `None` if none do
/// (`Get_Detect_Sentinel_Base_Strings_Message`).
///
/// Example: ``Found `+=` substring in position 3; found `#@` substring in
/// position 9``.
pub fn get_detect_sentinel_base_strings_message(data: &[u8]) -> Option<String> {
    let mut message: Option<String> = None;
    for base in SENTINEL_BASES {
        if let Some(pos) = find(data, base.as_bytes()) {
            let piece = format!("`{base}` substring in position {pos}");
            let text = match message {
                None => format!("Found {piece}"),
                Some(previous) => format!("{previous}; found {piece}"),
            };
            message = Some(text);
        }
    }
    message
}

/// Accumulates received data and extracts sentinel framed payloads
/// (`Sentinel_Serial_Buffer`).
#[derive(Debug, Clone, Default)]
pub struct SentinelSerialBuffer {
    data: Vec<u8>,
    /// Number of payloads returned.
    pub valid_deserialize_count: u32,
    /// Number of complete frames rejected (bad size, checksum or fields).
    pub invalid_deserialize_count: u32,
    /// Number of times data preceding a frame was discarded.
    pub disregarded_data_count: u32,
}

impl SentinelSerialBuffer {
    /// Create an empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The data received so far that has not yet been consumed.
    pub fn buffered(&self) -> &[u8] {
        &self.data
    }

    /// Append `new_data_chunk` and return the next complete valid payload, or
    /// an empty vector if there is none (yet).
    ///
    /// Call again with an empty chunk to drain further frames that arrived in
    /// the same chunk. As in the C++ original, an empty payload cannot be
    /// distinguished from "no payload". Invalid frames are discarded and
    /// counted; a frame whose size or checksum field is empty or exceeds
    /// `i32::MAX` is invalid (the C++ original throws in that case).
    pub fn get_next_payload_string(&mut self, new_data_chunk: &[u8]) -> Vec<u8> {
        self.data.extend_from_slice(new_data_chunk);
        let aft_checksum = match find(&self.data, SERIAL_SENTINEL_AFTER_CHECKSUM.as_bytes()) {
            Some(index) => index,
            None => return Vec::new(),
        };
        let inspect_length = aft_checksum + SERIAL_SENTINEL_AFTER_CHECKSUM.len();

        let bef_checksum = rfind(
            &self.data,
            SERIAL_SENTINEL_BEFORE_CHECKSUM.as_bytes(),
            Some(aft_checksum),
        );
        let aft_payload_sz = rfind(
            &self.data,
            SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE.as_bytes(),
            bef_checksum,
        );
        let bef_payload_sz = rfind(
            &self.data,
            SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE.as_bytes(),
            aft_payload_sz,
        );
        let found = bef_checksum.zip(aft_payload_sz).zip(bef_payload_sz);
        let Some(((bef_checksum, aft_payload_sz), bef_payload_sz)) = found else {
            // erase the invalid data segment
            self.data = self.data.split_off(inspect_length);
            return Vec::new();
        };

        let whole: Vec<u8> = self.data.drain(bef_payload_sz..inspect_length).collect();
        if bef_payload_sz > 0 {
            // disregard the data preceding the frame
            self.disregarded_data_count = self.disregarded_data_count.wrapping_add(1);
            self.data = self.data.split_off(bef_payload_sz);
        }
        // indices relative to the start of the frame
        let aft_payload_sz = aft_payload_sz - bef_payload_sz;
        let bef_checksum = bef_checksum - bef_payload_sz;
        let aft_checksum = aft_checksum - bef_payload_sz;

        let size_start = SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE.len();
        let payload_start = aft_payload_sz + SERIAL_SENTINEL_AFTER_PAYLOAD_SIZE.len();
        let checksum_start = bef_checksum + SERIAL_SENTINEL_BEFORE_CHECKSUM.len();
        let size_digits = slice(&whole, size_start, aft_payload_sz);
        let checksum_digits = slice(&whole, checksum_start, aft_checksum);
        let payload = slice(&whole, payload_start, bef_checksum);

        if frame_is_valid(size_digits, checksum_digits, payload) {
            self.valid_deserialize_count = self.valid_deserialize_count.wrapping_add(1);
            payload.to_vec()
        } else {
            self.invalid_deserialize_count = self.invalid_deserialize_count.wrapping_add(1);
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_ABC: &str = "+=+=+=+=3#@#@#@#@abc!%!%!%!%294?^?^?^?^";

    #[test]
    fn checksum_is_byte_sum() {
        assert_eq!(calculated_checksum(b""), 0);
        assert_eq!(calculated_checksum(b"abc"), 294);
    }

    #[test]
    fn sentinel_constants() {
        assert_eq!(SERIAL_SENTINEL_BEFORE_PAYLOAD_SIZE_SIZE, 8);
        assert_eq!(SERIAL_SENTINEL_AFTER_CHECKSUM_BASE_SIZE, 2);
        assert_eq!(TYPE_NAME, "SerialStringSentinel");
    }

    #[test]
    fn creates_expected_frame() {
        let framed = create_sentinelized_string(b"abc");
        assert_eq!(framed, FRAME_ABC.as_bytes());
    }

    #[test]
    fn round_trip() {
        let mut buffer = SentinelSerialBuffer::new();
        let payload = buffer.get_next_payload_string(FRAME_ABC.as_bytes());
        assert_eq!(payload, b"abc");
        assert_eq!(buffer.valid_deserialize_count, 1);
        assert_eq!(buffer.invalid_deserialize_count, 0);
        assert!(buffer.buffered().is_empty());
    }

    #[test]
    fn incomplete_frame_is_kept_until_complete() {
        let mut buffer = SentinelSerialBuffer::new();
        let (first, second) = FRAME_ABC.as_bytes().split_at(20);
        assert!(buffer.get_next_payload_string(first).is_empty());
        assert_eq!(buffer.buffered(), first);
        assert_eq!(buffer.get_next_payload_string(second), b"abc");
    }

    #[test]
    fn two_frames_in_one_chunk() {
        let mut buffer = SentinelSerialBuffer::new();
        let mut chunk = create_sentinelized_string(b"one");
        chunk.extend(create_sentinelized_string(b"two"));
        assert_eq!(buffer.get_next_payload_string(&chunk), b"one");
        assert_eq!(buffer.get_next_payload_string(b""), b"two");
        assert_eq!(buffer.valid_deserialize_count, 2);
    }

    #[test]
    fn leading_garbage_is_disregarded() {
        let mut buffer = SentinelSerialBuffer::new();
        let mut chunk = b"xx".to_vec();
        chunk.extend_from_slice(FRAME_ABC.as_bytes());
        assert_eq!(buffer.get_next_payload_string(&chunk), b"abc");
        assert_eq!(buffer.disregarded_data_count, 1);
        assert!(buffer.buffered().is_empty());
    }

    #[test]
    fn bad_checksum_is_invalid() {
        let mut buffer = SentinelSerialBuffer::new();
        let frame = FRAME_ABC.replace("294", "295");
        let payload = buffer.get_next_payload_string(frame.as_bytes());
        assert!(payload.is_empty());
        assert_eq!(buffer.invalid_deserialize_count, 1);
        assert_eq!(buffer.valid_deserialize_count, 0);
        assert!(buffer.buffered().is_empty());
    }

    #[test]
    fn bad_size_is_invalid() {
        let mut buffer = SentinelSerialBuffer::new();
        let frame = FRAME_ABC.replace("+=3#@", "+=4#@");
        let payload = buffer.get_next_payload_string(frame.as_bytes());
        assert!(payload.is_empty());
        assert_eq!(buffer.invalid_deserialize_count, 1);
    }

    #[test]
    fn non_digit_fields_are_invalid() {
        let mut buffer = SentinelSerialBuffer::new();
        let frame = FRAME_ABC.replace("294", "2x4");
        let payload = buffer.get_next_payload_string(frame.as_bytes());
        assert!(payload.is_empty());
        assert_eq!(buffer.invalid_deserialize_count, 1);
    }

    #[test]
    fn missing_markers_erase_segment_without_counting() {
        let mut buffer = SentinelSerialBuffer::new();
        let payload = buffer.get_next_payload_string(b"junk?^?^?^?^");
        assert!(payload.is_empty());
        assert!(buffer.buffered().is_empty());
        assert_eq!(buffer.invalid_deserialize_count, 0);
    }

    #[test]
    fn detects_sentinel_base_strings() {
        assert_eq!(get_detect_sentinel_base_strings_message(b"hello"), None);
        let message = get_detect_sentinel_base_strings_message(b"ab+=cd#@");
        let expected = "Found `+=` substring in position 2; found `#@` substring in position 6";
        assert_eq!(message.as_deref(), Some(expected));
    }
}
