---
name: gguf-rattle
description: "Use gguf-rattle, a reader of the GGUF model file format with proofs for Rattle, following candle-core 0.11.1's gguf_file.rs. Use when Rattle code (.rt files) reads GGUF files with `Content::read`, `get`, `tensor_info`, `tensor_data`, `Value`, `TensorInfo`, `GgmlDType`, `block_size` or `type_size`, when porting Rust code that uses candle-core's `gguf_file`, or when a proof has to say something about the tensors of a file, for example that a tensor lies inside the file or is aligned. For research only."
license: GPL-3.0-only
---

# gguf-rattle

A reader of the GGUF format, with the names of candle-core 0.11.1's `gguf_file.rs`. It is proved to give, for any
bytes, what a written definition of the format gives: `Ok` exactly for the valid files, else the error. Every tensor
of a file that it accepts lies inside the file, aligned, with the size that its type and shape need.

It is research code, not audited. Don't use it in production.

## Set up

Rattle builds on x86-64 Linux only. On another system, work in a Linux machine that has a built checkout of
[Rattle](https://github.com/anthropics/rattle). This library is proved with Rattle's commit `3237c1496`.

1. Look for a checkout of `gguf-rattle`. If there is none, clone `https://github.com/jiayaoqijia/gguf-rattle.git`
   beside the project.
2. Add this to the project's `MODULE.bazel`, with the real paths. Every module has to use the same `rattle`.

   ```starlark
   bazel_dep(name = "rattle")
   local_path_override(module_name = "rattle", path = "../rattle/rattle")

   bazel_dep(name = "gguf_rattle")
   local_path_override(module_name = "gguf_rattle", path = "../gguf-rattle")
   ```

3. Add `"@gguf_rattle//gguf"` to the `deps` of the target in `BUILD.bazel`, beside `"@rattle//library/std"`.

[`example`](../../example) is a whole program with a contract and its proof. Copy from it, since every build checks it.

## Call it

```rattle
use gguf::{Content, GgmlDType, GgufError, TensorInfo, Value};

let content: Content = match Content::read(&file) { Ok(c) => c, Err(e) => return };   // the whole file, as &[u8]
match content.get("general.name".as_bytes()) {                  // keys and names are bytes
    Some(Value::String(s)) => { let name: &Vec<u8> = s; }       // strings are bytes, not checked as UTF-8
    _ => {}
}
if let Some(info) = content.tensor_info(b"blk.0.attn_q.weight") {
    let t: GgmlDType = info.ggml_dtype;     // F32, F16, BF16, Q4_0 .. Q8_1, Q2K .. Q8K
    let shape: &Vec<u64> = &info.shape;     // reversed from the file's order, as candle-core does
    let size: u64 = info.size;              // bytes: elements / t.block_size() * t.type_size()
}
let bytes: Option<&[u8]> = content.tensor_data(&file, b"blk.0.attn_q.weight");  // a slice of the file
for (name, info) in &content.tensor_infos { }                  // BTreeMap, in the order of the names' bytes
```

These lines follow `example`, `tests/vector_test` and `bench`.

- `GgufError` has no `Debug`, so match on it instead of calling `unwrap`.
- `metadata` and `tensor_infos` are `BTreeMap<Vec<u8>, _>`. Of two equal keys the last is kept.
- The alignment and every tensor's place are checked by `read`: a tensor never needs a bounds check after it.
- Two tensors may share bytes: that is not checked.
- Missing: writing files, streams, memory maps, turning bytes into numbers.

## Prove with it

| Word, in `Rattle.gguf.specs` | Meaning |
|:--|:--|
| `read b` | The definition: the `Content` of the bytes, or the error |
| `body`, `entries`, `infos`, `finish`, `settle`, `placed` | Its steps: the counts, the entries, the infos, the alignment, the tensors |
| `value n magic t b at` | A value of type `t`, with `n` levels of nesting left |
| `size_of t shape` | A tensor's size in bytes, or `NotWholeBlocks` or `SizeOverflow` |
| `alignment_of meta` | The alignment that the metadata gives, 32 if none |
| `lookup name list` | What `get` and `tensor_info` find |
| `tensor_data b c name` | What `tensor_data` gives |

`Content::read` ensures `result ≡ specs.read bytes.now`, and `tensor_info` ensures `specs.seen result ≡ specs.lookup
name.now self.now.tensor_infos`.

The lemmas, in `Rattle.gguf.specs.Lemmas.Placed`:

```
tensor-fits : read b ≡ Ok c → lookup name c.tensor_infos ≡ Some i
              → Fits (alignment_of c.metadata) c.tensor_data_offset (length b) i
Fits a base len i = (size_of i.ggml_dtype i.shape ≡ Ok i.size) × (i.offset % a ≡ 0) × (base + i.offset + i.size ≤ len)
read-placed : read b ≡ Ok c → Placed b c
              -- every tensor Fits, the alignment is a positive multiple of 8, the data starts at a multiple of it
```

`example/proofs/Lib.antt` proves with `tensor-fits` that a tensor never ends past the file: it rewrites the result of
`tensor_info` into `lookup`, takes `.2` of `Fits`, and ends with `omega`. Start from it. The function that uses it
needs `requires { gguf_read bytes.now ≡ Ok content.now }`, with `ghost { from Rattle.gguf.specs.Format use read as
gguf_read };`.

## Check your work

- `bazel run //PACKAGE:NAME.dev` lists open goals in seconds to minutes, but gives no verdict. Only `bazel build` with
  exit status 0 does.
- The first build also checks Rattle's standard library, which takes about half an hour on 8 cores.
- If a goal stays open, strengthen an invariant or add a lemma. Don't weaken a contract, and don't use `unproved`,
  `proved = False` or an axiom, because then the proof says nothing.
- Rattle's own `rattle` and `antt` skills explain contracts, invariants and tactics.

## License

The library is under GPL-3.0. Tell the user if their project isn't under a compatible license, because a program that
contains the library can then not be distributed.
