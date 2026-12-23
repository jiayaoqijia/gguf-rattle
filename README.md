<p align="center">
  <img src="docs/logo.svg" width="112" alt="" />
</p>

<h1 align="center">gguf-rattle</h1>

<p align="center">
  <strong>A reader of the GGUF file format, proved to accept exactly the files of a written definition, with every tensor inside the file, aligned and of the size that its type and shape need</strong>
  <br />
  It follows the reader <code>gguf_file.rs</code> of the Rust crate <a href="https://crates.io/crates/candle-core/0.11.1"><code>candle-core</code></a> 0.11.1 and the format's <a href="https://github.com/ggml-org/ggml/blob/cd6d2b75f5d3e4b2f3fe8e8fbc6c8b84ac80e74a/docs/gguf.md">own document</a>, in <a href="https://github.com/anthropics/rattle">Rattle</a>
</p>

<p align="center">
  <a href="#formal-verification"><img src="https://img.shields.io/badge/proofs-machine--checked-brightgreen" alt="proofs: machine-checked" /></a>
  <img src="https://img.shields.io/badge/unsafe-none-brightgreen" alt="unsafe: none" />
  <img src="https://img.shields.io/badge/axioms-none-brightgreen" alt="axioms: none" />
  <a href="#tests"><img src="https://img.shields.io/badge/tested%20against%20candle--core%200.11.1-48%2C000%2B%20cases-blue" alt="tested against candle-core 0.11.1: 48,000+ cases" /></a>
</p>

<p align="center">
  <a href="https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56"><img src="https://img.shields.io/badge/Rattle-3237c1496-blue?logo=anthropic&amp;logoColor=white" alt="Rattle: 3237c1496" /></a>
  <img src="https://img.shields.io/badge/platform-x86--64%20Linux-555555?logo=linux&amp;logoColor=white" alt="platform: x86-64 Linux" />
  <a href="#use-it-with-an-ai-model"><img src="https://img.shields.io/badge/AI%20skill-included-d97757?logo=claude&amp;logoColor=white" alt="AI skill: included" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-a42e2b?logo=gnu&amp;logoColor=white" alt="license: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> &middot;
  <a href="#formal-verification">Formal verification</a> &middot;
  <a href="#what-it-took">What it took</a> &middot;
  <a href="#design">Design</a> &middot;
  <a href="#api">API</a> &middot;
  <a href="#tests">Tests</a> &middot;
  <a href="#benchmarks">Benchmarks</a> &middot;
  <a href="#use-it-with-an-ai-model">AI skill</a> &middot;
  <a href="#faq">FAQ</a>
</p>

---

