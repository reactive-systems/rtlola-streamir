# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 03.12.2026

### Changed
- Verdict, Value, Type, OutputReference compatible with rtlola-io-plugins

### Added
- Argmin and Argmax instance aggregations
- Argmin and Argmax for sliding, discrete and all windows, returning the time of the value in seconds.
- Support for Log and Ln functions
- All aggregations with `StreamAccessKind::AllAggregation` and the `all_aggregation` formatter method.
- `Function::Format` for the `format` function.
- Queries with `ExprKind::Query`, `Constant::QueryStatus` and the `query`, `type_query_id` and `type_query_status` formatter methods.
- `predict` operator with `PredictionOperation`, `StreamAccessKind::Predict` and the `predict_access` formatter method.
- Stream tags and global tags in the StreamIR.

## [0.1.0] - 15.05.2025

### Added
- Initial public release
