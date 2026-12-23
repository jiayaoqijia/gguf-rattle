// Copyright 2026 The gguf-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Writes GGUF files and what candle-core 0.11.1 says of each, to the file named on the command line. A line is
// `R FILE KIND ANSWER`: the file's bytes in hex, the kind of case, and the answer that the definition gives.
//
// An answer is `err:NAME`, or `ok:` with the version, where the tensors' data starts, the metadata by key and the
// tensor infos by name. Where candle-core's reader decides the case, the answer is candle-core's, and the kind is
// `same`. Where the definition checks more, the answer is the definition's, and the kind says which check:
//
// - `lossy`: a string is not UTF-8. candle-core gives text, and this library the bytes; only the verdict is compared.
// - `zero`: `general.alignment` is 0, which the definition refuses.
// - `align`: the alignment is not a multiple of 8, which the format's document asks.
// - `misaligned`: a tensor's offset is not a multiple of the alignment, which the document asks.
// - `overflow`: a tensor's number of elements or of bytes reaches 2^64.
// - `empty_past_end`: a tensor with no bytes starts past the file's end.
// - `unloaded`: candle-core reads the info of a tensor, and its loader doesn't take it: a Q8_1 or Q8_K tensor, or
//   one with no dimensions. The definition checks its place and size.

use candle_core::quantized::gguf_file::{Content, TensorInfo, Value};
use candle_core::quantized::GgmlDType;
use candle_core::Device;
use std::io::Cursor;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ---- Writing files

struct Writer {
    version: u32,
    out: Vec<u8>,
}

impl Writer {
    fn u8(&mut self, x: u8) {
        self.out.push(x);
    }
    fn u32(&mut self, x: u32) {
        self.out.extend_from_slice(&x.to_le_bytes());
    }
    fn u64(&mut self, x: u64) {
        self.out.extend_from_slice(&x.to_le_bytes());
    }
    fn len(&mut self, n: u64) {
        if self.version == 1 {
            self.u32(n as u32)
        } else {
            self.u64(n)
        }
    }
    fn string(&mut self, s: &[u8]) {
        self.len(s.len() as u64);
        self.out.extend_from_slice(s);
    }
}

// A value as the generator makes it: its type's number and how it is written.
#[derive(Clone)]
enum Gen {
    Scalar(u32, Vec<u8>),
    Str(Vec<u8>),
    Array(u32, Vec<Gen>),
}

fn write_value(w: &mut Writer, v: &Gen) {
    match v {
        Gen::Scalar(_, bytes) => w.out.extend_from_slice(bytes),
        Gen::Str(s) => w.string(s),
        Gen::Array(t, items) => {
            w.u32(*t);
            w.len(items.len() as u64);
            for item in items {
                write_value(w, item);
            }
        }
    }
}

fn type_of(v: &Gen) -> u32 {
    match v {
        Gen::Scalar(t, _) => *t,
        Gen::Str(_) => 8,
        Gen::Array(_, _) => 9,
    }
}

fn text(r: &mut Random) -> Vec<u8> {
    let n = r.below(9) as usize;
    let mut s: Vec<u8> = (0..n).map(|_| b"abcdefghij._-0123456789"[r.below(23) as usize]).collect();
    if r.chance(5) {
        let zeros = 1 + r.below(3) as usize;
        s.extend(std::iter::repeat(0).take(zeros));
    }
    if r.chance(3) {
        s.extend_from_slice("é€".as_bytes());
    }
    s
}

fn scalar(r: &mut Random, t: u32) -> Gen {
    let size = match t {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        _ => 8,
    };
    let mut bytes: Vec<u8> = (0..size).map(|_| r.below(256) as u8).collect();
    if t == 7 {
        bytes[0] = r.below(2) as u8;
    }
    if r.chance(20) {
        for b in bytes.iter_mut() {
            *b = if r.chance(50) { 0 } else { 255 };
        }
        if t == 7 {
            bytes[0] = 1;
        }
    }
    Gen::Scalar(t, bytes)
}

fn value_of(r: &mut Random, t: u32, depth: u32) -> Gen {
    match t {
        8 => Gen::Str(text(r)),
        9 => {
            // Below three levels, no further arrays.
            let inner = if depth >= 3 { r.below(9) as u32 } else { r.below(13) as u32 };
            let n = if depth == 0 && r.chance(5) { 20 + r.below(60) } else { r.below(4) };
            Gen::Array(inner, (0..n).map(|_| value_of(r, inner, depth + 1)).collect())
        }
        _ => scalar(r, t),
    }
}

