//! The window icon (implementation-plan P9.3b): the placeholder icon as raw 64×64 RGBA.

use acas_app::icon::{SIZE, window_icon};

#[test]
fn the_window_icon_is_64_by_64_rgba() {
    let icon = window_icon();
    assert_eq!((icon.width, icon.height), (SIZE, SIZE));
    assert_eq!(icon.rgba.len(), (SIZE * SIZE * 4) as usize);
}

#[test]
fn its_corners_are_transparent_and_its_middle_is_opaque_blue() {
    let icon = window_icon();
    let pixel = |x: u32, y: u32| {
        let i = ((y * SIZE + x) * 4) as usize;
        [
            icon.rgba[i],
            icon.rgba[i + 1],
            icon.rgba[i + 2],
            icon.rgba[i + 3],
        ]
    };
    assert_eq!(pixel(0, 0)[3], 0, "the rounded corner is transparent");
    // Left of the integral sign, inside the rounded square: opaque and mostly blue.
    let [r, g, b, a] = pixel(16, 32);
    assert_eq!(a, 255);
    assert!(b > r && b > g, "{r} {g} {b}");
}
