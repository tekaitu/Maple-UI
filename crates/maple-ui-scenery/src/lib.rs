//! The movement of Maple's title background: three layers of one landscape, light that breathes, and leaves in the wind.
//!
//! The host owns the pictures and draws the quads of each frame in order. Without this library it shows the layers at rest, so
//! nothing here has a second version. A frame allocates nothing, and a quad is [`QUAD`] numbers in the buffer of the host.

/// Numbers per quad: picture, opacity, x and y of the corners (top left, bottom left, bottom right, top right), then u0, v0, u1, v1.
pub const QUAD: usize = 14;
/// Most quads in a frame, so that a host can size its buffer once.
pub const MAX_QUADS: usize = 3 + LIGHTS.len() + SPARKS + FIREFLIES + LEAVES;
/// `TitleScene` in Maple-Client has room for this many.
const _: () = assert!(MAX_QUADS <= 64);

const FAR: f32 = 0.0;
const MIDDLE: f32 = 1.0;
const NEAR: f32 = 2.0;
/// Square cells next to each other: three leaves, then a soft round light.
const SPRITES: f32 = 3.0;
const CELLS: f32 = 4.0;
const LIGHT: usize = 3;

const ASPECT: f32 = 16.0 / 9.0;
/// The pictures are drawn this much larger than the screen, which is the room they have to move in.
const OVERSCAN: f32 = 1.05;
/// How far a layer follows the pointer and the sway, as a part of the width. The far one moves least.
const DEPTH: [f32; 3] = [0.004, 0.009, 0.018];

/// Lights in the picture: the layer, where they are in it, their size as a part of the height, opacity, and how much they flicker.
const LIGHTS: [(usize, f32, f32, f32, f32, f32); 5] = [
    (0, 0.2917, 0.388, 0.95, 0.30, 0.14),
    (1, 0.6465, 0.633, 0.13, 0.42, 0.30),
    (1, 0.7110, 0.633, 0.13, 0.42, 0.30),
    (1, 0.7370, 0.604, 0.19, 0.34, 0.12),
    (1, 0.7370, 0.538, 0.10, 0.22, 0.12),
];
const SPARKS: usize = 16;
const FIREFLIES: usize = 9;
const LEAVES: usize = 20;

#[derive(Clone, Copy, Default)]
struct Leaf {
    x: f32,
    y: f32,
    size: f32,
    turn: f32,
    spin: f32,
    flip: f32,
    phase: f32,
    kind: usize,
}

/// Where a layer is on the screen this frame.
#[derive(Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

pub struct Scenery {
    time: f32,
    pointer: (f32, f32),
    leaves: [Leaf; LEAVES],
    random: u32,
}

impl Default for Scenery {
    fn default() -> Self {
        Self::new(0x4D41_504C)
    }
}

impl Scenery {
    pub fn new(seed: u32) -> Self {
        let mut scenery = Self {
            time: 0.0,
            pointer: (0.0, 0.0),
            leaves: [Leaf::default(); LEAVES],
            random: seed | 1,
        };
        for i in 0..LEAVES {
            let mut leaf = scenery.leaf(i);
            // The first frame already has leaves everywhere.
            leaf.y = scenery.next();
            scenery.leaves[i] = leaf;
        }
        scenery
    }