fn value(r: &mut Random) -> Gen {
    let t = r.below(13) as u32;
    value_of(r, t, 0)
}

// Arrays inside arrays, `levels` of them, with one byte at the bottom if `leaf`.
fn nested(levels: u32, leaf: bool) -> Gen {
    let mut v = if leaf { Gen::Array(0, vec![Gen::Scalar(0, vec![7])]) } else { Gen::Array(0, vec![]) };
    for _ in 1..levels {
        v = Gen::Array(9, vec![v]);
    }
    v
}

const DTYPES: [(u32, u64, u64); 15] = [
    (0, 1, 4), (1, 1, 2), (30, 1, 2), (2, 32, 18), (3, 32, 20), (6, 32, 22), (7, 32, 24), (8, 32, 34),
    (9, 32, 36), (10, 256, 84), (11, 256, 110), (12, 256, 144), (13, 256, 176), (14, 256, 210), (15, 256, 292),
];

struct Tensor {
    name: Vec<u8>,
    dims: Vec<u64>,
    dtype: u32,
    offset: u64,
    size: u64,
}

// Faults that break a file in one place.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    Truncate,
    Flip,
    TensorCount,
    EntryCount,
    BadType,
    Misalign,
    NotWhole,
    Overflow,
    PastEnd,
    EmptyPastEnd,
    Dims,
    DType,
    Depth,
    Bool,
    LongString,
}

const FAULTS: [Fault; 16] = [
    Fault::None, Fault::Truncate, Fault::Flip, Fault::TensorCount, Fault::EntryCount, Fault::BadType,
    Fault::Misalign, Fault::NotWhole, Fault::Overflow, Fault::PastEnd, Fault::EmptyPastEnd, Fault::Dims,
    Fault::DType, Fault::Depth, Fault::Bool, Fault::LongString,
];

