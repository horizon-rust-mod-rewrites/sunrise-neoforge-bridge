//! Low-level Minecraft Java Edition wire codec and packet framing (VarInt/VarLong,
//! UTF-8 strings, network NBT, LpVec3, and optional zlib compression).

use std::collections::BTreeMap;
use std::io::{self, Read, Write};

/// Maximum uncompressed packet size (8 MiB, matching Minecraft client bounds).
pub const MAX_PACKET_SIZE: usize = 8 * 1024 * 1024;

/// Maximum recursion depth when parsing network NBT.
const MAX_NBT_DEPTH: usize = 512;

/// Errors produced while decoding wire payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum WireError {
    UnexpectedEof,
    VarIntTooLong,
    VarLongTooLong,
    InvalidUtf8,
    LimitExceeded(&'static str),
    InvalidNbtTag(u8),
    DecompressFailed,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnexpectedEof => write!(f, "unexpected end of packet buffer"),
            Self::VarIntTooLong => write!(f, "VarInt exceeds 5 bytes"),
            Self::VarLongTooLong => write!(f, "VarLong exceeds 10 bytes"),
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 string"),
            Self::LimitExceeded(what) => write!(f, "wire limit exceeded: {what}"),
            Self::InvalidNbtTag(tag) => write!(f, "unknown NBT tag id {tag}"),
            Self::DecompressFailed => write!(f, "zlib decompression failed"),
        }
    }
}

impl std::error::Error for WireError {}

pub type WireResult<T> = Result<T, WireError>;

