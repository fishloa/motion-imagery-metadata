//! A format-neutral, timed telemetry sample: what a UAS payload reported at one
//! instant, in degrees and metres.
//!
//! [`St0601Packet::telemetry`] fills it from the packet's getters. Every angle
//! is in degrees, every height and distance in metres, and every position is a
//! WGS84 [`GeoPoint`]. Nothing here is specific to MISB ST 0601: the sample has
//! no container timestamp and no exposure, because no adapter supplies them yet.

use crate::{GeoPoint, St0601Packet};

/// One timed telemetry sample. Each group is `None` when the packet does not
/// carry the items it needs; see [`Attitude`], [`Gimbal`] and [`FieldOfView`]
/// for which items are required.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct TelemetrySample {
    timestamp: Option<jiff::Timestamp>,
    position: Option<GeoPoint>,
    attitude: Option<Attitude>,
    gimbal: Option<Gimbal>,
    field_of_view: Option<FieldOfView>,
    frame_center: Option<GeoPoint>,
    footprint: Option<[GeoPoint; 4]>,
}

impl TelemetrySample {
    /// The instant the sample was taken, UTC.
    pub fn timestamp(&self) -> Option<jiff::Timestamp> {
        self.timestamp
    }

    /// The platform (sensor) position: latitude and longitude in degrees,
    /// height in metres above the WGS84 ellipsoid when the packet carries it.
    pub fn position(&self) -> Option<GeoPoint> {
        self.position
    }

    /// The platform's attitude.
    pub fn attitude(&self) -> Option<Attitude> {
        self.attitude
    }

    /// The sensor's pointing relative to the platform.
    pub fn gimbal(&self) -> Option<Gimbal> {
        self.gimbal
    }

    /// The sensor's field of view.
    pub fn field_of_view(&self) -> Option<FieldOfView> {
        self.field_of_view
    }

    /// The ground position of the image centre.
    pub fn frame_center(&self) -> Option<GeoPoint> {
        self.frame_center
    }

    /// The four ground corners of the image, upper left, upper right, lower
    /// right and lower left.
    pub fn footprint(&self) -> Option<[GeoPoint; 4]> {
        self.footprint
    }
}

/// The platform's attitude, in degrees. Present only when the heading is.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Attitude {
    heading: f64,
    pitch: Option<f64>,
    roll: Option<f64>,
}

impl Attitude {
    /// Heading in degrees true, clockwise from north.
    pub fn heading(&self) -> f64 {
        self.heading
    }

    /// Pitch in degrees, nose up positive.
    pub fn pitch(&self) -> Option<f64> {
        self.pitch
    }

    /// Roll in degrees, right wing down positive.
    pub fn roll(&self) -> Option<f64> {
        self.roll
    }
}

/// The sensor's pointing relative to the platform, in degrees. Present only
/// when both the azimuth and the elevation are.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Gimbal {
    azimuth: f64,
    elevation: f64,
    roll: Option<f64>,
}

impl Gimbal {
    /// Azimuth relative to the platform's longitudinal axis, clockwise viewed
    /// from above.
    pub fn azimuth(&self) -> f64 {
        self.azimuth
    }

    /// Elevation relative to the platform, negative below the horizon plane.
    pub fn elevation(&self) -> f64 {
        self.elevation
    }

    /// Roll relative to the platform.
    pub fn roll(&self) -> Option<f64> {
        self.roll
    }
}

/// The sensor's field of view, in degrees. Present only when the horizontal
/// field of view is.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct FieldOfView {
    horizontal: f64,
    vertical: Option<f64>,
}

impl FieldOfView {
    /// Horizontal field of view in degrees.
    pub fn horizontal(&self) -> f64 {
        self.horizontal
    }

    /// Vertical field of view in degrees.
    pub fn vertical(&self) -> Option<f64> {
        self.vertical
    }
}

impl St0601Packet<'_> {
    /// The packet's telemetry as a [`TelemetrySample`].
    pub fn telemetry(&self) -> TelemetrySample {
        TelemetrySample {
            timestamp: self.timestamp(),
            position: self.sensor_position(),
            attitude: self.platform_heading().map(|heading| Attitude {
                heading,
                pitch: self.platform_pitch(),
                roll: self.platform_roll(),
            }),
            gimbal: match (
                self.sensor_relative_azimuth(),
                self.sensor_relative_elevation(),
            ) {
                (Some(azimuth), Some(elevation)) => Some(Gimbal {
                    azimuth,
                    elevation,
                    roll: self.sensor_relative_roll(),
                }),
                _ => None,
            },
            field_of_view: self
                .horizontal_field_of_view()
                .map(|horizontal| FieldOfView {
                    horizontal,
                    vertical: self.vertical_field_of_view(),
                }),
            frame_center: self.frame_center(),
            footprint: self.corners(),
        }
    }
}