fn file(r: &mut Random, fault: Fault, big: bool) -> Vec<u8> {
    let version = [1, 2, 2, 3, 3, 3, 3][r.below(7) as usize];
    let mut w = Writer { version, out: Vec::new() };
    let magic: u32 = if r.chance(5) { 0x47475546 } else { 0x46554747 };
    // The entries.
    let count = if big { 50 + r.below(200) } else { r.below(6) };
    let mut kvs: Vec<(Vec<u8>, Gen)> = (0..count).map(|_| (text(r), value(r))).collect();
    if fault == Fault::Depth {
        let levels = 62 + r.below(5) as u32;
        kvs.push((b"deep".to_vec(), nested(levels, r.chance(70))));
    }
    if fault == Fault::Bool {
        kvs.push((b"flag".to_vec(), Gen::Scalar(7, vec![2 + r.below(254) as u8])));
    }
    if fault == Fault::LongString {
        kvs.push((b"long".to_vec(), Gen::Str(vec![b'x'; 3])));
    }
    if kvs.len() > 1 && r.chance(10) {
        let k = kvs[0].0.clone();
        kvs.push((k, value(r)));
    }
    // The alignment, which candle-core reads as it is, and what it then is.
    let mut alignment: u64 = 32;
    if r.chance(35) {
        let (v, a) = match r.below(11) {
            0 => (Gen::Scalar(4, 8u32.to_le_bytes().to_vec()), 8),
            1 => (Gen::Scalar(4, 16u32.to_le_bytes().to_vec()), 16),
            2 => (Gen::Scalar(4, 64u32.to_le_bytes().to_vec()), 64),
            3 => (Gen::Scalar(0, vec![16]), 16),
            4 => (Gen::Scalar(3, 64i16.to_le_bytes().to_vec()), 64),
            5 => (Gen::Scalar(5, (-8i32).to_le_bytes().to_vec()), 32),
            6 => (Gen::Scalar(10, 64u64.to_le_bytes().to_vec()), 32),
            7 => (Gen::Str(b"64".to_vec()), 32),
            8 => (Gen::Scalar(4, 12u32.to_le_bytes().to_vec()), 12),
            9 => (Gen::Scalar(4, 0u32.to_le_bytes().to_vec()), 0),
            _ => (Gen::Scalar(1, 4i8.to_le_bytes().to_vec()), 4),
        };
        kvs.push((b"general.alignment".to_vec(), v));
        alignment = a;
    }
    let lay = if alignment == 0 { 32 } else { alignment };
    // The tensors.
    let n = if big { 20 + r.below(80) } else { r.below(5) };
    let mut tensors: Vec<Tensor> = Vec::new();
    let mut at: u64 = 0;
    for i in 0..n {
        let (dtype, block, bytes) = DTYPES[r.below(15) as usize];
        let ndims = r.below(5);
        let mut dims: Vec<u64> = (0..ndims).map(|_| 1 + r.below(3)).collect();
        if ndims > 0 {
            dims[0] *= block;
        } else if block > 1 {
            dims = vec![block];
        }
        let elements: u64 = dims.iter().product();
        let size = elements / block * bytes;
        let name = if r.chance(5) && i > 0 { tensors[0].name.clone() } else { format!("t{i}.{}", r.below(1000)).into_bytes() };
        tensors.push(Tensor { name, dims, dtype, offset: at, size });
        at += size.div_ceil(lay) * lay;
    }
    if !tensors.is_empty() {
        let k = r.below(tensors.len() as u64) as usize;
        let t = &mut tensors[k];
        match fault {
            Fault::Misalign => t.offset += [1, 4, 8, 16][r.below(4) as usize],
            Fault::NotWhole => {
                if t.dims.is_empty() { t.dims.push(3) } else { t.dims[0] += 1 }
            }
            Fault::Overflow => {
                t.dims = vec![1 << 32, 1 << 32, 256];
            }
            Fault::PastEnd => t.offset += lay * (1 + r.below(4)),
            Fault::EmptyPastEnd => {
                t.dims = vec![0];
                t.offset = (at + lay * (4 + r.below(4))) / lay * lay;
            }
            Fault::Dims => t.dims = vec![1, 1, 1, 1, 1],
            Fault::DType => t.dtype = [4, 5, 16, 24, 28, 31, 99][r.below(7) as usize],
            _ => {}
        }
    }
    // The header, the entries, the infos, the padding and the data.
    w.u32(magic);
    w.u32(version);
    w.len(tensors.len() as u64);
    w.len(kvs.len() as u64);
    for (k, v) in &kvs {
        w.string(k);
        w.u32(type_of(v));
        if fault == Fault::LongString && k == b"long" {
            w.len(1 << 31);
            continue;
        }
        write_value(&mut w, v);
    }
    for t in &tensors {
        w.string(&t.name);
        w.u32(t.dims.len() as u32);
        for &d in &t.dims {
            w.len(d);
        }
        w.u32(t.dtype);
        w.u64(t.offset);
    }
    let pad = w.out.len().div_ceil(lay as usize) * lay as usize;
    w.out.resize(pad, 0);
    // The data as the tensors were laid out, before any fault moved one.
    for _ in 0..at.min(1 << 16) {
        w.out.push(r.below(256) as u8);
    }
    // Faults in the bytes.
    let mut out = w.out;
    match fault {
        Fault::Truncate => {
            let keep = r.below(out.len() as u64 + 1) as usize;
            out.truncate(keep);
        }
        Fault::Flip => {
            if !out.is_empty() {
                let i = r.below(out.len().min(400) as u64) as usize;
                out[i] = r.below(256) as u8;
            }
        }
        Fault::TensorCount | Fault::EntryCount => {
            let at = if fault == Fault::TensorCount { 8 } else if version == 1 { 12 } else { 16 };
            let huge: u64 = [1 << 30, (1 << 30) + 1, 1 << 40, 1000, 1 << 20][r.below(5) as usize];
            if version == 1 {
                out[at..at + 4].copy_from_slice(&(huge as u32).to_le_bytes());
            } else {
                out[at..at + 8].copy_from_slice(&huge.to_le_bytes());
            }
        }
        Fault::BadType => {
            let at = if version == 1 { 16 } else { 24 };
            if out.len() > at + 4 {
                // The first key's length, then the key, then its type.
                let len = if version == 1 {
                    u32::from_le_bytes(out[at..at + 4].try_into().unwrap()) as usize
                } else {
                    u64::from_le_bytes(out[at..at + 8].try_into().unwrap()) as usize
                };
                let p = at + if version == 1 { 4 } else { 8 } + len;
                if p + 4 <= out.len() {
                    out[p..p + 4].copy_from_slice(&(13 + r.below(100) as u32).to_le_bytes());
                }
            }
        }
        _ => {}
    }
    out
}

// ---- What candle-core says