/// Cursor-based reader over a borrowed packet payload slice.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Read a low-precision vector (`Vec3.LP_STREAM_CODEC`), as written by [`Writer::lp_vec3`].
    pub fn lp_vec3(&mut self) -> WireResult<[f64; 3]> {
        let lowest = u64::from(self.u8()?);
        if lowest == 0 {
            return Ok([0.0; 3]);
        }
        let middle = u64::from(self.u8()?);
        let packed = (u64::from(self.u32()?) << 16) | (middle << 8) | lowest;
        let mut scale = lowest & 3;
        if lowest & 4 != 0 {
            scale |= u64::from(self.varint()? as u32) << 2;
        }
        let axis = |shift: u32| {
            let value = ((packed >> shift) & 0x7FFF).min(32766) as f64;
            (value * 2.0 / 32766.0 - 1.0) * scale as f64
        };
        Ok([axis(3), axis(18), axis(33)])
    }

    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    pub fn take_rest(&mut self) -> &'a [u8] {
        let slice = &self.buf[self.pos..];
        self.pos = self.buf.len();
        slice
    }

    pub fn u8(&mut self) -> WireResult<u8> {
        let byte = *self.buf.get(self.pos).ok_or(WireError::UnexpectedEof)?;
        self.pos += 1;
        Ok(byte)
    }

    pub fn i8(&mut self) -> WireResult<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn bool(&mut self) -> WireResult<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn bytes(&mut self, n: usize) -> WireResult<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(WireError::UnexpectedEof)?;
        if end > self.buf.len() {
            return Err(WireError::UnexpectedEof);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn u16(&mut self) -> WireResult<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> WireResult<i16> {
        let b = self.bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i32(&mut self) -> WireResult<i32> {
        let b = self.bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u32(&mut self) -> WireResult<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i64(&mut self) -> WireResult<i64> {
        let b = self.bytes(8)?;
        Ok(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn f32(&mut self) -> WireResult<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    pub fn f64(&mut self) -> WireResult<f64> {
        let b = self.bytes(8)?;
        Ok(f64::from_bits(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ])))
    }

    pub fn uuid(&mut self) -> WireResult<u128> {
        let b = self.bytes(16)?;
        let mut arr = [0u8; 16];
        arr.copy_from_slice(b);
        Ok(u128::from_be_bytes(arr))
    }

    pub fn varint(&mut self) -> WireResult<i32> {
        let mut result: u32 = 0;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            result |= u32::from(b & 0x7F) << shift;
            if (b & 0x80) == 0 {
                return Ok(result as i32);
            }
        }
        Err(WireError::VarIntTooLong)
    }

    pub fn varlong(&mut self) -> WireResult<i64> {
        let mut result: u64 = 0;
        for shift in (0..70).step_by(7) {
            let b = self.u8()?;
            result |= u64::from(b & 0x7F) << shift;
            if (b & 0x80) == 0 {
                return Ok(result as i64);
            }
        }
        Err(WireError::VarLongTooLong)
    }

    pub fn count(&mut self, max: usize) -> WireResult<usize> {
        let n = self.varint()?;
        if n < 0 {
            return Err(WireError::LimitExceeded("negative list length"));
        }
        let n = n as usize;
        if n > max {
            return Err(WireError::LimitExceeded("list length exceeds bound"));
        }
        Ok(n)
    }

    pub fn string(&mut self, max_bytes: usize) -> WireResult<String> {
        let len = self.count(max_bytes.saturating_mul(4))?;
        let raw = self.bytes(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| WireError::InvalidUtf8)
    }

    pub fn byte_array(&mut self, max_bytes: usize) -> WireResult<Vec<u8>> {
        let len = self.count(max_bytes)?;
        Ok(self.bytes(len)?.to_vec())
    }

    #[allow(dead_code)]
    pub fn long_array(&mut self, max_len: usize) -> WireResult<Vec<i64>> {
        let len = self.count(max_len)?;
        self.fixed_longs(len)
    }

    pub fn fixed_longs(&mut self, len: usize) -> WireResult<Vec<i64>> {
        let mut out = Vec::with_capacity(len.min(4096));
        for _ in 0..len {
            out.push(self.i64()?);
        }
        Ok(out)
    }
}

/// Growable writer for Minecraft wire payloads.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    pub data: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
        }
    }

    pub fn u8(&mut self, v: u8) {
        self.data.push(v);
    }

    pub fn i8(&mut self, v: i8) {
        self.data.push(v as u8);
    }

    pub fn bool(&mut self, v: bool) {
        self.data.push(u8::from(v));
    }

    pub fn bytes(&mut self, slice: &[u8]) {
        self.data.extend_from_slice(slice);
    }

    pub fn u16(&mut self, v: u16) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn i16(&mut self, v: i16) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn i64(&mut self, v: i64) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn f32(&mut self, v: f32) {
        self.data.extend_from_slice(&v.to_bits().to_be_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.data.extend_from_slice(&v.to_bits().to_be_bytes());
    }

    pub fn uuid(&mut self, v: u128) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    pub fn varint(&mut self, v: i32) {
        let mut val = v as u32;
        loop {
            if (val & !0x7F) == 0 {
                self.data.push(val as u8);
                return;
            }
            self.data.push(((val & 0x7F) as u8) | 0x80);
            val >>= 7;
        }
    }

    pub fn varlong(&mut self, v: i64) {
        let mut val = v as u64;
        loop {
            if (val & !0x7F) == 0 {
                self.data.push(val as u8);
                return;
            }
            self.data.push(((val & 0x7F) as u8) | 0x80);
            val >>= 7;
        }
    }

    pub fn string(&mut self, s: &str) {
        self.varint(s.len() as i32);
        self.data.extend_from_slice(s.as_bytes());
    }

    pub fn byte_array(&mut self, b: &[u8]) {
        self.varint(b.len() as i32);
        self.data.extend_from_slice(b);
    }

    pub fn long_array(&mut self, longs: &[i64]) {
        self.varint(longs.len() as i32);
        for &l in longs {
            self.i64(l);
        }
    }

    /// Encode a 3D velocity vector using Sunrise 777's compact `LpVec3` wire format.
    pub fn lp_vec3(&mut self, v: [f64; 3]) {
        let max_abs = v[0].abs().max(v[1].abs()).max(v[2].abs());
        if !max_abs.is_finite() || max_abs < 3.051944088384301e-5 {
            self.u8(0);
            return;
        }
        let scale = max_abs.ceil().clamp(1.0, (1u64 << 30) as f64) as u64;
        let scale_f = scale as f64;
        let pack = |c: f64| -> u64 {
            let norm = (c / scale_f).clamp(-1.0, 1.0);
            (((norm + 1.0) * 0.5) * 32766.0).round().clamp(0.0, 32766.0) as u64
        };
        let px = pack(v[0]);
        let py = pack(v[1]);
        let pz = pack(v[2]);

        let needs_varint = scale > 3;
        let low_scale = if needs_varint {
            (scale & 0x3) | 0x4
        } else {
            scale & 0x3
        };
        let packed: u64 = low_scale | (px << 3) | (py << 18) | (pz << 33);
        self.u8((packed & 0xFF) as u8);
        self.u8(((packed >> 8) & 0xFF) as u8);
        self.u32((packed >> 16) as u32);
        if needs_varint {
            self.varint((scale >> 2) as i32);
        }
    }

    /// Build an uncompressed `(packet_id || payload)` body without outer length framing.
    pub fn packet(id: i32, payload: &[u8]) -> Vec<u8> {
        let mut w = Self::with_capacity(payload.len() + 5);
        w.varint(id);
        w.bytes(payload);
        w.data
    }
}

