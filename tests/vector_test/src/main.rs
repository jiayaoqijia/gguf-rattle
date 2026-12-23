// Copyright 2026 The gguf-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Replays the cases in the files named on the command line, which tests/oracle wrote, and compares what this
// library gives with the answer there. Cases of a kind other than `same` are counted apart; for `lossy` ones only
// the verdict is compared, since candle-core's text is not the file's bytes.

use gguf::{Content, GgmlDType, GgufError, Value, VersionedMagic};

fn push_hex(out: &mut Vec<u8>, bytes: &[u8]) {
    if bytes.is_empty() {
        out.push(b'-');
        return;
    }
    let digits = b"0123456789abcdef";
    for &b in bytes {
        out.push(digits[(b >> 4) as usize]);
        out.push(digits[(b & 15) as usize]);
    }
}

fn push_num(out: &mut Vec<u8>, n: u64) {
    let mut digits: Vec<u8> = Vec::new();
    let mut m = n;
    loop {
        digits.push(b'0' + (m % 10) as u8);
        m /= 10;
        if m == 0 {
            break;
        }
    }
    while let Some(d) = digits.pop() {
        out.push(d);
    }
}

fn unhex(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    if text == b"-" {
        return out;
    }
    let mut i = 0;
    while i + 1 < text.len() {
        let hi = if text[i] <= b'9' { text[i] - b'0' } else { text[i] - b'a' + 10 };
        let lo = if text[i + 1] <= b'9' { text[i + 1] - b'0' } else { text[i + 1] - b'a' + 10 };
        out.push(hi * 16 + lo);
        i += 2;
    }
    out
}

fn split(text: &[u8], at: u8) -> Vec<&[u8]> {
    let mut all: Vec<&[u8]> = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i <= text.len() {
        if i == text.len() || text[i] == at {
            all.push(&text[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    all
}

fn error_name(e: &GgufError) -> &'static [u8] {
    match e {
        GgufError::UnexpectedEnd => b"UnexpectedEnd",
        GgufError::UnknownMagic(_) => b"UnknownMagic",
        GgufError::UnsupportedVersion(_) => b"UnsupportedVersion",
        GgufError::TooManyTensors => b"TooManyTensors",
        GgufError::TooManyEntries => b"TooManyEntries",
        GgufError::HeaderPastEnd => b"HeaderPastEnd",
        GgufError::StringTooLong => b"StringTooLong",
        GgufError::StringPastEnd => b"StringPastEnd",
        GgufError::DepthExceeded => b"DepthExceeded",
        GgufError::BadBool(_) => b"BadBool",
        GgufError::UnknownValueType(_) => b"UnknownValueType",
        GgufError::ArrayTooLong => b"ArrayTooLong",
        GgufError::ArrayPastEnd => b"ArrayPastEnd",
        GgufError::TooManyDimensions(_) => b"TooManyDimensions",
        GgufError::UnknownDType(_) => b"UnknownDType",
        GgufError::BadAlignment(_) => b"BadAlignment",
        GgufError::SizeOverflow => b"SizeOverflow",
        GgufError::NotWholeBlocks => b"NotWholeBlocks",
        GgufError::MisalignedTensor => b"MisalignedTensor",
        GgufError::TensorPastEnd => b"TensorPastEnd",
    }
}

fn dtype_name(t: GgmlDType) -> &'static [u8] {
    match t {
        GgmlDType::F32 => b"F32",
        GgmlDType::F16 => b"F16",
        GgmlDType::BF16 => b"BF16",
        GgmlDType::Q4_0 => b"Q4_0",
        GgmlDType::Q4_1 => b"Q4_1",
        GgmlDType::Q5_0 => b"Q5_0",
        GgmlDType::Q5_1 => b"Q5_1",
        GgmlDType::Q8_0 => b"Q8_0",
        GgmlDType::Q8_1 => b"Q8_1",
        GgmlDType::Q2K => b"Q2K",
        GgmlDType::Q3K => b"Q3K",
        GgmlDType::Q4K => b"Q4K",
        GgmlDType::Q5K => b"Q5K",
        GgmlDType::Q6K => b"Q6K",
        GgmlDType::Q8K => b"Q8K",
    }
}

fn push_value(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::U8(x) => { out.extend_from_slice(b"u8_"); push_num(out, *x as u64); }
        Value::I8(x) => { out.extend_from_slice(b"i8_"); push_num(out, *x as u8 as u64); }
        Value::U16(x) => { out.extend_from_slice(b"u16_"); push_num(out, *x as u64); }
        Value::I16(x) => { out.extend_from_slice(b"i16_"); push_num(out, *x as u16 as u64); }
        Value::U32(x) => { out.extend_from_slice(b"u32_"); push_num(out, *x as u64); }
        Value::I32(x) => { out.extend_from_slice(b"i32_"); push_num(out, *x as u32 as u64); }
        Value::U64(x) => { out.extend_from_slice(b"u64_"); push_num(out, *x); }
        Value::I64(x) => { out.extend_from_slice(b"i64_"); push_num(out, *x as u64); }
        Value::F32(x) => { out.extend_from_slice(b"f32_"); push_num(out, x.to_bits() as u64); }
        Value::F64(x) => { out.extend_from_slice(b"f64_"); push_num(out, x.to_bits()); }
        Value::Bool(x) => out.extend_from_slice(if *x { b"b_1" } else { b"b_0" }),
        Value::String(s) => { out.extend_from_slice(b"s_"); push_hex(out, s); }
        Value::Array(items) => {
            out.push(b'a');
            push_num(out, items.len() as u64);
            out.push(b'[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push(b',');
                }
                push_value(out, item);
                first = false;
            }
            out.push(b']');
        }
    }
}

