//! One whole MISB ST 0601 UAS Datalink Local Set packet: its framing, the
//! checksum verdict, its items and the common telemetry getters.
//!
//! Framing, the checksum and each item's tag and length come from the `misb`
//! crate. [`St0601Packet::parse`] reads a packet with its 16-byte key and BER
//! length; [`St0601Packet::from_value`] wraps a Local Set value the caller has
//! already separated from its key and length.

use broadcast_common::impl_spec_display;
use misb::st0601::Tag;

use crate::geo::{self, GeoPoint};
use crate::{St0601Value, decode, timestamp_from_micros};

/// The checksum verdict of an ST 0601 packet (ST 0601.19 tag 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum St0601Checksum {
    /// The checksum item matches the packet.
    Valid,
    /// The checksum item does not match the packet.
    Invalid {
        /// The checksum the packet carries.
        stored: u16,
        /// The checksum the packet's bytes sum to.
        computed: u16,
    },
    /// The packet ends without a checksum item.
    Absent,
    /// The key and BER length the checksum covers are not available, as for a
    /// value passed to [`St0601Packet::from_value`].
    Unverifiable,
}

impl St0601Checksum {
    /// The verdict's label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Invalid { .. } => "invalid",
            Self::Absent => "absent",
            Self::Unverifiable => "unverifiable",
        }
    }
}

impl_spec_display!(St0601Checksum);

/// A framing failure while reading an ST 0601 packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum St0601PacketError {
    /// The 16-byte key is not the UAS Datalink Local Set key.
    WrongKey,
    /// The input ends before the key, the length or the value does.
    Truncated,
    /// The BER length is malformed: indefinite, longer than four bytes, or
    /// longer than the input.
    BadLength,
    /// Any other framing failure `misb` reports.
    Malformed,
}

impl St0601PacketError {
    /// The error's label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::WrongKey => "wrong universal key",
            Self::Truncated => "truncated KLV",
            Self::BadLength => "malformed BER length or tag",
            Self::Malformed => "malformed KLV",
        }
    }

    fn from_misb(error: misb::Error) -> Self {
        match error {
            misb::Error::WrongKey => Self::WrongKey,
            misb::Error::Truncated => Self::Truncated,
            misb::Error::BadLength => Self::BadLength,
            _ => Self::Malformed,
        }
    }
}

impl_spec_display!(St0601PacketError);

impl core::error::Error for St0601PacketError {}

/// A framing failure while reading an item. Items after it cannot be located,
/// so the iterator ends after reporting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum St0601ItemError {
    /// The packet ends in the middle of an item's tag, length or value.
    Truncated,
    /// An item's BER-OID tag or BER length is malformed.
    BadLength,
    /// Any other framing failure `misb` reports.
    Malformed,
}

impl St0601ItemError {
    /// The error's label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Truncated => "truncated item",
            Self::BadLength => "malformed item tag or length",
            Self::Malformed => "malformed item",
        }
    }

    fn from_misb(error: misb::Error) -> Self {
        match error {
            misb::Error::Truncated => Self::Truncated,
            misb::Error::BadLength => Self::BadLength,
            _ => Self::Malformed,
        }
    }
}

impl_spec_display!(St0601ItemError);

impl core::error::Error for St0601ItemError {}

/// One MISB ST 0601 UAS Datalink Local Set packet, borrowed from the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct St0601Packet<'a> {
    value: &'a [u8],
    checksum: St0601Checksum,
}

impl<'a> St0601Packet<'a> {
    /// Reads a whole packet at the start of `buf`: its 16-byte key, BER length
    /// and value. Returns the packet and the number of bytes it used.
    ///
    /// A checksum that does not match is reported by [`checksum`](Self::checksum)
    /// and does not fail the parse.
    pub fn parse(buf: &'a [u8]) -> Result<(St0601Packet<'a>, usize), St0601PacketError> {
        let (packet, used) =
            misb::st0601::Packet::parse_unverified(buf).map_err(St0601PacketError::from_misb)?;
        let checksum = match misb::st0601::Packet::parse(buf) {
            Ok(_) => St0601Checksum::Valid,
            Err(misb::Error::Checksum { found, computed }) => St0601Checksum::Invalid {
                stored: found,
                computed,
            },
            Err(misb::Error::MissingChecksum) => St0601Checksum::Absent,
            Err(error) => return Err(St0601PacketError::from_misb(error)),
        };
        Ok((
            St0601Packet {
                value: packet.body(),
                checksum,
            },
            used,
        ))
    }

