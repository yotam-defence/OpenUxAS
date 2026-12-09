//! Linear/geographical unit conversions, ported from the Ada generic
//! package `Unit_Conversion_Utilities` (instantiated here for `f64`).
//!
//! The formulae and constants are reproduced exactly, including the Ada
//! source's `DegreesToRadians` constant, which is defined as `180 / pi`
//! (the factor that converts radians to degrees, in spite of its name).
//! See [`DEGREES_TO_RADIANS`].

use std::f64::consts::PI;

/// Equatorial radius of the reference ellipsoid, in metres.
pub const RADIUS_EQUATORIAL_M: f64 = 6_378_135.0;

/// Flattening of the reference ellipsoid.
pub const FLATTENING: f64 = 3.352810664724998e-3;

/// Squared eccentricity of the reference ellipsoid.
pub const ECCENTRICITY_SQUARED: f64 = 6.694379990096503e-3;

/// The conversion factor the Ada code applies to latitude/longitude
/// degrees, defined there as `180.0 / Ada.Numerics.Pi`.
///
/// Despite the name, this value is numerically the radians-to-degrees
/// factor; it is kept verbatim to preserve the original behaviour.
pub const DEGREES_TO_RADIANS: f64 = 180.0 / PI;

/// Converts geodetic latitude/longitude into local north/east metres about
/// the first position it is given (Ada `Unit_Converter`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UnitConverter {
    latitude_initial_rad: f64,
    longitude_initial_rad: f64,
    radius_meridional_m: f64,
    radius_transverse_m: f64,
    radius_small_circle_latitude_m: f64,
    initialized: bool,
}

impl UnitConverter {
    /// Creates an uninitialized converter (Ada default `Initialized =
    /// False`).
    pub const fn new() -> Self {
        Self {
            latitude_initial_rad: 0.0,
            longitude_initial_rad: 0.0,
            radius_meridional_m: 0.0,
            radius_transverse_m: 0.0,
            radius_small_circle_latitude_m: 0.0,
            initialized: false,
        }
    }

    /// Returns whether [`initialize`](Self::initialize) has taken effect.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Fixes the local origin and derived radii (Ada `Initialize`).
    ///
    /// Like the original, this only has an effect the first time it is
    /// called; later calls are ignored. It assumes all subsequent
    /// conversions take place near the initial latitude/longitude.
    pub fn initialize(&mut self, latitude_init_rad: f64, longitude_init_rad: f64) {
        if self.initialized {
            return;
        }
        self.latitude_initial_rad = latitude_init_rad;
        self.longitude_initial_rad = longitude_init_rad;

        let sin_latitude = latitude_init_rad.sin();
        let base = 1.0 - (ECCENTRICITY_SQUARED * sin_latitude.powf(2.0));

        let denominator_meridional = base.powf(3.0 / 2.0);
        debug_assert!(denominator_meridional > 0.0);
        self.radius_meridional_m = if denominator_meridional <= 0.0 {
            0.0
        } else {
            RADIUS_EQUATORIAL_M * (1.0 - ECCENTRICITY_SQUARED) / denominator_meridional
        };

        let denominator_transverse = base.powf(0.5);
        debug_assert!(denominator_transverse > 0.0);
        self.radius_transverse_m = if denominator_transverse <= 0.0 {
            0.0
        } else {
            RADIUS_EQUATORIAL_M / denominator_transverse
        };

        self.radius_small_circle_latitude_m = self.radius_transverse_m * latitude_init_rad.cos();
        self.initialized = true;
    }

    /// Converts a latitude/longitude in degrees to `(north, east)` metres
    /// relative to the origin (Ada
    /// `Convert_LatLong_Degrees_To_NorthEast_Meters`).
    ///
    /// If the converter is not yet initialized, the given position becomes
    /// the origin, so the first conversion yields `(0.0, 0.0)`.
    pub fn convert_lat_long_degrees_to_north_east_meters(
        &mut self,
        latitude_deg: f64,
        longitude_deg: f64,
    ) -> (f64, f64) {
        let latitude_rad = latitude_deg * DEGREES_TO_RADIANS;
        let longitude_rad = longitude_deg * DEGREES_TO_RADIANS;
        if !self.initialized {
            self.initialize(latitude_rad, longitude_rad);
        }
        let north = self.radius_meridional_m * (latitude_rad - self.latitude_initial_rad);
        let east_radius = self.radius_small_circle_latitude_m;
        let east = east_radius * (longitude_rad - self.longitude_initial_rad);
        (north, east)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
    }