/// Skip a single network-format (unnamed root) NBT value and return its exact raw slice.
pub fn read_nbt_raw<'a>(r: &mut Reader<'a>) -> WireResult<&'a [u8]> {
    let start = r.position();
    let tag = r.u8()?;
    if tag != 0 {
        skip_nbt_payload(r, tag, 0)?;
    }
    let end = r.position();
    Ok(&r.buf[start..end])
}

/// Parse a 1.21.1 chunk `heightmaps` root NBT compound into `(name, Vec<i64>)` pairs.
pub fn read_nbt_heightmaps(r: &mut Reader<'_>) -> WireResult<Vec<(String, Vec<i64>)>> {
    let root_tag = r.u8()?;
    if root_tag == 0 {
        return Ok(Vec::new());
    }
    if root_tag != 10 {
        skip_nbt_payload(r, root_tag, 0)?;
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    loop {
        let tag = r.u8()?;
        if tag == 0 {
            break;
        }
        let name = read_nbt_string(r)?;
        if tag == 12 {
            let len = r.i32()?;
            if len < 0 || len as usize > 4096 {
                return Err(WireError::LimitExceeded("heightmap long array"));
            }
            let longs = r.fixed_longs(len as usize)?;
            out.push((name, longs));
        } else {
            skip_nbt_payload(r, tag, 1)?;
        }
    }
    Ok(out)
}

fn read_nbt_string(r: &mut Reader<'_>) -> WireResult<String> {
    let len = r.u16()? as usize;
    let raw = r.bytes(len)?;
    Ok(String::from_utf8_lossy(raw).into_owned())
}

fn skip_nbt_payload(r: &mut Reader<'_>, tag: u8, depth: usize) -> WireResult<()> {
    if depth > MAX_NBT_DEPTH {
        return Err(WireError::LimitExceeded("NBT recursion depth"));
    }
    match tag {
        0 => Ok(()),
        1 => {
            r.bytes(1)?;
            Ok(())
        }
        2 => {
            r.bytes(2)?;
            Ok(())
        }
        3 | 5 => {
            r.bytes(4)?;
            Ok(())
        }
        4 | 6 => {
            r.bytes(8)?;
            Ok(())
        }
        7 => {
            let len = r.i32()?;
            if len < 0 || len as usize > MAX_PACKET_SIZE {
                return Err(WireError::LimitExceeded("NBT byte array"));
            }
            r.bytes(len as usize)?;
            Ok(())
        }
        8 => {
            let len = r.u16()? as usize;
            r.bytes(len)?;
            Ok(())
        }
        9 => {
            let elem_tag = r.u8()?;
            let len = r.i32()?;
            if len <= 0 {
                return Ok(());
            }
            if len as usize > 1_000_000 {
                return Err(WireError::LimitExceeded("NBT list length"));
            }
            for _ in 0..len {
                skip_nbt_payload(r, elem_tag, depth + 1)?;
            }
            Ok(())
        }
        10 => {
            loop {
                let child_tag = r.u8()?;
                if child_tag == 0 {
                    break;
                }
                let name_len = r.u16()? as usize;
                r.bytes(name_len)?;
                skip_nbt_payload(r, child_tag, depth + 1)?;
            }
            Ok(())
        }
        11 => {
            let len = r.i32()?;
            if len < 0 || (len as usize).saturating_mul(4) > MAX_PACKET_SIZE {
                return Err(WireError::LimitExceeded("NBT int array"));
            }
            r.bytes((len as usize) * 4)?;
            Ok(())
        }
        12 => {
            let len = r.i32()?;
            if len < 0 || (len as usize).saturating_mul(8) > MAX_PACKET_SIZE {
                return Err(WireError::LimitExceeded("NBT long array"));
            }
            r.bytes((len as usize) * 8)?;
            Ok(())
        }
        other => Err(WireError::InvalidNbtTag(other)),
    }
}

/// Lightweight parsed network NBT value (used for extracting disconnect text components).
#[derive(Debug, Clone, PartialEq)]
pub enum NbtValue {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<NbtValue>),
    Compound(BTreeMap<String, NbtValue>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtValue {
    /// Extract plain human-readable text from a Minecraft text-component NBT value.
    pub fn to_plain_text(&self) -> String {
        match self {
            Self::String(s) => s.clone(),
            Self::Compound(map) => {
                let mut out = String::new();
                if let Some(Self::String(t)) = map.get("text") {
                    out.push_str(t);
                } else if let Some(Self::String(tr)) = map.get("translate") {
                    out.push_str(tr);
                    if let Some(Self::List(with)) = map.get("with") {
                        for item in with {
                            let part = item.to_plain_text();
                            if !part.is_empty() {
                                out.push(' ');
                                out.push_str(&part);
                            }
                        }
                    }
                }
                if let Some(Self::List(extra)) = map.get("extra") {
                    for item in extra {
                        out.push_str(&item.to_plain_text());
                    }
                }
                out
            }
            Self::List(items) => items.iter().map(Self::to_plain_text).collect(),
            _ => String::new(),
        }
    }
}

/// Read an unnamed root network NBT value.
pub fn read_nbt_value(r: &mut Reader<'_>) -> WireResult<NbtValue> {
    let tag = r.u8()?;
    if tag == 0 {
        return Ok(NbtValue::End);
    }
    read_nbt_payload(r, tag, 0)
}

fn read_nbt_payload(r: &mut Reader<'_>, tag: u8, depth: usize) -> WireResult<NbtValue> {
    if depth > MAX_NBT_DEPTH {
        return Err(WireError::LimitExceeded("NBT recursion depth"));
    }
    match tag {
        0 => Ok(NbtValue::End),
        1 => Ok(NbtValue::Byte(r.i8()?)),
        2 => Ok(NbtValue::Short(r.i16()?)),
        3 => Ok(NbtValue::Int(r.i32()?)),
        4 => Ok(NbtValue::Long(r.i64()?)),
        5 => Ok(NbtValue::Float(r.f32()?)),
        6 => Ok(NbtValue::Double(r.f64()?)),
        7 => {
            let len = r.i32()?;
            if len < 0 || len as usize > MAX_PACKET_SIZE {
                return Err(WireError::LimitExceeded("NBT byte array"));
            }
            Ok(NbtValue::ByteArray(r.bytes(len as usize)?.to_vec()))
        }
        8 => Ok(NbtValue::String(read_nbt_string(r)?)),
        9 => {
            let elem = r.u8()?;
            let len = r.i32()?;
            if len <= 0 {
                return Ok(NbtValue::List(Vec::new()));
            }
            if len as usize > 262_144 {
                return Err(WireError::LimitExceeded("NBT list"));
            }
            let mut list = Vec::with_capacity((len as usize).min(256));
            for _ in 0..len {
                list.push(read_nbt_payload(r, elem, depth + 1)?);
            }
            Ok(NbtValue::List(list))
        }
        10 => {
            let mut map = BTreeMap::new();
            loop {
                let child = r.u8()?;
                if child == 0 {
                    break;
                }
                let name = read_nbt_string(r)?;
                let val = read_nbt_payload(r, child, depth + 1)?;
                map.insert(name, val);
            }
            Ok(NbtValue::Compound(map))
        }
        11 => {
            let len = r.i32()?;
            if len < 0 || len as usize > 262_144 {
                return Err(WireError::LimitExceeded("NBT int array"));
            }
            let mut out = Vec::with_capacity((len as usize).min(256));
            for _ in 0..len {
                out.push(r.i32()?);
            }
            Ok(NbtValue::IntArray(out))
        }
        12 => {
            let len = r.i32()?;
            if len < 0 || len as usize > 262_144 {
                return Err(WireError::LimitExceeded("NBT long array"));
            }
            Ok(NbtValue::LongArray(r.fixed_longs(len as usize)?))
        }
        other => Err(WireError::InvalidNbtTag(other)),
    }
}

fn nbt_tag_id(val: &NbtValue) -> u8 {
    match val {
        NbtValue::End => 0,
        NbtValue::Byte(_) => 1,
        NbtValue::Short(_) => 2,
        NbtValue::Int(_) => 3,
        NbtValue::Long(_) => 4,
        NbtValue::Float(_) => 5,
        NbtValue::Double(_) => 6,
        NbtValue::ByteArray(_) => 7,
        NbtValue::String(_) => 8,
        NbtValue::List(_) => 9,
        NbtValue::Compound(_) => 10,
        NbtValue::IntArray(_) => 11,
        NbtValue::LongArray(_) => 12,
    }
}

fn write_nbt_string(w: &mut Writer, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize);
    w.u16(len as u16);
    w.bytes(&bytes[..len]);
}

/// Write an unnamed root network NBT value (companion to [`read_nbt_value`]).
pub fn write_nbt_value(w: &mut Writer, val: &NbtValue) {
    let tag = nbt_tag_id(val);
    w.u8(tag);
    if tag != 0 {
        write_nbt_payload(w, val);
    }
}

fn write_nbt_payload(w: &mut Writer, val: &NbtValue) {
    match val {
        NbtValue::End => {}
        NbtValue::Byte(v) => w.i8(*v),
        NbtValue::Short(v) => w.i16(*v),
        NbtValue::Int(v) => w.i32(*v),
        NbtValue::Long(v) => w.i64(*v),
        NbtValue::Float(v) => w.f32(*v),
        NbtValue::Double(v) => w.f64(*v),
        NbtValue::ByteArray(arr) => {
            w.i32(arr.len() as i32);
            w.bytes(arr);
        }
        NbtValue::String(s) => write_nbt_string(w, s),
        NbtValue::List(items) => {
            if items.is_empty() {
                w.u8(0); // TAG_End element type for empty list
                w.i32(0);
            } else {
                let elem_tag = nbt_tag_id(&items[0]);
                w.u8(elem_tag);
                w.i32(items.len() as i32);
                for item in items {
                    write_nbt_payload(w, item);
                }
            }
        }
        NbtValue::Compound(map) => {
            for (name, child) in map {
                w.u8(nbt_tag_id(child));
                write_nbt_string(w, name);
                write_nbt_payload(w, child);
            }
            w.u8(0); // TAG_End
        }
        NbtValue::IntArray(arr) => {
            w.i32(arr.len() as i32);
            for &v in arr {
                w.i32(v);
            }
        }
        NbtValue::LongArray(arr) => {
            w.i32(arr.len() as i32);
            for &v in arr {
                w.i64(v);
            }
        }
    }
}

/// Write a plain-string network NBT text component (TAG_String root).
pub fn write_nbt_text(w: &mut Writer, text: &str) {
    w.u8(8); // TAG_String
    write_nbt_string(w, text);
}

/// Read a VarInt directly from a blocking stream.
pub fn read_varint_stream<R: Read>(stream: &mut R) -> io::Result<i32> {
    let mut result: u32 = 0;
    let mut byte = [0u8; 1];
    for shift in (0..35).step_by(7) {
        stream.read_exact(&mut byte)?;
        result |= u32::from(byte[0] & 0x7F) << shift;
        if (byte[0] & 0x80) == 0 {
            return Ok(result as i32);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "VarInt exceeds 5 bytes",
    ))
}

/// Read a single raw length-prefixed Minecraft frame from a blocking stream.
pub fn read_raw_frame<R: Read>(stream: &mut R) -> io::Result<Vec<u8>> {
    let frame_len = read_varint_stream(stream)?;
    if frame_len < 0 || (frame_len as usize) > MAX_PACKET_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid frame length {frame_len}"),
        ));
    }
    let mut raw = vec![0u8; frame_len as usize];
    stream.read_exact(&mut raw)?;
    Ok(raw)
}

