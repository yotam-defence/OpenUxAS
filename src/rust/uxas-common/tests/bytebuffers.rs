//! Port of `src/ada/src/tests/test_bytebuffers.adb`.
//!
//! The Ada test exercises `AVTAS.LMCP.ByteBuffers`, which is part of the
//! generated LMCP library and not of `UxAS.Common`. This test therefore uses
//! a minimal buffer with the same wire format (big endian integers and
//! floats, strings prefixed with a 16-bit length, booleans as one byte) and
//! performs the same sequence of puts, a rewind and the same gets.

struct ByteBuffer {
    data: Vec<u8>,
    position: usize,
}

impl ByteBuffer {
    fn new() -> Self {
        Self {
            data: Vec::with_capacity(1024),
            position: 0,
        }
    }

    fn put_byte(&mut self, value: u8) {
        self.data.push(value);
    }

    fn put_string(&mut self, value: &str) {
        let length = u16::try_from(value.len()).expect("string too long");
        self.data.extend_from_slice(&length.to_be_bytes());
        self.data.extend_from_slice(value.as_bytes());
    }

    fn put_uint32(&mut self, value: u32) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn put_real32(&mut self, value: f32) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn put_boolean(&mut self, value: bool) {
        self.data.push(u8::from(value));
    }

    fn put_uint64(&mut self, value: u64) {
        self.data.extend_from_slice(&value.to_be_bytes());
    }

    fn rewind(&mut self) {
        self.position = 0;
    }

    fn take<const N: usize>(&mut self) -> [u8; N] {
        let end = self.position + N;
        let mut bytes = [0u8; N];
        bytes.copy_from_slice(&self.data[self.position..end]);
        self.position = end;
        bytes
    }

    fn get_byte(&mut self) -> u8 {
        let [value] = self.take::<1>();
        value
    }

    fn get_string(&mut self) -> String {
        let length = usize::from(u16::from_be_bytes(self.take()));
        let end = self.position + length;
        let bytes = self.data[self.position..end].to_vec();
        self.position = end;
        String::from_utf8(bytes).expect("valid UTF-8")
    }

    fn get_uint32(&mut self) -> u32 {
        u32::from_be_bytes(self.take())
    }

    fn get_real32(&mut self) -> f32 {
        f32::from_be_bytes(self.take())
    }

    fn get_boolean(&mut self) -> bool {
        self.get_byte() != 0
    }

    fn get_uint64(&mut self) -> u64 {
        u64::from_be_bytes(self.take())
    }
}

#[test]
fn byte_buffer_round_trip() {
    let byte_input: u8 = 42;
    let string_input = "Hello World!";
    let uint32_input: u32 = 42;
    let real32_input: f32 = 42.42;
    let boolean_input = true;
    let uint64_input: u64 = 84;

    let mut buffer = ByteBuffer::new();
    // NB: the order of the puts must match the order of the gets
    buffer.put_byte(byte_input);
    buffer.put_string(string_input);
    buffer.put_uint32(uint32_input);
    buffer.put_string(string_input); // the Ada test puts an Unbounded_String
    buffer.put_real32(real32_input);
    buffer.put_boolean(boolean_input);
    buffer.put_uint64(uint64_input);

    // now we read back what was written
    buffer.rewind();

    assert_eq!(buffer.get_byte(), byte_input);
    assert_eq!(buffer.get_string(), string_input);
    assert_eq!(buffer.get_uint32(), uint32_input);
    assert_eq!(buffer.get_string(), string_input);
    assert_eq!(buffer.get_real32(), real32_input);
    assert_eq!(buffer.get_boolean(), boolean_input);
    assert_eq!(buffer.get_uint64(), uint64_input);
    assert_eq!(buffer.position, buffer.data.len());
}

#[test]
fn byte_buffer_wire_format_is_big_endian() {
    let mut buffer = ByteBuffer::new();
    buffer.put_uint32(0x0102_0304);
    buffer.put_string("ab");
    buffer.put_boolean(false);
    assert_eq!(buffer.data, [1, 2, 3, 4, 0, 2, b'a', b'b', 0]);
}
