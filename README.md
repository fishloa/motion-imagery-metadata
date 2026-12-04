# motion-imagery-metadata

Typed MISB ST 0601 UAS Datalink Local Set item values, decoded by the
[`misb`](https://crates.io/crates/misb) crate.

MISB ST 0601 is the telemetry a UAS payload computer carries next to full-motion
video in STANAG 4609: platform and sensor attitude, frame-centre position,
timestamps, and nested Local Sets for security markings and moving-target
indications. This crate turns one item, a BER-OID tag and its value bytes, into
a typed value.

## Usage

```rust
use motion_imagery_metadata::{decode, St0601Value};

let heading = decode(5, &[0x71, 0xC2]);
assert!(matches!(heading, St0601Value::Number(degrees) if (degrees - 159.9744).abs() < 1e-3));
```

A whole packet, with its key and BER length, goes through `St0601Packet`:

```rust
use motion_imagery_metadata::{St0601Checksum, St0601Packet};

let klv = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/fixtures/misb/DynamicOnlyMISMMSPacketData.bin"
));
let (packet, used) = St0601Packet::parse(klv).expect("an ST 0601 packet");
assert_eq!(used, klv.len());
assert_eq!(packet.checksum(), St0601Checksum::Valid);

for item in packet.items() {
    let item = item.expect("a well-formed item");
    let _ = (item.tag(), item.name(), item.value());
}

let sample = packet.telemetry();
assert!(sample.attitude().is_some());
assert!(sample.timestamp().is_some());
```

A bad checksum is reported by `checksum()` and does not fail the parse; a value
already separated from its key goes through `St0601Packet::from_value`, whose
checksum is `Unverifiable`. `telemetry()` returns a `TelemetrySample`: position,
attitude, gimbal, field of view, frame centre and footprint, in degrees and
metres.

The `readme` example runs these blocks as doctests.

## Scope

This crate decodes item *values* and whole ST 0601 packets (framing, checksum,
items and the telemetry getters), delegating to `misb`. KLV framing of the
stream itself (SMPTE ST 336 / ST 0107: the Universal Label, finding packets in a
byte stream) is still the caller's. Enable the `std` feature for
`St0601Packet::aimpoint()`. To consume the stream from `transmux`, enable that
crate's `motion-imagery-metadata` feature to call
`LocalSetItem::value_typed()`, which delegates here:

```toml
transmux = { version = "0.33", features = ["motion-imagery-metadata"] }
```

## Supported standards

- **MISB ST 0601.19** UAS Datalink Local Set: scaled numbers, unsigned and
  signed integers, UTF-8 text, and UTC instants (`St0601Value::Time`, a
  `jiff::Timestamp`).
- **MISB ST 0102.12** Security Metadata Local Set: `NestedSet::security()`
  returns the typed `St0102Security` view.
- **MISB ST 0903.6** Video Moving Target Indicator Local Set:
  `NestedSet::vmti()` returns `St0903Vmti`, with typed VMTI items, the
  algorithm and ontology series, targets, and a raw view for the MIIS ID item
  the decoder does not interpret.
- **Other nested Local Sets** (ST 0806, ST 1206, ST 1002, ST 1601, ST 1602,
  ST 1607): named by `NestedSet::standard()` and available uninterpreted
  through `NestedSet::raw()`.
- **Packs and lists**: `Pack` has a typed accessor for each ST 0601.19 pack
  and list that `misb` decodes: horizon pixels (81), control commands (115,
  116), active wavelengths (121), country codes (122), frame rate (127),
  wavelengths (128), airbase locations (130), payloads (138, 139), waypoints
  (141) and view domain (142). `Pack::raw()` returns the bytes.
- **Undefined tags**: `St0601Value::Bytes`.

## Dependencies

```toml
motion-imagery-metadata = "0.4"
```

Depends on `broadcast-common`, `misb` and `jiff`. No `misb` type appears in the
public API or in any trait impl.

## Credits

The ST 0601 tag table and the ST 0102 / ST 0903 / ST 1201 decoders come from
the [`misb`](https://crates.io/crates/misb) crate by Matt Busel.

MISB standards are published by the NSG MISB as US Government public-domain
works. The repository keeps the standards this crate relies on in `specs/`
(with a provenance file each), their full Markdown conversions in `specs-md/`,
and verified table transcriptions in `specs-verified/`; the test suite checks
the decoder against those transcriptions. None of the three directories is part
of the published crate.

## License

MIT OR Apache-2.0.