    fn convert(c: &mut UnitConverter, lat: f64, lon: f64) -> (f64, f64) {
        c.convert_lat_long_degrees_to_north_east_meters(lat, lon)
    }

    #[test]
    fn constants_match_the_ada_source() {
        assert_eq!(RADIUS_EQUATORIAL_M, 6_378_135.0);
        assert_eq!(FLATTENING, 3.352810664724998e-3);
        assert_eq!(ECCENTRICITY_SQUARED, 6.694379990096503e-3);
        assert_eq!(DEGREES_TO_RADIANS, 180.0 / std::f64::consts::PI);
    }

    #[test]
    fn new_converter_is_uninitialized() {
        let c = UnitConverter::new();
        assert!(!c.is_initialized());
        assert_eq!(c, UnitConverter::default());
    }

    #[test]
    fn initialize_at_the_equator() {
        let mut c = UnitConverter::new();
        c.initialize(0.0, 0.0);
        assert!(c.is_initialized());
        let a = RADIUS_EQUATORIAL_M;
        let meridional = a * (1.0 - ECCENTRICITY_SQUARED);
        assert!(close(c.radius_meridional_m, meridional));
        assert!(close(c.radius_transverse_m, a));
        assert!(close(c.radius_small_circle_latitude_m, a));
    }

    #[test]
    fn initialize_at_the_pole_has_zero_small_circle_radius() {
        let mut c = UnitConverter::new();
        c.initialize(std::f64::consts::FRAC_PI_2, 0.0);
        assert!(c.radius_small_circle_latitude_m.abs() < 1e-6);
        assert!(c.radius_meridional_m > RADIUS_EQUATORIAL_M);
    }

    #[test]
    fn initialize_matches_closed_form_at_mid_latitude() {
        let latitude: f64 = 0.7;
        let mut c = UnitConverter::new();
        c.initialize(latitude, 1.1);
        let s = latitude.sin();
        let w = 1.0 - ECCENTRICITY_SQUARED * s * s;
        let a = RADIUS_EQUATORIAL_M;
        let meridional = a * (1.0 - ECCENTRICITY_SQUARED) / (w * w.sqrt());
        let transverse = a / w.sqrt();
        assert!(close(c.radius_meridional_m, meridional));
        assert!(close(c.radius_transverse_m, transverse));
        let small_circle = transverse * latitude.cos();
        assert!(close(c.radius_small_circle_latitude_m, small_circle));
        assert_eq!(c.latitude_initial_rad, latitude);
        assert_eq!(c.longitude_initial_rad, 1.1);
    }

    #[test]
    fn initialize_is_only_effective_once() {
        let mut c = UnitConverter::new();
        c.initialize(0.1, 0.2);
        let snapshot = c;
        c.initialize(0.5, 0.6);
        assert_eq!(c, snapshot);
    }

    #[test]
    fn first_conversion_initializes_and_yields_origin() {
        let mut c = UnitConverter::new();
        let (north, east) = convert(&mut c, 10.0, 20.0);
        assert!(c.is_initialized());
        assert!(north.abs() < 1e-12);
        assert!(east.abs() < 1e-12);
        assert!(close(c.latitude_initial_rad, 10.0 * DEGREES_TO_RADIANS));
        assert!(close(c.longitude_initial_rad, 20.0 * DEGREES_TO_RADIANS));
    }

    #[test]
    fn later_conversions_are_offsets_from_the_origin() {
        let mut c = UnitConverter::new();
        convert(&mut c, 10.0, 20.0);
        let (north, east) = convert(&mut c, 11.0, 21.0);
        let d_lat = 11.0 * DEGREES_TO_RADIANS - 10.0 * DEGREES_TO_RADIANS;
        let d_lon = 21.0 * DEGREES_TO_RADIANS - 20.0 * DEGREES_TO_RADIANS;
        assert!(close(north, c.radius_meridional_m * d_lat));
        assert!(close(east, c.radius_small_circle_latitude_m * d_lon));
        let (south, west) = convert(&mut c, 9.0, 19.0);
        assert!(south < 0.0);
        assert!(west < 0.0);
    }

    #[test]
    fn explicit_initialize_then_convert_uses_that_origin() {
        let mut c = UnitConverter::new();
        c.initialize(0.0, 0.0);
        let (north, east) = convert(&mut c, 1.0, 0.0);
        assert!(north > 0.0);
        assert!(east.abs() < 1e-12);
    }
}