fn kind(message: &str) -> &'static str {
    let pairs: [(&str, &str); 17] = [
        ("unknown magic", "UnknownMagic"),
        ("unsupported magic/version", "UnsupportedVersion"),
        ("tensor_count", "TooManyTensors"),
        ("metadata_kv_count", "TooManyEntries"),
        ("header declares", "HeaderPastEnd"),
        ("exceeds remaining file bytes", "StringPastEnd"),
        ("string length", "StringTooLong"),
        ("nesting depth", "DepthExceeded"),
        ("unexpected bool value", "BadBool"),
        ("unrecognized value-type", "UnknownValueType"),
        ("array length", "ArrayTooLong"),
        ("elements needs at least", "ArrayPastEnd"),
        ("dimensions, max is", "TooManyDimensions"),
        ("unknown dtype", "UnknownDType"),
        ("failed to fill whole buffer", "UnexpectedEnd"),
        ("not divisible by the block size", "NotWholeBlocks"),
        ("remaining in file", "TensorPastEnd"),
    ];
    for (text, name) in pairs {
        if message.contains(text) {
            return name;
        }
    }
    "Other"
}

fn has_lossy(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains('\u{fffd}'),
        Value::Array(items) => items.iter().any(has_lossy),
        _ => false,
    }
}

fn show(v: &Value, out: &mut String) {
    match v {
        Value::U8(x) => out.push_str(&format!("u8_{x}")),
        Value::I8(x) => out.push_str(&format!("i8_{}", *x as u8)),
        Value::U16(x) => out.push_str(&format!("u16_{x}")),
        Value::I16(x) => out.push_str(&format!("i16_{}", *x as u16)),
        Value::U32(x) => out.push_str(&format!("u32_{x}")),
        Value::I32(x) => out.push_str(&format!("i32_{}", *x as u32)),
        Value::U64(x) => out.push_str(&format!("u64_{x}")),
        Value::I64(x) => out.push_str(&format!("i64_{}", *x as u64)),
        Value::F32(x) => out.push_str(&format!("f32_{}", x.to_bits())),
        Value::F64(x) => out.push_str(&format!("f64_{}", x.to_bits())),
        Value::Bool(x) => out.push_str(if *x { "b_1" } else { "b_0" }),
        Value::String(s) => out.push_str(&format!("s_{}", hex(s.as_bytes()))),
        Value::Array(items) => {
            out.push_str(&format!("a{}[", items.len()));
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                show(item, out);
            }
            out.push(']');
        }
    }
}

fn alignment(c: &Content) -> u64 {
    match c.metadata.get("general.alignment") {
        Some(Value::U8(v)) => *v as u64,
        Some(Value::U16(v)) => *v as u64,
        Some(Value::U32(v)) => *v as u64,
        Some(Value::I8(v)) if *v >= 0 => *v as u64,
        Some(Value::I16(v)) if *v >= 0 => *v as u64,
        Some(Value::I32(v)) if *v >= 0 => *v as u64,
        _ => 32,
    }
}

// The elements and the bytes of a tensor, in whole numbers, if its elements are whole blocks.
// The number of elements is `None` if a product on the way reaches 2^64.
fn sizes(info: &TensorInfo) -> (Option<u128>, Option<u128>) {
    let mut elements: u128 = 1;
    for &d in info.shape.dims() {
        elements *= d as u128;
        if elements >= 1 << 64 {
            return (None, None);
        }
    }
    let block = info.ggml_dtype.block_size() as u128;
    let bytes = if elements % block == 0 { Some(elements / block * info.ggml_dtype.type_size() as u128) } else { None };
    (Some(elements), bytes)
}

