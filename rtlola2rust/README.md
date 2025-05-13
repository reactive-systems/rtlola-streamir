# RTLola to Rust Compiler (TODO: badges, streamir link)
[![Crate](https://img.shields.io/crates/v/rtlola-frontend.svg)](https://crates.io/crates/rtlola-frontend)
[![API](https://docs.rs/rtlola-frontend/badge.svg)](https://docs.rs/rtlola-frontend)
[![License](https://img.shields.io/crates/l/rtlola-frontend)](https://crates.io/crates/rtlola-frontend)

RTLola is a stream-based runtime verification framework.
This crate provides a compiler from RTLola to Rust through the use of the [StreamIR library](https://crates.io/rtlola-streamir).

For more information we refer the the [accompaning paper](https://arxiv.org/abs/2504.21458).

## Embedded Rust

Our compiler optionally allows to compile a `no_std` version of the monitor with the help of [heapless](https://crates.io/crates/heapless).
Use `--no-std` to make use of this feature, and specify the maximal number of instances per parameterized stream through the `--num-instances` argument:
```
$ rtlola2rust --no-std --num_instances a=10,b=50 test.lola
```

# Copyright

Copyright (C) CISPA - Helmholtz Center for Information Security 2024-2025. Authors: Jan Baumeister, Frederik Scheerer