/// Decode a raw frame body (after the outer packet-length VarInt) into `(packet_id, payload)`.
pub fn decode_raw_frame(
    raw: &[u8],
    compression_threshold: Option<i32>,
) -> io::Result<(i32, Vec<u8>)> {
    let body = if compression_threshold.is_some() {
        let mut r = Reader::new(raw);
        let data_len = r
            .varint()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if data_len == 0 {
            r.rest().to_vec()
        } else {
            if data_len < 0 || (data_len as usize) > MAX_PACKET_SIZE {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid uncompressed length {data_len}"),
                ));
            }
            let inflated = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
                r.rest(),
                MAX_PACKET_SIZE,
            )
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "zlib inflate failed"))?;
            if inflated.len() != data_len as usize {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "decompressed length mismatch: expected {data_len}, got {}",
                        inflated.len()
                    ),
                ));
            }
            inflated
        }
    } else {
        raw.to_vec()
    };

    let mut r = Reader::new(&body);
    let packet_id = r
        .varint()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok((packet_id, r.rest().to_vec()))
}

/// Read and decode a single framed Minecraft packet from `stream`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn read_frame<R: Read>(
    stream: &mut R,
    compression_threshold: Option<i32>,
) -> io::Result<(i32, Vec<u8>)> {
    let raw = read_raw_frame(stream)?;
    decode_raw_frame(&raw, compression_threshold)
}

