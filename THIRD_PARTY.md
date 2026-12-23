# Third-party sources

What is new here is under the [GNU General Public License, version 3](LICENSE). This page lists what comes from
elsewhere, and whose terms still hold for it.

## The format's document

The GGUF format is ggml's. Its definition here follows
[`docs/gguf.md`](https://github.com/ggml-org/ggml/blob/cd6d2b75f5d3e4b2f3fe8e8fbc6c8b84ac80e74a/docs/gguf.md) of
[ggml](https://github.com/ggml-org/ggml) at commit `cd6d2b75`, by the ggml authors, under the MIT License. No text of
it is copied here.

## The Rust crate `candle-core`

[`candle-core`](https://github.com/huggingface/candle) 0.11.1 is by Hugging Face and its contributors, under the MIT
License or the [Apache License 2.0](licenses/candle-core/LICENSE). The reader follows its `src/quantized/gguf_file.rs`
at the crate's commit `59f8e903ca80a32ea7f8514b39748fc979e69e82`: the names of the types, values, tensor types and
their sizes, the limits, and the order in which it looks for errors. The code is new. `tests/oracle` and `bench/rust`
depend on the crate, and `cargo` downloads it. No copy of it is in this repository.

## The frame of the repository

The frame of `example`, `tests` and `bench`, and of the pages, follows other ports by the same author, such as
[safetensors-rattle](https://github.com/jiayaoqijia/safetensors-rattle), under GPL-3.0.

## The random numbers of the tests

`tests/oracle/src/main.rs` has an xorshift generator, by George Marsaglia. It is well known and free of terms.

## Needed to build

[Rattle](https://github.com/anthropics/rattle) and its standard library are under the Apache License 2.0. They aren't
part of this repository, but a program that you build contains parts of them.

## Related work

[exgota/rattle-serve](https://github.com/exgota/rattle-serve) is a CPU inference server for GGUF models in Rattle,
with an OpenAI-compatible API, and
[Marxist-Leninist/rattle-qwen4-inference](https://github.com/Marxist-Leninist/rattle-qwen4-inference) a research
engine that runs a Qwen4 model from GGUF files in Rattle. Both read the format. Nothing here comes from them.