    /// Wraps a Local Set value that has already been separated from its key
    /// and BER length. Its checksum cannot be verified.
    pub fn from_value(value: &'a [u8]) -> St0601Packet<'a> {
        St0601Packet {
            value: misb::st0601::Packet::from_body(value).body(),
            checksum: St0601Checksum::Unverifiable,
        }
    }

    /// The checksum verdict.
    pub fn checksum(&self) -> St0601Checksum {
        self.checksum
    }

    /// The Local Set value bytes: every item, checksum item included.
    pub fn value(&self) -> &'a [u8] {
        self.value
    }

    /// The items in wire order. After a framing error the error is yielded
    /// once and the iterator ends; items before it are still returned.
    pub fn items(&self) -> St0601Items<'a> {
        St0601Items {
            inner: misb::klv::Items::new(self.value),
        }
    }

    fn misb(&self) -> misb::st0601::Packet<'a> {
        misb::st0601::Packet::from_body(self.value)
    }

    /// Precision Time Stamp (tag 2).
    pub fn timestamp(&self) -> Option<jiff::Timestamp> {
        self.misb().timestamp().and_then(timestamp_from_micros)
    }

    /// UAS Datalink Local Set version number (tag 65).
    pub fn version(&self) -> Option<u64> {
        self.misb().version()
    }

    /// Sensor position (tags 13, 14, 15).
    pub fn sensor_position(&self) -> Option<GeoPoint> {
        self.misb().sensor_position().map(geo::from_misb)
    }

    /// Frame centre on the ground (tags 23, 24, 25).
    pub fn frame_center(&self) -> Option<GeoPoint> {
        self.misb().frame_center().map(geo::from_misb)
    }

    /// Target location (tags 40, 41, 42).
    pub fn target_location(&self) -> Option<GeoPoint> {
        self.misb().target_location().map(geo::from_misb)
    }

    /// The four image corners on the ground, upper left, upper right, lower
    /// right and lower left (tags 82 to 89, or tags 26 to 33 about the frame
    /// centre).
    pub fn corners(&self) -> Option<[GeoPoint; 4]> {
        self.misb()
            .corners()
            .map(|corners| corners.map(geo::from_misb))
    }

    /// Platform heading in degrees true (tag 5).
    pub fn platform_heading(&self) -> Option<f64> {
        self.misb().platform_heading()
    }

    /// Platform pitch in degrees, nose up positive (tag 90, else tag 6).
    pub fn platform_pitch(&self) -> Option<f64> {
        self.misb().platform_pitch()
    }

    /// Platform roll in degrees, right wing down positive (tag 91, else tag 7).
    pub fn platform_roll(&self) -> Option<f64> {
        self.misb().platform_roll()
    }

    /// Sensor azimuth relative to the platform in degrees (tag 18).
    pub fn sensor_relative_azimuth(&self) -> Option<f64> {
        self.misb().float(Tag::SensorRelativeAzimuthAngle)
    }

    /// Sensor elevation relative to the platform in degrees (tag 19).
    pub fn sensor_relative_elevation(&self) -> Option<f64> {
        self.misb().float(Tag::SensorRelativeElevationAngle)
    }

    /// Sensor roll relative to the platform in degrees (tag 20).
    pub fn sensor_relative_roll(&self) -> Option<f64> {
        self.misb().float(Tag::SensorRelativeRollAngle)
    }

    /// Horizontal field of view in degrees (tag 16).
    pub fn horizontal_field_of_view(&self) -> Option<f64> {
        self.misb().float(Tag::SensorHorizontalFieldOfView)
    }

    /// Vertical field of view in degrees (tag 17).
    pub fn vertical_field_of_view(&self) -> Option<f64> {
        self.misb().float(Tag::SensorVerticalFieldOfView)
    }

    /// Slant range from the sensor to the filmed ground in metres (tag 21).
    pub fn slant_range(&self) -> Option<f64> {
        self.misb().float(Tag::SlantRange)
    }

    /// The point the camera is filming, with its range and bearing from the
    /// sensor. The source is frame centre, then target location, then a
    /// projection from the pointing angles.
    #[cfg(feature = "std")]
    pub fn aimpoint(&self) -> Option<St0601Aimpoint> {
        self.misb().aimpoint().map(St0601Aimpoint::from_misb)
    }
}

