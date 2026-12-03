# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 03.12.2026

### Changed
- Adapt to new StreamIR version
- Use Values and Verdicts from rtlola-io-plugins

### Added
- Support rtlola-io-plugins and rtlola-interpreter-macros
- Argmin and Argmax instance aggregations
- Argmin and Argmax for sliding and all windows, returning the time of the value in seconds.
- Support for Log and Ln functions
- All aggregations
- Support for the `format` function.
- Config Builder
- `QueuedMonitor` to run the monitor in a separate thread, communicating through channels.
- Queries to external databases through the `QueryInterface` trait, with `SqliteDatabase`, `Tile38Database` and `BrightSky` as implementations.
- Support for the `predict` operator with linear and polynomial regression.

## [0.1.0] - 15.05.2025

### Added
- Initial public release