// The answer of the definition, and the kind of case.
fn answer(bytes: &[u8]) -> (String, &'static str) {
    let read = std::panic::catch_unwind(|| Content::read(&mut Cursor::new(bytes)));
    let content = match read {
        Err(_) => return ("err:BadAlignment".to_string(), "zero"),
        Ok(Err(e)) => {
            let m = format!("{e}");
            if kind(&m) == "Other" && std::env::var("ORACLE_DEBUG").is_ok() {
                eprintln!("read: {m}");
            }
            return (format!("err:{}", kind(&m)), "same");
        }
        Ok(Ok(c)) => c,
    };
    let lossy = content.metadata.iter().any(|(k, v)| k.contains('\u{fffd}') || has_lossy(v))
        || content.tensor_infos.keys().any(|k| k.contains('\u{fffd}'));
    let a = alignment(&content);
    if a == 0 {
        return ("err:BadAlignment".to_string(), "zero");
    }
    if a % 8 != 0 {
        return ("err:BadAlignment".to_string(), if lossy { "lossy" } else { "align" });
    }
    let mut kind_of = if lossy { "lossy" } else { "same" };
    let mut names: Vec<&String> = content.tensor_infos.keys().collect();
    names.sort_by(|x, y| x.as_bytes().cmp(y.as_bytes()));
    let mut tensors = String::new();
    for name in names {
        let info = &content.tensor_infos[name];
        let loaded = std::panic::catch_unwind(|| {
            content.tensor(&mut Cursor::new(bytes), name, &Device::Cpu).map(|_| ()).map_err(|e| format!("{e}"))
        });
        let loaded = match loaded {
            Ok(Ok(())) => Ok(()),
            Ok(Err(m)) => Err(m),
            Err(_) => Err("panic".to_string()),
        };
        let (elements, size) = sizes(info);
        if elements.is_none() || size.is_some_and(|s| s >= 1 << 64) {
            return ("err:SizeOverflow".to_string(), "overflow");
        }
        let Some(size) = size else {
            return ("err:NotWholeBlocks".to_string(), kind_of);
        };
        if let Err(m) = &loaded {
            if kind(m) == "NotWholeBlocks" {
                if std::env::var("ORACLE_DEBUG").is_ok() {
                    eprintln!("whole: {m}");
                }
                return ("err:Other".to_string(), "same");
            }
        }
        if info.offset % a != 0 {
            return ("err:MisalignedTensor".to_string(), if lossy { "lossy" } else { "misaligned" });
        }
        let end = content.tensor_data_offset as u128 + info.offset as u128 + size;
        match &loaded {
            Err(m) if kind(m) == "TensorPastEnd" => return ("err:TensorPastEnd".to_string(), kind_of),
            Err(m) if m.contains("not supported yet") || m.contains("scalar tensor cannot be quantized") => {
                if kind_of == "same" {
                    kind_of = "unloaded";
                }
            }
            Err(m) => {
                if std::env::var("ORACLE_DEBUG").is_ok() {
                    eprintln!("load: {m}");
                }
                return ("err:Other".to_string(), "same");
            }
            Ok(()) => {}
        }
        if end > bytes.len() as u128 {
            return ("err:TensorPastEnd".to_string(), if lossy { "lossy" } else { "empty_past_end" });
        }
        let shape: Vec<String> = info.shape.dims().iter().map(|d| d.to_string()).collect();
        tensors.push_str(&format!(
            "/t.{}.{:?}.{}.{}.{}",
            hex(name.as_bytes()),
            info.ggml_dtype,
            if shape.is_empty() { "-".to_string() } else { shape.join("_") },
            info.offset,
            size
        ));
    }
    let version = match content.magic {
        candle_core::quantized::gguf_file::VersionedMagic::GgufV1 => 1,
        candle_core::quantized::gguf_file::VersionedMagic::GgufV2 => 2,
        candle_core::quantized::gguf_file::VersionedMagic::GgufV3 => 3,
    };
    let mut out = format!("ok:v{version}.d{}", content.tensor_data_offset);
    let mut keys: Vec<&String> = content.metadata.keys().collect();
    keys.sort_by(|x, y| x.as_bytes().cmp(y.as_bytes()));
    for k in keys {
        out.push_str(&format!("/m.{}.", hex(k.as_bytes())));
        show(&content.metadata[k], &mut out);
    }
    out.push_str(&tensors);
    (out, kind_of)
}

fn main() {
    let path = std::env::args().nth(1).expect("name the file to write");
    if let Some(folder) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::panic::set_hook(Box::new(|_| {}));
    let mut random = Random(20261223);
    let mut out = String::new();
    for round in 0..2500 {
        let big = round % 50 == 0;
        for fault in FAULTS {
            let bytes = file(&mut random, fault, big);
            let (want, kind) = answer(&bytes);
            out.push_str(&format!("R {} {} {}\n", hex(&bytes), kind, want));
        }
    }
    // Every prefix of a few files.
    for _ in 0..20 {
        let bytes = file(&mut random, Fault::None, false);
        for keep in 0..bytes.len().min(600) {
            let (want, kind) = answer(&bytes[..keep]);
            out.push_str(&format!("R {} {} {}\n", hex(&bytes[..keep]), kind, want));
        }
    }
    std::fs::write(&path, out).unwrap();
}
