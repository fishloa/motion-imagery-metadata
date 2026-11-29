use crate::support::{ber_item, fixture};
use motion_imagery_metadata::St0601Packet;

const DYNAMIC_ONLY: &str = "misb/DynamicOnlyMISMMSPacketData.bin";
const DYNAMIC_CONSTANT: &str = "misb/DynamicConstantMISMMSPacketData.bin";

#[test]
fn dynamic_only_sample_is_populated_from_the_packet() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let sample = packet.telemetry();

    assert_eq!(
        sample.timestamp(),
        Some("2009-01-12T22:08:22Z".parse().expect("timestamp"))
    );
    let position = sample.position().expect("position");
    assert!(
        (position.lat() - 60.176822966).abs() < 1e-6,
        "{}",
        position.lat()
    );
    assert!(
        (position.lon() - 128.426759).abs() < 1e-6,
        "{}",
        position.lon()
    );

    let attitude = sample.attitude().expect("attitude");
    assert!((attitude.heading() - 159.974365).abs() < 1e-6);
    assert!((attitude.pitch().expect("pitch") + 0.431532).abs() < 1e-6);
    assert!((attitude.roll().expect("roll") - 3.405866).abs() < 1e-6);

    let gimbal = sample.gimbal().expect("gimbal");
    assert!((gimbal.azimuth() - 160.719211).abs() < 1e-6);
    assert!((gimbal.elevation() + 168.792325).abs() < 1e-6);
    assert_eq!(gimbal.roll(), Some(0.0));

    let fov = sample.field_of_view().expect("field of view");
    assert!((fov.horizontal() - 144.571298).abs() < 1e-6);
    assert!((fov.vertical().expect("vertical") - 152.643626).abs() < 1e-6);

    let centre = sample.frame_center().expect("frame centre");
    assert!((centre.lat() + 10.542389).abs() < 1e-6);
    assert_eq!(sample.footprint(), None);
}

#[test]
fn constant_packet_sample_carries_the_gimbal_roll() {
    let bytes = fixture(DYNAMIC_CONSTANT);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let roll = packet
        .telemetry()
        .gimbal()
        .expect("gimbal")
        .roll()
        .expect("gimbal roll");
    assert!((roll - 176.865438).abs() < 1e-6, "{roll}");
}

#[test]
fn sample_is_the_packet_getters_by_another_name() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let sample = packet.telemetry();
    assert_eq!(sample.position(), packet.sensor_position());
    assert_eq!(sample.frame_center(), packet.frame_center());
    assert_eq!(sample.footprint(), packet.corners());
    assert_eq!(
        sample.attitude().map(|a| a.heading()),
        packet.platform_heading()
    );
}

#[test]
fn heading_alone_gives_an_attitude_without_pitch_or_roll() {
    let body = ber_item(5, &[0x71, 0xC2]);
    let packet = St0601Packet::from_value(&body);
    let attitude = packet.telemetry().attitude().expect("attitude");
    assert!((attitude.heading() - 159.974365).abs() < 1e-6);
    assert_eq!(attitude.pitch(), None);
    assert_eq!(attitude.roll(), None);
}

#[test]
fn no_heading_means_no_attitude() {
    let body = ber_item(6, &[0xFD, 0x3D]);
    let packet = St0601Packet::from_value(&body);
    assert_eq!(packet.telemetry().attitude(), None);
}

#[test]
fn gimbal_needs_both_azimuth_and_elevation() {
    let only_azimuth = ber_item(18, &[0x72, 0x4A, 0x0A, 0x20]);
    let packet = St0601Packet::from_value(&only_azimuth);
    assert_eq!(packet.telemetry().gimbal(), None);
}

#[test]
fn field_of_view_needs_the_horizontal_angle() {
    let only_vertical = ber_item(17, &[0xD9, 0x17]);
    let packet = St0601Packet::from_value(&only_vertical);
    assert_eq!(packet.telemetry().field_of_view(), None);
}

#[test]
fn timestamp_alone_leaves_the_rest_empty() {
    let instant: jiff::Timestamp = "2009-01-12T22:08:22Z".parse().expect("timestamp");
    let micros = u64::try_from(instant.as_microsecond()).expect("positive instant");
    let body = ber_item(2, &micros.to_be_bytes());
    let sample = St0601Packet::from_value(&body).telemetry();
    assert_eq!(
        sample.timestamp(),
        Some("2009-01-12T22:08:22Z".parse().expect("timestamp"))
    );
    assert_eq!(sample.position(), None);
    assert_eq!(sample.attitude(), None);
    assert_eq!(sample.gimbal(), None);
    assert_eq!(sample.field_of_view(), None);
    assert_eq!(sample.frame_center(), None);
    assert_eq!(sample.footprint(), None);
}

#[test]
fn full_corner_set_becomes_the_footprint() {
    let mut body = Vec::new();
    for tag in 82..=89 {
        body.extend(ber_item(tag, &[0x00, 0x10, 0x00, 0x00]));
    }
    let packet = St0601Packet::from_value(&body);
    let footprint = packet.telemetry().footprint().expect("footprint");
    assert_eq!(Some(footprint), packet.corners());
}