    /// Moves on by `seconds` and writes the quads of a `width` by `height` screen to `out`. The pointer is in the same units.
    /// Returns how many quads were written; none when the screen is empty or `out` is too small.
    pub fn frame(
        &mut self,
        width: f32,
        height: f32,
        seconds: f32,
        pointer: (f32, f32),
        out: &mut [f32],
    ) -> usize {
        let usable = |value: f32| value.is_finite() && value > 0.0;
        if !usable(width) || !usable(height) || out.len() < MAX_QUADS * QUAD {
            return 0;
        }
        // After a pause, such as another page on top, everything goes on from where it was.
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 0.1)
        } else {
            0.0
        };
        // Starts over after ten hours, before steps get too small to be added exactly.
        self.time = (self.time + seconds) % 36_000.0;
        self.follow(pointer, width, height, seconds);
        self.fall(seconds, width / height);

        let mut quads = Quads { out, count: 0 };
        let places = [0, 1, 2].map(|layer| self.place(layer, width, height));
        layer(&mut quads, FAR, places[0], width, height);
        self.light(&mut quads, &places, 0, height);
        layer(&mut quads, MIDDLE, places[1], width, height);
        for index in 1..LIGHTS.len() {
            self.light(&mut quads, &places, index, height);
        }
        self.sparks(&mut quads, places[1], height);
        self.fireflies(&mut quads, width, height);
        // Small leaves are far away, so they pass behind the trees in front.
        self.draw_leaves(&mut quads, width, height, false);
        layer(&mut quads, NEAR, places[2], width, height);
        self.draw_leaves(&mut quads, width, height, true);
        quads.count
    }

    fn follow(&mut self, pointer: (f32, f32), width: f32, height: f32, seconds: f32) {
        let target = |at: f32, size: f32| {
            if at.is_finite() {
                (at / size * 2.0 - 1.0).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let step = 1.0 - (-seconds * 2.5).exp();
        self.pointer.0 += (target(pointer.0, width) - self.pointer.0) * step;
        self.pointer.1 += (target(pointer.1, height) - self.pointer.1) * step;
    }

    fn place(&self, layer: usize, width: f32, height: f32) -> Place {
        let scale = (width / ASPECT).max(height) * OVERSCAN;
        let size = (scale * ASPECT, scale);
        let sway = (self.time * 0.11).sin() * 0.35;
        let depth = DEPTH[layer] * width;
        Place {
            x: (width - size.0) / 2.0 - (self.pointer.0 + sway) * depth,
            y: (height - size.1) / 2.0 - self.pointer.1 * depth * 0.5,
            width: size.0,
            height: size.1,
        }
    }

    fn light(&self, quads: &mut Quads<'_>, places: &[Place; 3], index: usize, height: f32) {
        let (layer, u, v, size, opacity, flicker) = LIGHTS[index];
        let place = places[layer];
        let phase = index as f32 * 2.1;
        // Two waves that never line up look like a flame; the sun only breathes.
        let speed = if index == 0 { 0.35 } else { 2.3 };
        let wave = (self.time * speed + phase).sin() * 0.6
            + (self.time * speed * 2.7 + phase * 1.7).sin() * 0.4;
        let half = size * height / 2.0;
        quads.sprite(
            LIGHT,
            opacity * (1.0 + wave * flicker),
            (place.x + u * place.width, place.y + v * place.height),
            (half, half),
            0.0,
        );
    }

    /// The sun on the ripples of the lake.
    fn sparks(&self, quads: &mut Quads<'_>, place: Place, height: f32) {
        for i in 0..SPARKS {
            // Each spark lives for one beat and then shows up somewhere else on the path of light.
            let clock = self.time * (0.55 + 0.05 * (i % 5) as f32) + i as f32 * 0.618;
            let (beat, part) = (clock.floor(), clock.fract());
            let row = noise(i as u32, beat as u32);
            let v = 0.69 + 0.28 * row;
            let u = 0.285 - 0.05 * row
                + (noise(beat as u32, i as u32 + 77) - 0.5) * (0.06 + 0.17 * row);
            let half = height * (0.006 + 0.010 * row);
            quads.sprite(
                LIGHT,
                0.75 * (part * std::f32::consts::PI).sin().powi(2),
                (place.x + u * place.width, place.y + v * place.height),
                (half * 2.2, half * 0.55),
                0.0,
            );
        }
    }

    fn fireflies(&self, quads: &mut Quads<'_>, width: f32, height: f32) {
        for i in 0..FIREFLIES {
            let (seed, t) = (i as u32, self.time);
            let phase = noise(seed, 5) * 6.0;
            let home = (noise(seed, 1), 0.55 + 0.33 * noise(seed, 2));
            let x =
                home.0 + 0.05 * (t * 0.21 + phase).sin() + 0.02 * (t * 0.53 + phase * 2.0).sin();
            let y = home.1 + 0.035 * (t * 0.27 + phase * 1.3).cos();
            let glow = ((t * 0.9 + phase * 3.0).sin() * 0.5 + 0.5).powi(2);
            let half = height * (0.008 + 0.006 * noise(seed, 3));
            quads.sprite(
                LIGHT,
                0.15 + 0.6 * glow,
                (x * width, y * height),
                (half, half),
                0.0,
            );
        }
    }

    /// A new leaf, just outside the screen on the side the wind comes from or above.
    fn leaf(&mut self, index: usize) -> Leaf {
        let size = index as f32 / (LEAVES - 1) as f32;
        Leaf {
            x: self.next() * 1.25 - 0.25,
            y: -0.06,
            size: 0.010 + 0.016 * size * size,
            turn: self.next() * std::f32::consts::TAU,
            spin: (self.next() - 0.5) * 1.6,
            flip: 0.8 + self.next() * 1.1,
            phase: self.next() * std::f32::consts::TAU,
            kind: index % LIGHT,
        }
    }

    fn fall(&mut self, seconds: f32, aspect: f32) {
        let wind = 0.022 + 0.014 * (self.time * 0.17).sin();
        for i in 0..LEAVES {
            let mut leaf = self.leaves[i];
            let near = leaf.size / 0.026;
            let sway = (self.time * leaf.flip + leaf.phase).sin();
            leaf.x += seconds * (wind + 0.030 * sway) * (0.5 + near) / aspect * ASPECT;
            leaf.y += seconds * (0.030 + 0.045 * near) * (1.0 - 0.35 * sway * sway);
            leaf.turn += seconds * leaf.spin * (0.6 + 0.4 * sway);
            self.leaves[i] = if leaf.y > 1.06 || leaf.x > 1.06 {
                self.leaf(i)
            } else {
                leaf
            };
        }
    }

    fn draw_leaves(&self, quads: &mut Quads<'_>, width: f32, height: f32, near: bool) {
        for leaf in &self.leaves {
            if (leaf.size > 0.017) != near {
                continue;
            }
            // Turning over shows a leaf thinner, but never as a line.
            let open = 0.45 + 0.55 * (self.time * leaf.flip * 1.3 + leaf.phase).cos().abs();
            let half = leaf.size * height;
            // The logo and the name of the client are in the middle, and leaves next to a leaf would confuse.
            let away = ((leaf.x - 0.5) / 0.17).powi(2) + ((leaf.y - 0.42) / 0.24).powi(2);
            let strength = if near { 0.95 } else { 0.8 };
            let opacity = strength * (away - 0.8).clamp(0.0, 1.0);
            quads.sprite(
                leaf.kind,
                opacity,
                (leaf.x * width, leaf.y * height),
                (half, half * open),
                leaf.turn,
            );
        }
    }

    fn next(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1 << 24) as f32
    }
}

