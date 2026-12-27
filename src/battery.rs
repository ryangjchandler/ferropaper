/// Charge left at each voltage, as TRMNL measured it on TRMNL X devices. The curve for the OG isn't public, but its
/// battery is also a single lithium cell. From `battery_curve.cpp` in the TRMNL firmware.
const CURVE: [(f64, f64); 15] = [
    (3.00, 0.0),
    (3.20, 1.0),
    (3.40, 2.0),
    (3.50, 3.0),
    (3.60, 5.0),
    (3.65, 7.0),
    (3.70, 14.0),
    (3.75, 23.0),
    (3.80, 38.0),
    (3.85, 52.0),
    (3.90, 61.0),
    (4.00, 74.0),
    (4.10, 85.0),
    (4.20, 95.0),
    (4.25, 100.0),
];

/// Estimate how full a battery is, as a percentage.
pub fn estimate_percent(voltage: f64) -> i32 {
    let next = CURVE.partition_point(|(point, _)| *point <= voltage);
    if next == 0 {
        return 0;
    }

    let (low, low_percent) = CURVE[next - 1];
    let Some((high, high_percent)) = CURVE.get(next) else {
        return 100;
    };

    (low_percent + (voltage - low) / (high - low) * (high_percent - low_percent)).round() as i32
}
