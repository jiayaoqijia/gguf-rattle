// Copyright 2026 The gguf-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Times reading GGUF files with this library: a file shaped like a small model, then files of n, 2n and 4n keys,
// array items and tensors, and arrays nested 15, 30 and 60 deep. bench/rust reads the same files with candle-core.

use gguf::Content;
use std::hint::black_box;
use std::time::Instant;

fn read(file: &[u8]) -> usize {
    match Content::read(file) {
        Ok(c) => c.metadata.len() + c.tensor_infos.len(),
        Err(_) => 0,
    }
}

fn push_u32(out: &mut Vec<u8>, x: u32) {
    out.extend_from_slice(&x.to_le_bytes());
}

fn push_u64(out: &mut Vec<u8>, x: u64) {
    out.extend_from_slice(&x.to_le_bytes());
}

fn push_text(out: &mut Vec<u8>, s: &[u8]) {
    push_u64(out, s.len() as u64);
    out.extend_from_slice(s);
}

fn pad(out: &mut Vec<u8>) {
    while out.len() % 32 != 0 {
        out.push(0);
    }
}

/// A version 3 file with `keys` u32 entries, one array of `items` u32s, an entry of arrays `depth` deep, and
/// `tensors` F32 tensors of 64 numbers each.
fn make(keys: usize, items: usize, depth: usize, tensors: usize) -> Vec<u8> {
    let mut f: Vec<u8> = Vec::new();
    push_u32(&mut f, 0x46554747);
    push_u32(&mut f, 3);
    push_u64(&mut f, tensors as u64);
    let extra = if depth > 0 { 2 } else { 1 };
    push_u64(&mut f, (keys + extra) as u64);
    for i in 0..keys {
        push_text(&mut f, format!("model.key.{}", i).as_bytes());
        push_u32(&mut f, 4);
        push_u32(&mut f, i as u32);
    }
    push_text(&mut f, b"tokenizer.ids");
    push_u32(&mut f, 9);
    push_u32(&mut f, 4);
    push_u64(&mut f, items as u64);
    for i in 0..items {
        push_u32(&mut f, i as u32);
    }
    if depth > 0 {
        push_text(&mut f, b"deep");
        push_u32(&mut f, 9);
        for _ in 1..depth {
            push_u32(&mut f, 9);
            push_u64(&mut f, 1);
        }
        push_u32(&mut f, 4);
        push_u64(&mut f, 1);
        push_u32(&mut f, 7);
    }
    for i in 0..tensors {
        push_text(&mut f, format!("blk.{}.weight", i).as_bytes());
        push_u32(&mut f, 1);
        push_u64(&mut f, 64);
        push_u32(&mut f, 0);
        push_u64(&mut f, (i * 256) as u64);
    }
    pad(&mut f);
    for i in 0..tensors * 256 {
        f.push(i as u8);
    }
    f
}

const RUNS: usize = 21;

fn report(name: &str, best: u64, answer: usize) {
    println!("{:<22} {:>9}.{:02} us   ({})", name, best / 1000, best % 1000 / 10, answer);
}

fn timed(name: &str, file: &[u8]) -> u64 {
    let mut best = u64::MAX;
    let mut answer = 0;
    for _ in 0..RUNS {
        let start = Instant::now();
        answer = read(black_box(file));
        best = best.min(start.elapsed().as_nanos() as u64);
    }
    report(name, best, answer);
    best
}

fn growth(what: &str, times: [u64; 3]) {
    let a = times[1] * 100 / times[0].max(1);
    let b = times[2] * 100 / times[1].max(1);
    println!("{:<22} x{}.{:02} then x{}.{:02} per doubling", what, a / 100, a % 100, b / 100, b % 100);
}

fn main() {
    let model = make(200, 50000, 0, 2000);
    timed("model-like file", &model);
    let mut t = [0u64; 3];
    for (k, n) in [4000usize, 8000, 16000].iter().enumerate() {
        t[k] = timed(&format!("{} keys", n), &make(*n, 0, 0, 0));
    }
    growth("keys", t);
    for (k, n) in [100000usize, 200000, 400000].iter().enumerate() {
        t[k] = timed(&format!("{} array items", n), &make(0, *n, 0, 0));
    }
    growth("array items", t);
    for (k, n) in [4000usize, 8000, 16000].iter().enumerate() {
        t[k] = timed(&format!("{} tensors", n), &make(0, 0, 0, *n));
    }
    growth("tensors", t);
    for (k, n) in [15usize, 30, 60].iter().enumerate() {
        t[k] = timed(&format!("nested {} deep", n), &make(0, 0, *n, 0));
    }
    growth("depth", t);
}
