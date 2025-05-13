# RTLola to Solidity Compiler (TODO: badges)
[![Crate](https://img.shields.io/crates/v/rtlola-frontend.svg)](https://crates.io/crates/rtlola-frontend)
[![API](https://docs.rs/rtlola-frontend/badge.svg)](https://docs.rs/rtlola-frontend)
[![License](https://img.shields.io/crates/l/rtlola-frontend)](https://crates.io/crates/rtlola-frontend)

RTLola is a stream-based runtime verification framework.
This crate provides a compilation of RTLola to Solidity through the use of the [StreamIR framework](https://crates.io/crates/rtlola-streamir).

For more information we refer the the [accompaning paper](https://arxiv.org/abs/2504.21458).

The compilation of the StreamIR to Solidity is provided as a binary `rtlola2solidity`.
It takes as input the path to an rtlola specification and a specification of the function interface in TOML.
Each function is represented by a `[[function]]` block with an associated name, and contains a set of `[[function.argument]]`'s, which represent the arguments to this function and provides inputs to the associated input streams.

# Copyright

Copyright (C) CISPA - Helmholtz Center for Information Security 2024-2025. Authors: Jan Baumeister, Frederik Scheerer

