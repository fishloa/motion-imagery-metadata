use crate::support::{ber_item, fixture};
use motion_imagery_metadata::{
    St0601Checksum, St0601ItemError, St0601Packet, St0601PacketError, St0601Value,
};

const DYNAMIC_ONLY: &str = "misb/DynamicOnlyMISMMSPacketData.bin";
const DYNAMIC_CONSTANT: &str = "misb/DynamicConstantMISMMSPacketData.bin";

fn misb_tags(bytes: &[u8]) -> Vec<u32> {
    let (packet, _) = misb::st0601::Packet::parse_unverified(bytes).expect("misb framing");
    packet
        .items()
        .map(|item| item.expect("misb item").tag)
        .collect()
}

fn with_key_and_length(body: &[u8]) -> Vec<u8> {
    let mut length = [0u8; 4];
    let n = misb::klv::write_ber_length(body.len(), &mut length).expect("length");
    let mut out = misb::st0601::KEY.to_vec();
    out.extend_from_slice(&length[..n]);
    out.extend_from_slice(body);
    out
}

#[test]
fn dynamic_only_parses_the_whole_packet() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, used) = St0601Packet::parse(&bytes).expect("parse");
    assert_eq!(used, bytes.len());
    assert_eq!(packet.checksum(), St0601Checksum::Valid);
    assert_eq!(packet.value().len(), bytes.len() - 16 - 1);
}

#[test]
fn items_come_back_in_wire_order_with_misb_tags() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let tags: Vec<u32> = packet
        .items()
        .map(|item| item.expect("item").tag())
        .collect();
    assert_eq!(tags, misb_tags(&bytes));
    assert_eq!(tags.first(), Some(&2));
    assert_eq!(tags.last(), Some(&1));
}

#[test]
fn items_decode_through_the_tag_table() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let heading = packet
        .items()
        .find_map(|item| item.ok().filter(|item| item.tag() == 5))
        .expect("tag 5");
    assert_eq!(heading.name(), "Platform Heading Angle");
    match heading.value() {
        St0601Value::Number(degrees) => {
            assert!((degrees - 159.974365).abs() < 1e-6, "{degrees}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(heading.raw(), &[0x71, 0xC2]);
}

#[test]
fn undefined_tag_is_unknown_and_bytes() {
    let body = ber_item(200, &[1, 2, 3]);
    let packet = St0601Packet::from_value(&body);
    let item = packet.items().next().expect("one item").expect("item");
    assert_eq!(item.name(), "Unknown");
    assert_eq!(item.value(), St0601Value::Bytes(&[1, 2, 3]));
}

#[test]
fn dynamic_only_getters_return_the_packet_values() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    assert_eq!(
        packet.timestamp(),
        Some("2009-01-12T22:08:22Z".parse().expect("timestamp"))
    );
    assert_eq!(packet.version(), Some(6));
    assert!((packet.platform_heading().expect("heading") - 159.974365).abs() < 1e-6);
    let sensor = packet.sensor_position().expect("sensor position");
    assert!(
        (sensor.lat() - 60.176822966).abs() < 1e-6,
        "{}",
        sensor.lat()
    );
    assert!(packet.frame_center().is_some());
    assert_eq!(packet.target_location(), None);
    assert_eq!(packet.corners(), None);
    assert!(packet.slant_range().is_some());
    assert!(packet.horizontal_field_of_view().is_some());
    assert!(packet.vertical_field_of_view().is_some());
    assert!(packet.sensor_relative_azimuth().is_some());
    assert!(packet.sensor_relative_elevation().is_some());
}

#[test]
fn dynamic_constant_reports_its_bad_checksum_and_keeps_every_item() {
    let bytes = fixture(DYNAMIC_CONSTANT);
    let (packet, used) = St0601Packet::parse(&bytes).expect("a bad checksum is not an error");
    assert_eq!(used, bytes.len());
    assert_eq!(
        packet.checksum(),
        St0601Checksum::Invalid {
            stored: 0xAA43,
            computed: 0x3E1E,
        }
    );
    let items: Vec<_> = packet.items().collect();
    assert!(items.iter().all(Result::is_ok));
    let tags: Vec<u32> = items
        .iter()
        .map(|item| item.as_ref().expect("item").tag())
        .collect();
    assert_eq!(tags, misb_tags(&bytes));
}

#[test]
fn packet_without_a_checksum_item_is_absent() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (whole, _) = St0601Packet::parse(&bytes).expect("parse");
    let body = &whole.value()[..whole.value().len() - 4];
    let packet_bytes = with_key_and_length(body);
    let (packet, used) = St0601Packet::parse(&packet_bytes).expect("parse");
    assert_eq!(used, packet_bytes.len());
    assert_eq!(packet.checksum(), St0601Checksum::Absent);
    let tags: Vec<u32> = packet
        .items()
        .map(|item| item.expect("item").tag())
        .collect();
    assert_eq!(tags.last(), Some(&65));
    assert_eq!(tags.len(), misb_tags(&bytes).len() - 1);
}

