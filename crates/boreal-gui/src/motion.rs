//! The VU meters' target and the system's "reduce motion" setting.

use crate::ballistics::{Needle, VU_STOPS, vu_position};

/// Below this linear level (−120 dBFS) there is no signal.
const SILENCE: f32 = 1e-6;

/// Needle position for an RMS level (linear) when `vu_ref_dbfs` reads 0 VU.
/// Silence, and anything that is not a level, rests on the lower stop.
pub fn vu_target(rms_linear: f32, vu_ref_dbfs: f32) -> f32 {
    if rms_linear.is_nan() || rms_linear <= SILENCE {
        return VU_STOPS.0;
    }
    vu_position(20.0 * rms_linear.log10() - vu_ref_dbfs)
}

/// One frame of a VU needle: it follows the RMS level over `dt` seconds, or
/// jumps onto it when `reduce` (reduced motion).
pub fn drive_vu(needle: &mut Needle, rms_linear: f32, vu_ref_dbfs: f32, dt: f32, reduce: bool) {
    let target = vu_target(rms_linear, vu_ref_dbfs);
    if reduce {
        needle.jump(target);
    } else {
        needle.step(target, dt);
    }
}

/// Whether the system asks for less animation.
///
/// Windows: client-area animations turned off. Elsewhere: no; reading the
/// macOS setting is still to do.
pub fn reduce_motion() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut enabled: i32 = 1;
        // SAFETY: `enabled` is a BOOL the call writes to.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
        };
        ok != 0 && enabled == 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}