// What reading a file gives, written as the oracle writes it.
fn read(file: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    match Content::read(file) {
        Err(e) => {
            out.extend_from_slice(b"err:");
            out.extend_from_slice(error_name(&e));
        }
        Ok(c) => {
            out.extend_from_slice(match c.magic {
                VersionedMagic::GgufV1 => b"ok:v1.d",
                VersionedMagic::GgufV2 => b"ok:v2.d",
                VersionedMagic::GgufV3 => b"ok:v3.d",
            });
            push_num(&mut out, c.tensor_data_offset);
            for (k, v) in &c.metadata {
                out.extend_from_slice(b"/m.");
                push_hex(&mut out, k);
                out.push(b'.');
                push_value(&mut out, v);
            }
            for (name, info) in &c.tensor_infos {
                out.extend_from_slice(b"/t.");
                push_hex(&mut out, name);
                out.push(b'.');
                out.extend_from_slice(dtype_name(info.ggml_dtype));
                out.push(b'.');
                if info.shape.is_empty() {
                    out.push(b'-');
                }
                let mut first = true;
                for &d in &info.shape {
                    if !first {
                        out.push(b'_');
                    }
                    push_num(&mut out, d);
                    first = false;
                }
                out.push(b'.');
                push_num(&mut out, info.offset);
                out.push(b'.');
                push_num(&mut out, info.size);
                // The bytes that `tensor_data` gives are where the info says.
                let start = (c.tensor_data_offset + info.offset) as usize;
                match c.tensor_data(file, name) {
                    Some(data) if data.len() == info.size as usize && data == &file[start..start + data.len()] => {}
                    _ => return b"lost".to_vec(),
                }
            }
        }
    }
    out
}

fn verdict(answer: &[u8]) -> &[u8] {
    if answer.len() >= 3 && &answer[..3] == b"ok:" { b"ok" } else { answer }
}

fn main() {
    let mut passed = 0;
    let mut failed = 0;
    let mut apart = 0;
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).unwrap();
        let mut start = 0;
        let mut i = 0;
        while i < data.len() {
            if data[i] == b'\n' {
                let line = &data[start..i];
                let w = split(line, b' ');
                let got = read(&unhex(w[1]));
                let want = w[3];
                let same = if w[2] == b"lossy" { verdict(&got) == verdict(want) } else { got == want };
                if same {
                    if w[2] == b"same" { passed += 1; } else { apart += 1; }
                } else {
                    failed += 1;
                    if failed <= 10 {
                        let mut at = 0;
                        while at < got.len() && at < want.len() && got[at] == want[at] {
                            at += 1;
                        }
                        let from = if at > 40 { at - 40 } else { 0 };
                        println!("differs ({}): {}", std::str::from_utf8(w[2]).unwrap_or("?"),
                            std::str::from_utf8(&line[..line.len().min(160)]).unwrap_or("?"));
                        println!("   want: ...{}", std::str::from_utf8(&want[from..want.len().min(at + 80)]).unwrap_or("?"));
                        println!("    got: ...{}", std::str::from_utf8(&got[from..got.len().min(at + 80)]).unwrap_or("?"));
                    }
                }
                start = i + 1;
            }
            i += 1;
        }
    }
    println!("{passed} passed as candle-core reads, {apart} passed where the format's document decides, {failed} failed");
    if passed == 0 || failed > 0 {
        std::process::exit(1);
    }
}