#[test]
fn from_value_cannot_verify_the_checksum() {
    let bytes = fixture(DYNAMIC_ONLY);
    let (whole, _) = St0601Packet::parse(&bytes).expect("parse");
    let packet = St0601Packet::from_value(whole.value());
    assert_eq!(packet.checksum(), St0601Checksum::Unverifiable);
    assert_eq!(packet.value(), whole.value());
    assert_eq!(packet.items().count(), misb_tags(&bytes).len());
    assert_eq!(packet.timestamp(), whole.timestamp());
}

#[test]
fn wrong_key_is_an_error() {
    let mut bytes = fixture(DYNAMIC_ONLY);
    bytes[0] ^= 0xFF;
    assert_eq!(
        St0601Packet::parse(&bytes).map(|(_, used)| used),
        Err(St0601PacketError::WrongKey)
    );
}

#[test]
fn truncated_packet_is_an_error() {
    let bytes = fixture(DYNAMIC_ONLY);
    assert_eq!(
        St0601Packet::parse(&bytes[..bytes.len() - 1]).map(|(_, used)| used),
        Err(St0601PacketError::Truncated)
    );
}

#[test]
fn indefinite_ber_length_is_an_error() {
    let mut bytes = fixture(DYNAMIC_ONLY);
    bytes[16] = 0x80;
    assert_eq!(
        St0601Packet::parse(&bytes).map(|(_, used)| used),
        Err(St0601PacketError::BadLength)
    );
}

#[test]
fn malformed_item_ends_the_iteration_after_the_items_before_it() {
    let mut body = ber_item(5, &[0x71, 0xC2]);
    body.extend_from_slice(&[0x0D, 0x0A, 0x00, 0x01]);
    let bytes = with_key_and_length(&body);
    let (packet, used) = St0601Packet::parse(&bytes).expect("framing of the packet");
    assert_eq!(used, bytes.len());
    assert_eq!(packet.checksum(), St0601Checksum::Absent);

    let mut items = packet.items();
    let first = items
        .next()
        .expect("first item")
        .expect("first item is well formed");
    assert_eq!(first.tag(), 5);
    assert_eq!(items.next(), Some(Err(St0601ItemError::Truncated)));
    assert_eq!(items.next(), None);
}

#[cfg(feature = "std")]
#[test]
fn aimpoint_is_the_frame_center_with_range_and_bearing() {
    use motion_imagery_metadata::St0601AimSource;

    let bytes = fixture(DYNAMIC_ONLY);
    let (packet, _) = St0601Packet::parse(&bytes).expect("parse");
    let aim = packet.aimpoint().expect("aimpoint");
    assert_eq!(aim.source(), St0601AimSource::FrameCenter);
    assert_eq!(Some(aim.point()), packet.frame_center());
    assert!(
        (aim.bearing_deg() - 272.737018).abs() < 1e-6,
        "{}",
        aim.bearing_deg()
    );
    assert!((aim.ground_range_m() - 11_535_158.05).abs() < 1e-1);
}