/// The part of a layer that is on the screen.
fn layer(quads: &mut Quads<'_>, picture: f32, place: Place, width: f32, height: f32) {
    let (u0, v0) = (-place.x / place.width, -place.y / place.height);
    let (u1, v1) = (u0 + width / place.width, v0 + height / place.height);
    quads.put(
        picture,
        1.0,
        [0.0, 0.0, 0.0, height, width, height, width, 0.0],
        [u0, v0, u1, v1],
    );
}

fn noise(x: u32, y: u32) -> f32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

struct Quads<'a> {
    out: &'a mut [f32],
    count: usize,
}

impl Quads<'_> {
    fn put(&mut self, picture: f32, opacity: f32, corners: [f32; 8], area: [f32; 4]) {
        let quad = &mut self.out[self.count * QUAD..][..QUAD];
        quad[0] = picture;
        quad[1] = opacity.clamp(0.0, 1.0);
        quad[2..10].copy_from_slice(&corners);
        quad[10..].copy_from_slice(&area);
        self.count += 1;
    }

    fn sprite(
        &mut self,
        cell: usize,
        opacity: f32,
        middle: (f32, f32),
        half: (f32, f32),
        turn: f32,
    ) {
        let (sin, cos) = turn.sin_cos();
        let corner = |x: f32, y: f32| (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos);
        let (a, b) = (corner(-half.0, -half.1), corner(-half.0, half.1));
        let (c, d) = (corner(half.0, half.1), corner(half.0, -half.1));
        let u = cell as f32 / CELLS;
        self.put(
            SPRITES,
            opacity,
            [a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1],
            [u, 0.0, u + 1.0 / CELLS, 1.0],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 5] = [
        (320.0, 240.0),
        (640.0, 360.0),
        (854.0, 480.0),
        (1720.0, 360.0),
        (200.0, 900.0),
    ];

    #[test]
    fn layers_cover_every_screen_wherever_the_pointer_is() {
        let mut out = [0.0; MAX_QUADS * QUAD];
        for (width, height) in SCREENS {
            let mut scenery = Scenery::default();
            for step in 0..4000 {
                let corner = (step / 400) % 4;
                let pointer = ((corner % 2) as f32 * width, (corner / 2) as f32 * height);
                let count = scenery.frame(width, height, 0.05, pointer, &mut out);
                assert_eq!(count, MAX_QUADS);
                for quad in out.chunks(QUAD).filter(|quad| quad[0] < SPRITES) {
                    assert!(
                        quad[10..].iter().all(|part| (0.0..=1.0).contains(part)),
                        "{width}x{height}: {quad:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn layers_are_drawn_from_far_to_near_with_leaves_on_top() {
        let mut out = [0.0; MAX_QUADS * QUAD];
        Scenery::default().frame(640.0, 360.0, 0.016, (0.0, 0.0), &mut out);
        let pictures: Vec<f32> = out.chunks(QUAD).map(|quad| quad[0]).collect();
        assert_eq!(pictures[0], FAR);
        assert_eq!(
            pictures
                .iter()
                .filter(|picture| **picture == SPRITES)
                .count(),
            MAX_QUADS - 3
        );
        assert!(
            pictures.iter().position(|p| *p == MIDDLE) < pictures.iter().position(|p| *p == NEAR)
        );
        assert_eq!(*pictures.last().unwrap(), SPRITES);
    }

    #[test]
    fn an_hour_of_frames_stays_finite_and_near_the_screen() {
        let mut out = [0.0; MAX_QUADS * QUAD];
        let mut scenery = Scenery::default();
        for _ in 0..36_000 {
            scenery.frame(640.0, 360.0, 0.1, (f32::NAN, 1e9), &mut out);
            for quad in out.chunks(QUAD) {
                assert!(
                    quad.iter()
                        .all(|value| value.is_finite() && value.abs() < 1600.0),
                    "{quad:?}"
                );
                assert!((0.0..=1.0).contains(&quad[1]));
            }
        }
    }

    #[test]
    fn nothing_is_written_without_a_screen_or_room() {
        let mut out = [0.0; MAX_QUADS * QUAD];
        let mut scenery = Scenery::default();
        assert_eq!(scenery.frame(0.0, 360.0, 0.1, (0.0, 0.0), &mut out), 0);
        assert_eq!(scenery.frame(640.0, f32::NAN, 0.1, (0.0, 0.0), &mut out), 0);
        assert_eq!(
            scenery.frame(640.0, 360.0, 0.1, (0.0, 0.0), &mut out[..100]),
            0
        );
    }

    #[test]
    fn a_long_pause_does_not_throw_the_leaves() {
        let mut out = [0.0; MAX_QUADS * QUAD];
        let mut scenery = Scenery::default();
        scenery.frame(640.0, 360.0, 0.016, (320.0, 180.0), &mut out);
        let before = scenery.leaves.map(|leaf| leaf.y);
        scenery.frame(640.0, 360.0, 3600.0, (320.0, 180.0), &mut out);
        for (leaf, y) in scenery.leaves.iter().zip(before) {
            assert!(leaf.y - y < 0.02);
        }
    }
}
