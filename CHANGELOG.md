# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.0] - 2026-12-04

### Changed

- Depends on `broadcast-core` 0.1 instead of `broadcast-common` 14: the
  `impl_spec_display!` macro moved there in `broadcast-common` 15.
  `broadcast-common` is now only a dev-dependency (15), so a
  `broadcast-common` major release no longer needs a release of this crate.
  No change to this crate's public API; the version is 0.4.0 because a
  dependency's major version changed.

## [0.3.0] - 2026-11-29

### Added

- `St0601Packet`: one whole ST 0601 packet, read with `St0601Packet::parse`
  (key, BER length and value; returns the bytes used) or wrapped from a bare
  Local Set value with `St0601Packet::from_value`. Framing and the checksum
  come from `misb`.
- `St0601Checksum` (`Valid`, `Invalid { stored, computed }`, `Absent`,
  `Unverifiable`). A bad checksum is reported here and does not fail the parse.
- `St0601Packet::items()`: the items in wire order as `St0601Item` (tag, raw
  bytes, name, decoded value). After a framing error the iterator yields one
  `St0601ItemError` and then ends.
- Packet getters for the common ST 0601 fields: timestamp, version, sensor
  position, frame centre, target location, corners, platform heading, pitch
  and roll, sensor relative azimuth, elevation and roll, horizontal and
  vertical field of view, and slant range.
- `std` feature (off by default): `St0601Packet::aimpoint()` returning
  `St0601Aimpoint` with its `St0601AimSource`.
- `TelemetrySample`, a format-neutral timed sample from
  `St0601Packet::telemetry()`: timestamp, position, `Attitude`, `Gimbal`,
  `FieldOfView`, frame centre and footprint. Angles are degrees and distances
  metres.

## [0.2.0] - 2026-11-23

### Added

- Typed accessors on `Pack` for the ST 0601.19 packs and lists that `misb`
  decodes: `image_horizon`, `control_commands`, `verified_commands`,
  `active_wavelengths`, `country_codes`, `frame_rate`, `wavelengths`,
  `airbase_locations`, `payloads`, `active_payloads`, `waypoints` and
  `view_domain`. Each returns `None` for another tag or malformed bytes.
  Lists are iterators that do not allocate.
- `GeoPoint`, the WGS84 position shared by the ST 0601 and ST 0903 views.
  `St0903GeoPoint` is now an alias of it.
- `St0903Vmti::algorithms()`, `algorithm(id)` and `ontologies()` for the ST
  0903.6 Algorithm Series (item 102) and Ontology Series (item 103), with
  `St0903Algorithm` and `St0903Ontology` views. Malformed elements yield
  `St0903SeriesError`.

### Changed

- Decoding uses `misb` 0.5 (was 0.2).
- `St0903VmtiItem` no longer has `AlgorithmSeries` or `OntologySeries`: items
  102 and 103 are typed now. Matches on the enum drop those arms.

## [0.1.0] - 2026-11-23

### Added

- `decode(tag, value)` returns a typed MISB ST 0601 item value: scaled numbers,
  integers, text, UTC instants as `jiff::Timestamp`, nested Local Sets with
  their standard named (typed ST 0102 Security and ST 0903 VMTI views for tags
  48 and 74), and packs/lists with their tag and raw value. Decoding is
  delegated to the `misb` crate; no `misb` type is public. Items that decoder
  leaves raw stay raw and are documented.
- `St0903Vmti::timestamp()` returns a `jiff::Timestamp`, matching
  `St0601Value::Time`; a value outside its range is `None`.