This library reads the GGUF format, the file format of ggml and llama.cpp for models. Its reader follows
`src/quantized/gguf_file.rs` of candle-core 0.11.1, at the crate's commit
[`59f8e903`](https://github.com/huggingface/candle/tree/59f8e903ca80a32ea7f8514b39748fc979e69e82), with the names of
its types. It isn't a port of candle: it has the reader of the format and nothing else of the crate, and it also
checks what the format's document asks of the alignment and of where the tensors lie.

> [!WARNING]
> **This is a research project, and it isn't ready for production.** Rattle is itself a research preview, and
> nobody has audited this code. The interface may change without notice.

> [!IMPORTANT]
> - **Proved:** `Content::read` gives `Ok` exactly for the files of a written [definition](gguf/specs/Format.antt),
>   with the definition's metadata and tensor infos, and for every other byte string the definition's error, in the
>   order that the reader looks for them, without a panic. For every file that it accepts, each tensor's bytes lie
>   inside the file, start at a multiple of the alignment, and are as many as its type and shape need, all without
>   overflow: the lemma `tensor-fits`. `get`, `tensor_info` and `tensor_data` give the definition's value, info and
>   bytes for a name. The [example](example/src/main.rt) proves with that lemma that a tensor never ends past the
>   file.
> - **Tested and not proved:** that the results are those of candle-core 0.11.1: the same for 38,006 generated files,
>   most of them valid files broken in one place. For 10,402 more, where this reader checks what the format's document
>   asks for, the document decides ([Tests](#tests)).
> - **Missing:** writing files, reading from a file or a stream, memory maps, and turning a tensor's bytes into
>   numbers. [The list](#what-is-missing).
> - **Different:** strings are bytes, not checked as UTF-8. The reader takes the whole file as a slice, and checks
>   where each tensor lies when it reads the file. [What differs](#what-differs).
> - **Limits:** the proofs say nothing about time or memory use. Each item of an array becomes a `Value`, however small
>   it is in the file: a file of 50 MB with one long array of bytes took 1.6 GB of memory to read. So limit the size of
>   the files that you take from strangers, or the memory of the program. A valid file is only a well-formed one: nothing here
>   says that the model in it is the one that you wanted, or harmless.

A GGUF file starts with a header: a magic number, a version, the number of tensors and of metadata entries. Then come
the entries, each a key and a value of one of 13 types, arrays among them; then for each tensor its name, dimensions,
type and offset; then padding to the alignment, and the tensors' bytes. Models are downloaded from strangers in this
format, so the reader is the part that a stranger's bytes reach first.

```rust
use gguf::{Content, Value};

pub fn total_bytes(file: &[u8]) -> u64 {
    match Content::read(file) {
        Ok(content) => {
            let mut total = 0;
            for (name, _) in &content.tensor_infos {
                if let Some(bytes) = content.tensor_data(file, name) {
                    total += bytes.len() as u64;
                }
            }
            total
        }
        Err(_) => 0,
    }
}
```

## Features

- **A definition of the format** as one function, [`read`](gguf/specs/Format.antt), from any bytes to the content or
  an error, that a reader of the format can check against its document: versions 1, 2 and 3, little-endian, all 13
  value types with nested arrays, and the 15 tensor types of candle-core, the quantized ones in blocks of 32 or 256.
- **A reader** whose result is that function's for every byte string, valid or not.
- **Tensors that stay inside the file**, with a lemma that says so for other crates to use.
- **Lookups by name** through `BTreeMap`s, in time that grows with the logarithm of the count.

## Quickstart

On x86-64 Linux, with [Bazel](https://bazel.build) (Bazelisk) and, for the tests, Rust:

```bash
# Rattle, at the commit that this repository is proved with
git clone https://github.com/anthropics/rattle.git
git -C rattle checkout 3237c1496
(cd rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd rattle/rattle && ./bootstrap.sh)

# This repository, beside it
git clone https://github.com/jiayaoqijia/gguf-rattle.git
cd gguf-rattle

# Check every proof, and run the example
bazel build //...
bazel run //example

# Write the test files and candle-core's answers, and replay them with the proved program
(cd tests/oracle && cargo run --release -- ../vectors/cases.txt)
bazel run //tests/vector_test -- $PWD/tests/vectors/cases.txt

# The same benchmark here and with candle-core
bazel run //bench
(cd bench/rust && cargo run --release)
```

The first build also checks the proofs of Rattle's standard library, which took about half an hour on 8 cores. Those of
this repository take some minutes more. The example prints:

```
file of 290 bytes: 4 metadata entries, 2 tensors, data from 224
general.name: demo
demo.ids: an array of 3 items
w: F32 [2], 8 bytes, ending at 232 of 290
q: Q8_0 [32], 34 bytes, ending at 290 of 290
cut in half: ArrayPastEnd
offset moved by one: MisalignedTensor
```

### In your own project

Add both modules to your `MODULE.bazel`, with the paths of your checkouts:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "../rattle/rattle")

bazel_dep(name = "gguf_rattle")
local_path_override(module_name = "gguf_rattle", path = "../gguf-rattle")
```

and depend on the library in your `BUILD.bazel`:

```starlark
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "app",
    deps = [
        "@rattle//library/std",
        "@gguf_rattle//gguf",
    ],
)
```

## Formal verification

`bazel build` checks the proof of every contract, and makes no executable if one fails. The definition of a valid file
is in [`gguf/specs/Format.antt`](gguf/specs/Format.antt). Its top is this:

```
-- What some bytes are as a GGUF file.
abbrev pub read : Bytes → Result Content GgufError
read b = read_from b (magic b)

abbrev pub read_from : Bytes → Result VersionedMagic GgufError → Result Content GgufError
read_from b (Err e) = Err e
read_from b (Ok v) = then (word (prefix v) b 8) (λ tc next. then (word (prefix v) b next) (λ kc start. body v b tc kc start))

-- The counts, then the entries and the infos, if the counts are at most 2^30 and could fit in what is left.
abbrev pub body : VersionedMagic → Bytes → ℕ → ℕ → ℕ → Result Content GgufError
body v b tc kc start =
    cond (ltb 1073741824 tc) (Err TooManyTensors)
    (cond (ltb 1073741824 kc) (Err TooManyEntries)
    (cond (ltb (length b - start) (kc * (prefix v + 5) + tc * (prefix v + 16))) (Err HeaderPastEnd)
    (then (entries v b kc start []) (λ es p. then (infos v b tc p []) (λ tensors end. finish v b es tensors end)))))
```

And the reader's contract:

```rust
pub fn read(bytes: &[u8]) -> Result<Content, GgufError>
    ensures { result ≡ specs.read bytes.now }
```

### What is checked

In the order that the reader checks it, which is candle-core's up to the alignment:

1. The magic, `GGUF` in either byte order, and the version, 1, 2 or 3. Version 1 writes lengths and dimensions in 32
   bits, the others in 64.
2. The counts of tensors and of entries, each at most 2^30, and that the bytes left could hold that many: 5 bytes and
   a length for each entry, 16 bytes and a length for each tensor.
3. Each entry: a key, a string, then a value type of the 13, then the value. A string is at most 2^30 bytes and lies
   inside the file; its zero bytes at the end are dropped, as candle-core does. A bool is 0 or 1. An array gives its
   items' type first, then its length, at most 2^30, whose items at their smallest size must fit in what is left.
   Arrays nest at most 64 deep.
4. Each tensor's info: a name, at most 4 dimensions, a known type, and an offset. The dimensions are reversed into
   the shape, as candle-core does.
5. The alignment: `general.alignment` if it is an unsigned number of 8 to 32 bits, or a signed one that isn't
   negative, else 32. It must be a multiple of 8 and not 0, as the document asks. The tensors' data starts at the
   first multiple of it after the infos.
6. Each tensor, in the order of the names: its number of elements is whole blocks of its type, its size in bytes has
   no overflow, its offset is a multiple of the alignment, and its bytes end by the end of the file.

Of two entries with one key, or two tensors with one name, the last is kept, as candle-core's `HashMap` does.

**Not checked:** whether two tensors share bytes, which the document doesn't forbid, nor the bytes of the padding.
Keys and names have no limit but that of a string, and aren't checked as ASCII or UTF-8.

**No count makes it allocate.** The reader keeps no room ahead for a count: every list grows with the items that it
reads, and every count is checked against the bytes that are left before its items are read. The proofs say that the
checks come in that order, and nothing about memory itself.

### What is proved

- `Content::read` gives the definition's answer for every byte string: `Ok` exactly for the valid files, with the
  definition's metadata, tensor infos and start of the data, and otherwise its error. It doesn't panic.
- **Tensors lie inside the file.** `tensor-fits` in [`gguf/lemmas/Placed.antt`](gguf/lemmas/Placed.antt): for every
  file `b` that `read` accepts and every tensor info `i` that a name finds, `size_of i.ggml_dtype i.shape ≡ Ok i.size`,
  `i.offset % alignment ≡ 0`, and `tensor_data_offset + i.offset + i.size ≤ length b`. Beside it, `read-placed` gives
  the whole record, with the alignment a positive multiple of 8 and the data's start a multiple of it.
- `get` and `tensor_info` give what the definition's map gives for the name. `tensor_data` gives the bytes between the
  start and the end of the named tensor. `Value::to_u64`, `to_bytes`, `GgmlDType::block_size` and `type_size` say
  what they give.
- Every function is `#[total]`, and every program here has no undefined behaviour, whatever its input.

[SOUNDNESS.md](SOUNDNESS.md) says this in full, with what is not proved.

### What the proofs rest on

> [!NOTE]
> Formal verification is never absolute. It moves the trust from the code to a smaller set of things.

- **The definition and the contracts.** A proof shows that the code does what they say, not that they say what you
  want. Compare the definition with the format's document, above all the sizes of the block types.
- **Rattle.** The proof is as good as AnTT's checker, the front end that reads the source, the contracts of the standard
  library, and the model of the processor and of Linux. Rattle's [threat
  model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
  lists these, with the holes that are known.
- **The whole program.** Rattle gives its guarantee to an executable, and the contracts of a library hold in one that
  it has verified. [`tests/vector_test`](tests/vector_test) is such a program.

**The proofs say nothing about time or memory.** Every function of the library is `#[total]`, so each call ends, but
how long it takes and how much memory it uses are not stated. A program can still end because it has no stack or heap
left.

## What it took

Lines of the library, without comments and blank ones:

| Package | Code | Contracts and specification | Proofs |
|:--|--:|--:|--:|
| `gguf` | 548 | 365 | 346 |

The lemmas for users in `gguf/lemmas`, about 160 lines more, are not counted. The reader has the shape of the
definition: one function for each part of the file, each with the definition's function as its contract, so that most
proved by the tactic alone. A value is a recursive enum, so `value_at` and `array_at` take the depth that is left, and
the definition counts the same depth down. The hand proofs are the numbers read from bytes, the trimming of strings,
the slice that `tensor_data` gives, and the lemma about the tensors' places, by induction on the list of tensors.

## Design

- The reader takes the whole file as a byte slice, and keeps a position in it. Every read checks first that the bytes
  are there.
- The metadata and the tensor infos are kept in `BTreeMap`s keyed by the bytes of the name, which keep the last of two
  equal names. Their order is the same on every run.
- The tensors are checked after the alignment is known, in the order of their names. A tensor info holds its size in
  bytes, which the check computes.
- `tensor_data` borrows the file, and gives a slice of it.

## API

| candle-core | Here |
|:--|:--|
| `Content::read(&mut reader)` | `Content::read(&bytes)`, on the whole file |
| `Content::magic`, `metadata`, `tensor_infos`, `tensor_data_offset` | The same, with `BTreeMap`s keyed by bytes |
| `Content::get` | `get`, by the key's bytes |
| `TensorInfo { ggml_dtype, shape, offset }` | The same, with `shape` a `Vec<u64>`, and `size` in bytes |
| `Content::tensor(reader, name, device)` | `tensor_info`, and `tensor_data` for the bytes |
| `Value` and its 13 variants, `ValueType` | The same, with `String(Vec<u8>)` |
| `Value::to_u64`, `to_string` | `to_u64`, and `to_bytes` |
| `GgmlDType`, `block_size`, `type_size` | The same 15 types |
| `VersionedMagic` | The same |
| Errors | `GgufError`, one kind for each check |

### What is missing

- Writing a file (`gguf_file::write`), reading from a file or a stream, and memory maps.
- Turning a tensor's bytes into numbers: candle-core's `QTensor` and its quantized kernels. `tensor_data` gives the
  bytes, and `block_size` and `type_size` say how they are laid out.
- The other conversions of `Value` (`to_u8`, `to_f32` and so on): match on the variant instead.
- The tensor types that candle-core 0.11.1 doesn't know, such as the IQ types: they are refused as `UnknownDType`.

### What differs

- Strings are bytes. candle-core decodes them as UTF-8 and puts a replacement character for bytes that aren't, so on
  such a file the two give other text.
- The checks of the alignment and of each tensor's place come from the document, and are made when the file is
  read: [What is checked](#what-is-checked), 5 and 6.
- Errors hold less: the bad magic, version, type, bool, dimension count or alignment, and no message.

## Related work

The name is that of the format. This isn't a port of the crate [`gguf`](https://crates.io/crates/gguf), another reader.

Two other projects read GGUF files in Rattle, as part of running models:
[exgota/rattle-serve](https://github.com/exgota/rattle-serve), a CPU inference server for GGUF models with an
OpenAI-compatible API, and
[Marxist-Leninist/rattle-qwen4-inference](https://github.com/Marxist-Leninist/rattle-qwen4-inference), a research
engine that runs a Qwen4 model from GGUF files. Nothing here comes from them.

## Use it with an AI model

[`skills/gguf-rattle`](skills/gguf-rattle/SKILL.md) is a skill for Claude Code and other tools that read
[Agent Skills](https://agentskills.io). It tells the model how to add the library to a project, what each function
promises, and how to use the lemma in a proof. In Claude Code:

```
/plugin marketplace add jiayaoqijia/gguf-rattle
/plugin install gguf-rattle@gguf-rattle
```

Or copy the folder into your tool's folder of skills:

```bash
cp -r skills/gguf-rattle ~/.claude/skills/
```

Then ask for what you need, for example:

> Read a GGUF file and prove that every tensor of type Q4_K that it holds has a size that is a multiple of 144.

Rattle's own [two skills](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/skills)
help with the language and its proofs, so install them too.

## Layout

| Folder | Contents |
|:--|:--|
| [`gguf/src`](gguf/src) | The code, with its contracts |
| [`gguf/specs`](gguf/specs) | The definition of the format |
| [`gguf/proofs`](gguf/proofs) | The proofs |
| [`gguf/lemmas`](gguf/lemmas) | The lemmas for users |
| [`example`](example) | A program that reads a file, with a proof that uses the lemma |
| [`skills`](skills) | The [skill for AI models](#use-it-with-an-ai-model) |
| [`tests/oracle`](tests/oracle) | A Rust program that writes test files and candle-core's answers |
| [`tests/vector_test`](tests/vector_test) | The proved program that replays them |
| [`bench`](bench) | The benchmarks, here and with candle-core |

## Tests

[`tests/oracle`](tests/oracle/src/main.rs) writes 48,408 files, and the proved program reads each and compares what
it gets with the answer. The files have versions 1, 2 and 3, both byte orders of the magic, values of all 13 types,
arrays nested to 3 levels and to more than 60, strings with zero bytes at the end and bytes outside ASCII, repeated
keys and names, every way of giving the alignment, and tensors of all 15 types with 0 to 4 dimensions. Each is valid,
or broken in one of 15 ways: cut short, a byte changed, a count too large, an unknown value type, a bool of 2, a
string too long, nesting too deep, five dimensions, an unknown tensor type, an offset moved off the alignment or past
the end, elements that aren't whole blocks, a size that overflows, or a tensor with no bytes past the end. And every
prefix of 20 valid files. An answer is the error's kind, or the version, the start of the data, every entry, and
every tensor's name, type, shape, offset and size, with its bytes.

38,006 answers are candle-core's: its reader's error, or its content, with every tensor that its loader takes loaded.
The other 10,402 answers are the definition's: those that turn on the checks of the alignment and of the tensors'
places, and those with strings that aren't UTF-8, where only the verdict is compared. The test counts them apart.

There is no CI. Checking the proofs needs a large machine, so each version is built and tested on a Linux machine
before it is pushed.

## Benchmarks

Reading files built by [`bench`](bench/src/main.rs) and [`bench/rust`](bench/rust/src/main.rs): the best of 21 runs,
then the best of three such runs, on a shared x86-64 Linux machine under load. A file like a small model has 200
entries, an array of 50,000 numbers and 2,000 F32 tensors.

| | This library | candle-core 0.11.1, LTO | candle-core, LTO and AVX2 |
|:--|--:|--:|--:|
| A file like a small model, 0.8 MB | 1.08 ms | 1.45 ms | 1.50 ms |
| 16,000 entries | 3.90 ms | 3.65 ms | 3.61 ms |
| An array of 400,000 numbers | 4.98 ms | 7.61 ms | 7.45 ms |
| 16,000 tensors | 5.45 ms | 4.84 ms | 4.88 ms |
| Arrays nested 60 deep | 2.42 µs | 4.88 µs | 4.99 µs |

The time grows in proportion with the number of entries, of array items and of tensors, and with the depth: about
twice as long for twice as many, in both readers. Between 200,000 and 400,000 array items it grows by 2.7 here, as
the list of values outgrows the cache. The two readers are about as fast. This one reads from a slice, and candle-core
from a reader.

## FAQ

### Is it ready for production?

No. It is a research project, and nobody has audited it.

### Can I use it from Rust or C?

Not yet. Rattle builds Rattle programs, and the guarantees hold in a program that it has verified.

### How do I prove something about the tensors of a file?

Take `tensor-fits` from [`gguf/lemmas/Placed.antt`](gguf/lemmas/Placed.antt) with the contract of `Content::read`,
as the [example](example/proofs/Lib.antt) does for `end_of`.

### Do I have to read the proofs?

No. Read the definition and the contracts of the functions that you call. The proofs are checked by the build.

### What happens if I change the code?

The build checks the proofs again, and fails if one no longer holds.

## Security

Nobody has audited this code. If you think that you have found a security bug, please report it
[privately](https://github.com/jiayaoqijia/gguf-rattle/security/advisories/new), and not in a public issue.
[SECURITY.md](SECURITY.md) says what counts as one. A contract that is proved but says the wrong thing does.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says what a change needs.

## License and credits

gguf-rattle is free software under the [GNU General Public License, version 3](LICENSE). You may use, study,
change and share it. If you distribute a program that contains it, that program has to be under a compatible license,
with its source.

The format is ggml's, as its [document](https://github.com/ggml-org/ggml/blob/cd6d2b75f5d3e4b2f3fe8e8fbc6c8b84ac80e74a/docs/gguf.md)
gives it, under the MIT License. The reader follows `gguf_file.rs` of
[candle-core](https://github.com/huggingface/candle) by Hugging Face, under the MIT License or the Apache License 2.0.
Their authors have no part in this library. [THIRD_PARTY.md](THIRD_PARTY.md) says what comes from where.

The layout of this page follows [mlkem-native](https://github.com/pq-code-package/mlkem-native) and
[ETH2030](https://github.com/alt-research/eth2030).