/// Where an [`St0601Aimpoint`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
#[cfg(feature = "std")]
pub enum St0601AimSource {
    /// The frame centre (tags 23, 24, 25).
    FrameCenter,
    /// The target location (tags 40, 41, 42).
    TargetLocation,
    /// Projected from the sensor position, pointing angles and slant range.
    Projected,
}

#[cfg(feature = "std")]
impl St0601AimSource {
    /// The source's label.
    pub fn name(&self) -> &'static str {
        match self {
            Self::FrameCenter => "frame center",
            Self::TargetLocation => "target location",
            Self::Projected => "projected",
        }
    }

    fn from_misb(source: misb::geo::AimSource) -> Self {
        match source {
            misb::geo::AimSource::FrameCenter => Self::FrameCenter,
            misb::geo::AimSource::TargetLocation => Self::TargetLocation,
            misb::geo::AimSource::Projected => Self::Projected,
        }
    }
}

#[cfg(feature = "std")]
impl_spec_display!(St0601AimSource);

/// The ground point the camera is filming.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
#[cfg(feature = "std")]
pub struct St0601Aimpoint {
    point: GeoPoint,
    source: St0601AimSource,
    ground_range_m: f64,
    bearing_deg: f64,
}

#[cfg(feature = "std")]
impl St0601Aimpoint {
    fn from_misb(aimpoint: misb::geo::Aimpoint) -> Self {
        Self {
            point: geo::from_misb(aimpoint.point),
            source: St0601AimSource::from_misb(aimpoint.source),
            ground_range_m: aimpoint.ground_range_m,
            bearing_deg: aimpoint.bearing_deg,
        }
    }

    /// The ground point the sensor is looking at.
    pub fn point(&self) -> GeoPoint {
        self.point
    }

    /// Which ST 0601 data produced the point.
    pub fn source(&self) -> St0601AimSource {
        self.source
    }

    /// Great-circle distance from the sensor's ground track to the point, in
    /// metres.
    pub fn ground_range_m(&self) -> f64 {
        self.ground_range_m
    }

    /// True bearing from the sensor to the point, degrees clockwise from north.
    pub fn bearing_deg(&self) -> f64 {
        self.bearing_deg
    }
}

/// The items of a packet, in wire order. See [`St0601Packet::items`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct St0601Items<'a> {
    inner: misb::klv::Items<'a>,
}

impl<'a> Iterator for St0601Items<'a> {
    type Item = Result<St0601Item<'a>, St0601ItemError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|result| {
            result
                .map(|raw| St0601Item {
                    tag: raw.tag,
                    raw: raw.value,
                })
                .map_err(St0601ItemError::from_misb)
        })
    }
}

/// One item of an ST 0601 packet: its BER-OID tag and its value bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct St0601Item<'a> {
    tag: u32,
    raw: &'a [u8],
}

impl<'a> St0601Item<'a> {
    /// The BER-OID item tag.
    pub fn tag(&self) -> u32 {
        self.tag
    }

    /// The item's value bytes, uninterpreted.
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    /// The tag's ST 0601 name, or `"Unknown"` for a tag ST 0601 does not define.
    pub fn name(&self) -> &'static str {
        misb::st0601::Item {
            tag: self.tag,
            raw: self.raw,
        }
        .name()
    }

    /// The decoded value; see [`decode`](crate::decode).
    pub fn value(&self) -> St0601Value<'a> {
        decode(self.tag, self.raw)
    }
}
