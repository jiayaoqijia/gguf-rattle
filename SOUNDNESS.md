# What the proofs show

Rattle checks a proof about each program that it builds. This page says what the proofs here claim, what they rest on
and what they leave open. Rattle's own [threat
model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
has the details.

## The definition of a file

[`gguf/specs/Format.antt`](gguf/specs/Format.antt) defines `read`, which gives for any bytes either the content of a
GGUF file or an error. In short, a file is valid when:

- it starts with the magic `GGUF`, in either byte order, and a version of 1, 2 or 3, each in 4 bytes, little-endian.
  In version 1, lengths, counts and dimensions take 4 bytes; in the others, 8;
- the count of tensors and the count of entries are each at most 2^30, and the bytes after them could hold that many:
  for an entry a length and 5 bytes, for a tensor a length and 16 bytes;
- each entry is a key, then a value type of the 13 and a value of it. A string is a length of at most 2^30 and that
  many bytes inside the file. A bool is 0 or 1. An array is its items' type, a length of at most 2^30 whose items, at
  the smallest size of their type, fit in the bytes left, and the items. Arrays nest at most 64 deep;
- each tensor info is a name, a number of dimensions of at most 4, the dimensions, a type of the 15, and an offset;
- the alignment, read from `general.alignment` as the [README](README.md#what-is-checked) says, is a multiple of 8 and
  not 0, and the tensors' data starts at the first multiple of it at or after the end of the infos;
- each tensor, in the order of the names, has a number of elements below 2^64 that is a whole number of its type's
  blocks, a size in bytes below 2^64, an offset that is a multiple of the alignment, and its bytes end by the end of
  the file.

A string's zero bytes at its end are dropped. Of two entries with one key, or two tensors with one name, the last is
kept. The content holds the version, the entries and the tensor infos, each as a list sorted by the bytes of the name,
and the start of the data. The sizes of the types are those of candle-core 0.11.1, from its `k_quants.rs`: F32 4
bytes, F16 and BF16 2; blocks of 32 elements in 18 bytes for Q4_0, 20 for Q4_1, 22 for Q5_0, 24 for Q5_1, 34 for Q8_0
and 36 for Q8_1; blocks of 256 in 84 bytes for Q2_K, 110 for Q3_K, 144 for Q4_K, 176 for Q5_K, 210 for Q6_K and 292
for Q8_K.

## What is proved

**The reader gives what the definition gives, for every byte string.** `Content::read(bytes)` returns exactly
`read bytes.now`: the same `Ok` for every valid file, with the same metadata, tensor infos and start of the data, and
the same error, in the same order, for every other. It doesn't panic.

**Every tensor lies inside the file, aligned, with the size that it needs.** In
[`gguf/lemmas/Placed.antt`](gguf/lemmas/Placed.antt), `tensor-fits` says: if `read b ≡ Ok c`, and a name finds the
tensor info `i` in `c.tensor_infos`, then `size_of i.ggml_dtype i.shape ≡ Ok i.size`, so its elements are whole
blocks and its size has no overflow; `i.offset` is a multiple of the alignment; and
`c.tensor_data_offset + i.offset + i.size ≤ length b`. `read-placed` gives this for every tensor at once, with the
alignment a positive multiple of 8 and the data's start a multiple of it. Other crates may use both, as the
[example](example/src/main.rt) does.

**The lookups give the definition's answers.** `get(key)` and `tensor_info(name)` give what the definition's sorted
lists give for the key. `tensor_data(bytes, name)`, for the bytes that the content was read from, gives the bytes
from `tensor_data_offset + offset` to that plus `size`, or `None` if there is no such tensor. `Value::to_u64`,
`Value::to_bytes`, `GgmlDType::block_size` and `type_size` give what the definition says.

**Every function of the library is `#[total]`**: each call ends, for every input, and none panics.

**Every program that Bazel builds here has no undefined behaviour, whatever its input.** Those are the ones in
`example`, `tests/vector_test` and `bench`. None reads or writes out of bounds, or uses freed or uninitialised memory.

- The proof covers a program with every crate below it, and with Rattle's standard library.
- It reaches down to the x86-64 executable.
- No crate uses `unsafe` or calls foreign code. None sets `proved = False`, lists modules as `unproved` or adds an
  axiom.

A program of yours that uses the library needs its own build, and gets its own proof.

## What is not proved, or not here

| Question | What there is instead |
|:--|:--|
| Does it behave as candle-core does? | The results are the same in more than 38,000 cases. The contracts say nothing of the crate |
| Do two tensors share bytes? | Not checked, and not proved either way. The format's document doesn't forbid it |
| How long does a read take? | Not proved. Each call ends, and the [benchmarks](README.md#benchmarks) measure some |
| How much memory does a read use? | Not proved. It keeps the entries and infos, and copies the strings. No list is made larger than the items read |
| Is the definition what the format's document says? | That is for a reader to judge. It is short, and the tests compare the results |
| Can a program run out of memory or stack? | Nothing. Either one ends the program, and the theorem allows that |

## Where the definition takes a side

- **Strings are bytes,** with the zero bytes at their end dropped. They aren't checked as UTF-8.
- **The alignment and the tensors' places are checked when the file is read,** as the format's document asks of them.
- **An error holds less** than a message: the kind, and the bad magic, version, type, bool, count of dimensions or
  alignment.

## What the proofs rest on

- **The definition and the contracts.** A proof shows that the code does what they say, not that they say what you
  want.
- **AnTT**, which checks the proofs. It is new.
- **Rattle's front end**, which turns the source into the form that the proofs are about. It isn't proved correct, and
  is known to compile some programs wrongly. Such a program still gets its proof, but of something other than what the
  source says. The tests run a program that was proved, so they would show a wrong result.
- **The definitions**: what that form means, the logic, and the contracts of the standard library, among them those of
  slices, `Vec`, `BTreeMap`, `from_le_bytes`, `f32::from_bits` and the checked arithmetic of the integers.
- **The machine model**: an x86-64-v3 processor and Linux, as Rattle describes them.
- **The build**: Rattle's own executable, Bazel and its caches.

## Memory

No proof bounds the memory. The counts in a file are checked against the bytes that are left before anything is read,
so a short file can't ask for a long list. But an item of one byte becomes a `Value`, some 32 times as large: a file of
50,000,049 bytes with one array of 50,000,000 bytes took 1.6 GB at its peak and 2 seconds.