/// Encode and write a single framed Minecraft packet to `stream`.
pub fn write_frame<W: Write>(
    stream: &mut W,
    packet_id: i32,
    payload: &[u8],
    compression_threshold: Option<i32>,
) -> io::Result<()> {
    let body = Writer::packet(packet_id, payload);
    let mut inner = Writer::with_capacity(body.len() + 10);
    if let Some(threshold) = compression_threshold {
        if body.len() >= threshold as usize {
            let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&body, 6);
            inner.varint(body.len() as i32);
            inner.bytes(&compressed);
        } else {
            inner.varint(0);
            inner.bytes(&body);
        }
    } else {
        inner.bytes(&body);
    }

    let mut framed = Writer::with_capacity(inner.data.len() + 5);
    framed.varint(inner.data.len() as i32);
    framed.bytes(&inner.data);
    stream.write_all(&framed.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_round_trips_uncompressed_and_compressed() {
        let payload = vec![b'A'; 512];

        let mut buf = Vec::new();
        write_frame(&mut buf, 0x2B, &payload, None).unwrap();
        let (id, out) = read_frame(&mut Cursor::new(&buf), None).unwrap();
        assert_eq!(id, 0x2B);
        assert_eq!(out, payload);

        let mut cbuf = Vec::new();
        write_frame(&mut cbuf, 0x2B, &payload, Some(64)).unwrap();
        assert!(cbuf.len() < buf.len());
        let (cid, cout) = read_frame(&mut Cursor::new(&cbuf), Some(64)).unwrap();
        assert_eq!(cid, 0x2B);
        assert_eq!(cout, payload);
    }

    #[test]
    fn nbt_text_round_trips() {
        let mut w = Writer::new();
        write_nbt_text(&mut w, "hello bridge");
        let mut r = Reader::new(&w.data);
        let val = read_nbt_value(&mut r).unwrap();
        assert_eq!(val.to_plain_text(), "hello bridge");
    }

    #[test]
    fn nbt_value_round_trips_all_types() {
        let mut inner = BTreeMap::new();
        inner.insert("nested_str".to_owned(), NbtValue::String("ok".to_owned()));

        let mut root = BTreeMap::new();
        root.insert("b".to_owned(), NbtValue::Byte(-5));
        root.insert("s".to_owned(), NbtValue::Short(1234));
        root.insert("i".to_owned(), NbtValue::Int(-987654));
        root.insert("l".to_owned(), NbtValue::Long(0x0102_0304_0506_0708));
        root.insert("f".to_owned(), NbtValue::Float(1.5));
        root.insert("d".to_owned(), NbtValue::Double(-3.25));
        root.insert("ba".to_owned(), NbtValue::ByteArray(vec![1, 2, 3]));
        root.insert("str".to_owned(), NbtValue::String("minecraft:amethyst".to_owned()));
        root.insert("empty_list".to_owned(), NbtValue::List(vec![]));
        root.insert(
            "list".to_owned(),
            NbtValue::List(vec![
                NbtValue::String("a".to_owned()),
                NbtValue::String("b".to_owned()),
            ]),
        );
        root.insert("compound".to_owned(), NbtValue::Compound(inner));
        root.insert("ia".to_owned(), NbtValue::IntArray(vec![10, -20, 30]));
        root.insert("la".to_owned(), NbtValue::LongArray(vec![100, -200]));

        let original = NbtValue::Compound(root);
        let mut w = Writer::new();
        write_nbt_value(&mut w, &original);
        let mut r = Reader::new(&w.data);
        let decoded = read_nbt_value(&mut r).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(r.remaining(), 0);
    }
}
