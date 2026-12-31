use watchtower_core::Coordinates;
#[test]
fn coordinate_bounds_are_inclusive_and_nonfinite_values_rejected() {
    for (latitude, longitude) in [(0.0, 0.0), (-90.0, -180.0), (90.0, 180.0)] {
        assert!(Coordinates {
            latitude,
            longitude
        }
        .validate()
        .is_ok());
    }
    for (latitude, longitude) in [
        (90.01, 0.0),
        (0.0, -180.01),
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
    ] {
        assert!(Coordinates {
            latitude,
            longitude
        }
        .validate()
        .is_err());
    }
}
