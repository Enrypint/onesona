//! Draws the toggle wheel, so that it looks the same in every game: a thin ring around the avatar with one arc per toggle.
//! A solid arc means on, a line means off. A mod dims the game, puts the avatar inside and the names outside.

use std::f32::consts::{PI, TAU};

/// Everything is measured from the middle; 1 is the edge of the picture.
const RING: f32 = 0.68;
/// Half the thickness of an arc.
const ON: f32 = 0.017;
const OFF: f32 = 0.0045;
const CHOSEN: f32 = 0.030;
/// The chosen arc moves outward, and is hollow when its toggle is off.
const LIFT: f32 = 0.026;
const WALL: f32 = 0.0055;
const GAP: f32 = 0.045;
/// Closer to the middle nothing is chosen, so letting go there changes nothing.
const REST: f32 = 0.22;

/// Draws `count` white arcs clockwise from the top as RGBA. `on` has a bit for every toggle that is on.
pub fn draw(size: u32, count: u32, chosen: Option<u32>, on: u64) -> Vec<u8> {
    let pixel = 2.0 / size as f32;
    let step = TAU / count.max(1) as f32;
    let opacity = |x: f32, y: f32| {
        let radius = x.hypot(y);
        if (radius - RING).abs() > 0.1 {
            return 0.0;
        }
        let segment = nearest(count, x, y);
        let off_middle = ((x.atan2(-y) - segment as f32 * step + PI).rem_euclid(TAU) - PI).abs();
        // A single toggle fills the whole ring and has no ends.
        let end = if count > 1 { radius * (off_middle - step / 2.0).sin() + GAP } else { -1.0 };
        let is_on = on >> segment & 1 != 0;
        let arc = |ring: f32, half: f32| rounded((radius - ring).abs() - half, end, half);
        let (distance, strength) = match (chosen == Some(segment), is_on) {
            (true, true) => (arc(RING + LIFT, CHOSEN), 1.0),
            (true, false) => (arc(RING + LIFT, CHOSEN).max(-arc(RING + LIFT, CHOSEN) - 2.0 * WALL), 1.0),
            (false, true) => (arc(RING, ON), 0.92),
            (false, false) => (arc(RING, OFF), 0.55),
        };
        strength * (0.5 - distance / pixel).clamp(0.0, 1.0)
    };
    let center = |i: u32| (i as f32 + 0.5) * pixel - 1.0;
    let pixels = (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
    pixels.flat_map(|(x, y)| [255, 255, 255, (opacity(center(x), center(y)) * 255.0).round() as u8]).collect()
}

/// The toggle at a point, measured from the middle of the wheel.
pub fn toggle_at(count: u32, x: f32, y: f32) -> Option<u32> {
    (count > 0 && x.hypot(y) > REST).then(|| nearest(count, x, y))
}

fn nearest(count: u32, x: f32, y: f32) -> u32 {
    let count = count.max(1);
    (x.atan2(-y).rem_euclid(TAU) / TAU * count as f32).round() as u32 % count
}

/// Distance to a shape that lies inside both edges, with corners rounded by `radius`.
fn rounded(a: f32, b: f32, radius: f32) -> f32 {
    let (a, b) = (a + radius, b + radius);
    a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_choose_the_arc_they_point_at() {
        assert_eq!(toggle_at(4, 0.0, -0.9), Some(0));
        assert_eq!(toggle_at(4, 0.5, 0.1), Some(1));
        assert_eq!(toggle_at(4, -0.5, 0.1), Some(3));
        assert_eq!(toggle_at(4, 0.1, 0.1), None);
        assert_eq!(toggle_at(0, 0.9, 0.0), None);
    }

    #[test]
    fn an_arc_that_is_on_is_thicker() {
        let size = 200;
        let ink = |on: u64| draw(size, 3, None, on).chunks(4).map(|pixel| pixel[3] as u32).sum::<u32>();
        assert!(ink(0b001) > ink(0) && ink(0b111) > ink(0b001));
    }
}
