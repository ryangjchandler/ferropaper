use app::clock::Clock;

const SUMMER_EVENING: i64 = 1_782_927_020; // 2026-07-01 17:30:20 UTC

#[test]
fn every_second_of_a_minute_is_the_same_screen() {
    let clock = Clock::at(SUMMER_EVENING).unwrap();

    assert_eq!(clock.filename(), "screen-clock1-1782927000");
    assert_eq!(Clock::at(SUMMER_EVENING + 39), Some(clock));
    assert_ne!(Clock::at(SUMMER_EVENING + 40), Some(clock));
    assert_eq!(Clock::from_filename(&clock.filename()), Some(clock));
    assert_eq!(Clock::from_filename("screen-000001-1782927000"), None);
}

#[test]
fn a_screen_is_a_one_bit_png_in_the_local_time_zone() {
    let clock = Clock::at(SUMMER_EVENING).unwrap();
    let hour_later = Clock::at(SUMMER_EVENING + 3600).unwrap();
    let london = clock.render("Europe/London").unwrap();

    // London is an hour ahead of UTC in summer...
    assert_eq!(london, hour_later.render("UTC").unwrap());
    assert_ne!(london, clock.render("UTC").unwrap());

    let mut reader = png::Decoder::new(std::io::Cursor::new(london)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();

    assert_eq!((info.width, info.height), (800, 480));
    assert_eq!(
        (info.color_type, info.bit_depth),
        (png::ColorType::Grayscale, png::BitDepth::One)
    );

    // A missing font would leave the screen blank...
    let black: u32 = pixels.iter().map(|byte| byte.count_zeros()).sum();
    assert!((10_000..200_000).contains(&black), "{black} black pixels");
}

#[test]
fn an_unknown_time_zone_is_an_error() {
    assert!(Clock::at(SUMMER_EVENING).unwrap().render("Mars/Olympus").is_err());
}
