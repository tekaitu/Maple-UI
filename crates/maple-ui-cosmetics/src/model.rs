//! Reads Blockbench project files, from version 4 and 5 of the program.

use crate::{Bone, Cosmetic, Motion, Part, Picture, CORNER};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_ELEMENTS: usize = 512;
const MAX_MESH_VERTICES: usize = 2_048;
const MAX_MESH_FACES: usize = 2_048;
const MAX_MESH_FACE_VERTICES: usize = 32;
const MAX_TOTAL_MESH_VERTICES: usize = 65_536;
const MAX_TOTAL_MESH_FACES: usize = 16_384;
const MAX_TOTAL_MESH_TRIANGLES: usize = 32_768;
const MAX_GROUPS: usize = 128;
const MAX_DEPTH: usize = 24;
const MAX_PICTURES: usize = 16;
const MAX_PLACE: f32 = 256.0;
const MAX_INFLATE: f32 = 16.0;
/// How far the two sides of a flat piece are moved apart, in pixels. In the same place they would flicker.
const FLAT: f32 = 0.02;

type Point = [f32; 3];
type Object = Map<String, Value>;

/// The sides of a cube, with Blockbench's names for them.
const NORTH: usize = 0;
const EAST: usize = 1;
const SOUTH: usize = 2;
const WEST: usize = 3;
const UP: usize = 4;
const DOWN: usize = 5;
const SIDES: [&str; 6] = ["north", "east", "south", "west", "up", "down"];
const DIRECTIONS: [Point; 6] = [
    [0.0, 0.0, -1.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
];
/// The corners of each side as someone in front of it sees them: upper left, upper right, lower right, lower left. For each axis,
/// 1 is the end of the cube and 0 its start.
const CORNERS: [[[usize; 3]; 4]; 6] = [
    [[1, 1, 0], [0, 1, 0], [0, 0, 0], [1, 0, 0]],
    [[1, 1, 1], [1, 1, 0], [1, 0, 0], [1, 0, 1]],
    [[0, 1, 1], [1, 1, 1], [1, 0, 1], [0, 0, 1]],
    [[0, 1, 0], [0, 1, 1], [0, 0, 1], [0, 0, 0]],
    [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]],
    [[0, 0, 1], [1, 0, 1], [1, 0, 0], [0, 0, 0]],
];

/// The order that the game expects them in. It lights the back of a side otherwise.
const ORDER: [usize; 4] = [1, 0, 3, 2];

/// A turn and a move, in Blockbench's axes: x to the player's right, y up, z to the back.
#[derive(Clone, Copy)]
struct Placement {
    turn: [Point; 3],
    offset: Point,
}

impl Placement {
    const NONE: Self = Self {
        turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        offset: [0.0; 3],
    };

    fn direction(&self, p: Point) -> Point {
        self.turn
            .map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2])
    }

    fn point(&self, p: Point) -> Point {
        let turned = self.direction(p);
        [0, 1, 2].map(|axis| turned[axis] + self.offset[axis])
    }

    /// Turns around `origin` first: x, then y, then z.
    fn turned(&self, origin: Point, degrees: Point) -> Self {
        if degrees == [0.0; 3] {
            return *self;
        }
        let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|angle| angle.to_radians().sin_cos());
        let turn = [
            [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
            [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
            [-sy, cy * sx, cy * cx],
        ];
        let around = Self {
            turn,
            offset: [0.0; 3],
        }
        .direction(origin);
        let columns = [0, 1, 2]
            .map(|column| self.direction([turn[0][column], turn[1][column], turn[2][column]]));
        Self {
            turn: [0, 1, 2].map(|row| [columns[0][row], columns[1][row], columns[2][row]]),
            offset: self.point([0, 1, 2].map(|axis| origin[axis] - around[axis])),
        }
    }
}

/// A place in the axes of the game's player model, in pixels from the neck.
fn game([x, y, z]: Point) -> Point {
    [-x, 24.0 - y, z]
}

/// Where the game turns a part of the body, in the same measure.
fn pivot(bone: Bone) -> Point {
    match bone {
        Bone::Head | Bone::Body => [0.0; 3],
        Bone::RightArm => [-5.0, 2.0, 0.0],
        Bone::LeftArm => [5.0, 2.0, 0.0],
        Bone::RightLeg => [-1.9, 12.0, 0.0],
        Bone::LeftLeg => [1.9, 12.0, 0.0],
    }
}

/// Where things in a group belong, and how they move.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    bone: Bone,
    motion: Motion,
    /// In the game's axes, in pixels from the neck.
    hinge: Point,
}

impl Place {
    fn on(bone: Bone) -> Self {
        Self {
            bone,
            motion: Motion::Still,
            hinge: [0.0; 3],
        }
    }

    fn cape() -> Self {
        Self {
            bone: Bone::Body,
            motion: Motion::Cape,
            hinge: [0.0, 0.0, 2.0],
        }
    }

    fn pet() -> Self {
        Self {
            motion: Motion::Pet,
            ..Self::on(Bone::Body)
        }
    }

    fn of_kind(kind: &str) -> Self {
        match kind.trim().to_lowercase().as_str() {
            "hat" | "hats" | "head" | "helm" => Self::on(Bone::Head),
            "cape" | "capes" | "cloak" | "cloaks" => Self::cape(),
            "pet" | "pets" | "companion" => Self::pet(),
            _ => Self::on(Bone::Body),
        }
    }

    /// The place that the name of a group asks for. `hinge` is where the group turns.
    fn of_name(name: &str, hinge: Point) -> Option<Self> {
        let words = words(name);
        let any = |names: &[&str]| words.iter().any(|word| names.contains(&word.as_str()));
        let right = any(&["right", "r"]);
        let left = !right && any(&["left", "l"]);
        if right || left {
            let bone = if any(&["arm", "arms", "hand", "sleeve"]) {
                Some((Bone::RightArm, Bone::LeftArm))
            } else if any(&["leg", "legs", "foot", "boot", "shoe"]) {
                Some((Bone::RightLeg, Bone::LeftLeg))
            } else {
                None
            };
            if let Some((on_right, on_left)) = bone {
                return Some(Self::on(if right { on_right } else { on_left }));
            }
        }
        if any(&["cape", "cloak"]) {
            return Some(Self::cape());
        }
        if any(&[
            "hat", "crown", "halo", "helmet", "helm", "glasses", "horn", "horns", "ear", "ears",
            "visor", "mask",
        ]) || words.iter().any(|word| word.starts_with("head"))
        {
            return Some(Self::on(Bone::Head));
        }
        if any(&["pet", "companion", "shoulder"]) {
            return Some(Self::pet());
        }
        if any(&["wing", "wings"]) && (right || left) {
            return Some(Self {
                bone: Bone::Body,
                motion: if right {
                    Motion::RightWing
                } else {
                    Motion::LeftWing
                },
                hinge,
            });
        }
        any(&[
            "body", "torso", "chest", "back", "wing", "wings", "tail", "backpack", "waist", "spine",
        ])
        .then(|| Self::on(Bone::Body))
    }
}

/// `leftWing_2` becomes left, wing and 2; `RightArm` and `rightarm` become right and arm.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut before = ' ';
    for letter in name.chars() {
        let new = letter.is_uppercase() && before.is_lowercase()
            || letter.is_numeric() != before.is_numeric();
        if new || !letter.is_alphanumeric() {
            words.push(String::new());
        }
        if letter.is_alphanumeric() {
            if let Some(word) = words.last_mut() {
                word.extend(letter.to_lowercase());
            }
        }
        before = letter;
    }
    words
        .into_iter()
        .flat_map(|word| {
            let side = ["right", "left"]
                .into_iter()
                .find(|side| word.len() > side.len() && word.starts_with(side));
            match side {
                Some(side) => vec![side.to_owned(), word[side.len()..].to_owned()],
                None => vec![word],
            }
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// A rectangle on a picture: the corner that belongs to the side's upper left, then the opposite one.
type Area = [f32; 4];

#[derive(Clone, Copy)]
struct Face {
    area: Area,
    /// Quarter turns of the picture, the way a clock turns.
    turns: usize,
    /// None for the picture that the model uses by default.
    picture: Option<usize>,
}

struct Cube {
    from: Point,
    to: Point,
    origin: Point,
    rotation: Point,
    faces: [Option<Face>; 6],
}

struct Mesh {
    origin: Point,
    rotation: Point,
    vertices: HashMap<String, Point>,
    faces: Vec<MeshFace>,
}

struct MeshFace {
    vertices: Vec<String>,
    uv: HashMap<String, [f32; 2]>,
    picture: Option<usize>,
    triangles: Vec<[usize; 3]>,
}

enum Element {
    Cube(Cube),
    Mesh(Mesh),
}

/// The picture of a model, before several become one.
struct Source {
    /// The size that the areas on it are measured in.
    unit: [f32; 2],
    /// Where it is on the picture of the result, from 0 to 1.
    start: f32,
    scale: [f32; 2],
}

/// Collects the sides of the parts.
struct Shape<'a> {
    sources: &'a [Source],
    default: usize,
    parts: Vec<(Place, Vec<f32>)>,
}

impl Shape<'_> {
    fn add(&mut self, place: Place, placement: &Placement, cube: &Cube) {
        let placement = placement.turned(cube.origin, cube.rotation);
        let part = match self.parts.iter().position(|(it, _)| *it == place) {
            Some(part) => part,
            None => {
                self.parts.push((place, Vec::new()));
                self.parts.len() - 1
            }
        };
        let corners = &mut self.parts[part].1;
        let pivot = pivot(place.bone);
        let empty = [0, 1, 2].map(|axis| (cube.to[axis] - cube.from[axis]).abs() < 1e-4);
        for side in 0..6 {
            let Some(face) = cube.faces[side] else {
                continue;
            };
            let normal = DIRECTIONS[side];
            let across = [0, 1, 2].map(|axis| normal[axis] != 0.0);
            if (0..3).any(|axis| empty[axis] && !across[axis]) {
                continue;
            }
            let apart = if (0..3).any(|axis| empty[axis] && across[axis]) {
                FLAT
            } else {
                0.0
            };
            let Some(source) = self.sources.get(face.picture.unwrap_or(self.default)) else {
                continue;
            };
            let direction = placement.direction(normal);
            for index in ORDER {
                let corner = CORNERS[side][index];
                let local = [0, 1, 2].map(|axis| {
                    let end = if corner[axis] == 1 {
                        cube.to
                    } else {
                        cube.from
                    };
                    end[axis] + normal[axis] * apart
                });
                let point = game(placement.point(local));
                let on_picture = (index + 4 - face.turns) % 4;
                let u = face.area[if matches!(on_picture, 0 | 3) { 0 } else { 2 }] / source.unit[0];
                let v = face.area[if on_picture < 2 { 1 } else { 3 }] / source.unit[1];
                corners.extend([0, 1, 2].map(|axis| (point[axis] - pivot[axis]) / 16.0));
                corners.extend([source.start + u * source.scale[0], v * source.scale[1]]);
                corners.extend([-direction[0], -direction[1], direction[2]]);
            }
        }
    }

    fn add_mesh(&mut self, place: Place, placement: &Placement, mesh: &Mesh) {
        let placement = placement.turned(mesh.origin, mesh.rotation);
        for face in &mesh.faces {
            let Some(source) = self.sources.get(face.picture.unwrap_or(self.default)) else {
                continue;
            };
            let mut vertices: Vec<(Point, [f32; 2])> = face
                .vertices
                .iter()
                .filter_map(|id| {
                    let vertex = *mesh.vertices.get(id)?;
                    let translated = [0, 1, 2].map(|axis| vertex[axis] + mesh.origin[axis]);
                    let point = game(placement.point(translated));
                    let uv = face.uv.get(id).copied().unwrap_or([0.0; 2]);
                    Some((point, uv))
                })
                .collect();
            if vertices.len() < 3 {
                continue;
            }
            if vertices.len() == 4 {
                order_quad(&mut vertices);
            }
            let part = match self.parts.iter().position(|(it, _)| *it == place) {
                Some(part) => part,
                None => {
                    self.parts.push((place, Vec::new()));
                    self.parts.len() - 1
                }
            };
            let corners = &mut self.parts[part].1;
            let pivot = pivot(place.bone);
            for indices in &face.triangles {
                let tri = [
                    vertices[indices[0]],
                    vertices[indices[1]],
                    vertices[indices[2]],
                ];
                let ab = [0, 1, 2].map(|axis| tri[1].0[axis] - tri[0].0[axis]);
                let ac = [0, 1, 2].map(|axis| tri[2].0[axis] - tri[0].0[axis]);
                let normal = cross(ab, ac);
                let length = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
                if length < 1e-6 || !length.is_finite() {
                    continue;
                }
                let normal = normal.map(|n| n / length);
                for (point, uv) in [tri[0], tri[1], tri[2], tri[2]] {
                    corners.extend([0, 1, 2].map(|axis| (point[axis] - pivot[axis]) / 16.0));
                    corners.extend([
                        source.start + uv[0] / source.unit[0] * source.scale[0],
                        uv[1] / source.unit[1] * source.scale[1],
                    ]);
                    corners.extend(normal);
                }
            }
        }
    }

    fn finish(self) -> Vec<Part> {
        self.parts
            .into_iter()
            .filter(|(_, corners)| !corners.is_empty())
            .map(|(place, corners)| {
                debug_assert_eq!(corners.len() % (4 * CORNER), 0);
                let pivot = pivot(place.bone);
                Part {
                    bone: place.bone,
                    motion: place.motion,
                    hinge: [0, 1, 2].map(|axis| (place.hinge[axis] - pivot[axis]) / 16.0),
                    corners,
                }
            })
            .collect()
    }
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Blockbench can write the four corners of a mesh face in a non-perimeter order.
fn order_quad<T: Clone>(vertices: &mut [(Point, T)]) {
    let apart = |from: Point, to: Point, p: Point, q: Point| {
        let line = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let side = |point: Point| cross(line, [0, 1, 2].map(|axis| point[axis] - from[axis]));
        let a = side(p);
        let b = side(q);
        a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0.0
    };
    let points = [vertices[0].0, vertices[1].0, vertices[2].0, vertices[3].0];
    let order = if apart(points[0], points[2], points[1], points[3]) {
        [0, 1, 2, 3]
    } else if apart(points[0], points[1], points[2], points[3]) {
        [0, 2, 1, 3]
    } else {
        [0, 1, 3, 2]
    };
    let original = vertices.to_vec();
    for (at, source) in order.into_iter().enumerate() {
        vertices[at] = original[source].clone();
    }
}

fn cross2(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn project(point: Point, drop_axis: usize) -> [f32; 2] {
    match drop_axis {
        0 => [point[1], point[2]],
        1 => [point[0], point[2]],
        _ => [point[0], point[1]],
    }
}

fn polygon_normal(points: &[Point]) -> Point {
    let mut normal = [0.0; 3];
    for index in 0..points.len() {
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        normal[0] += (current[1] - next[1]) * (current[2] + next[2]);
        normal[1] += (current[2] - next[2]) * (current[0] + next[0]);
        normal[2] += (current[0] - next[0]) * (current[1] + next[1]);
    }
    normal
}

fn on_segment(a: [f32; 2], b: [f32; 2], point: [f32; 2]) -> bool {
    const EPSILON: f32 = 1e-5;
    cross2(a, b, point).abs() <= EPSILON
        && point[0] >= a[0].min(b[0]) - EPSILON
        && point[0] <= a[0].max(b[0]) + EPSILON
        && point[1] >= a[1].min(b[1]) - EPSILON
        && point[1] <= a[1].max(b[1]) + EPSILON
}

fn segments_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    const EPSILON: f32 = 1e-5;
    let ab_c = cross2(a, b, c);
    let ab_d = cross2(a, b, d);
    let cd_a = cross2(c, d, a);
    let cd_b = cross2(c, d, b);
    if (ab_c > EPSILON && ab_d < -EPSILON || ab_c < -EPSILON && ab_d > EPSILON)
        && (cd_a > EPSILON && cd_b < -EPSILON || cd_a < -EPSILON && cd_b > EPSILON)
    {
        return true;
    }
    ab_c.abs() <= EPSILON && on_segment(a, b, c)
        || ab_d.abs() <= EPSILON && on_segment(a, b, d)
        || cd_a.abs() <= EPSILON && on_segment(c, d, a)
        || cd_b.abs() <= EPSILON && on_segment(c, d, b)
}

fn in_triangle(point: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2], orientation: f32) -> bool {
    const EPSILON: f32 = 1e-5;
    orientation * cross2(a, b, point) >= -EPSILON
        && orientation * cross2(b, c, point) >= -EPSILON
        && orientation * cross2(c, a, point) >= -EPSILON
}

/// Ear-clips a planar, cyclic polygon. Triangles and quads are normalized before this call.
fn triangulate_polygon(points: &[Point]) -> Result<Vec<[usize; 3]>, String> {
    const AREA_EPSILON: f32 = 1e-5;
    const PLANAR_EPSILON: f32 = 0.02;
    if !(3..=MAX_MESH_FACE_VERTICES).contains(&points.len()) {
        return Err("a mesh face must have between 3 and 32 vertices".into());
    }

    let normal = polygon_normal(points);
    let normal_length = normal.iter().map(|value| value * value).sum::<f32>().sqrt();
    if normal_length <= AREA_EPSILON || !normal_length.is_finite() {
        return Err("a mesh face is degenerate".into());
    }
    let normal = normal.map(|value| value / normal_length);
    if points.iter().any(|point| {
        let distance = (0..3)
            .map(|axis| (point[axis] - points[0][axis]) * normal[axis])
            .sum::<f32>()
            .abs();
        distance > PLANAR_EPSILON
    }) {
        return Err("a mesh face is not planar".into());
    }

    let drop_axis = (0..3)
        .max_by(|left, right| normal[*left].abs().total_cmp(&normal[*right].abs()))
        .unwrap_or(2);
    let projected: Vec<[f32; 2]> = points
        .iter()
        .copied()
        .map(|point| project(point, drop_axis))
        .collect();
    for index in 0..projected.len() {
        let next = (index + 1) % projected.len();
        if (projected[index][0] - projected[next][0]).abs() <= AREA_EPSILON
            && (projected[index][1] - projected[next][1]).abs() <= AREA_EPSILON
        {
            return Err("a mesh face has duplicate adjacent vertices".into());
        }
    }

    for first in 0..projected.len() {
        let first_next = (first + 1) % projected.len();
        for second in first + 1..projected.len() {
            let second_next = (second + 1) % projected.len();
            if first == second || first_next == second || second_next == first {
                continue;
            }
            if segments_intersect(
                projected[first],
                projected[first_next],
                projected[second],
                projected[second_next],
            ) {
                return Err("a mesh face self-intersects".into());
            }
        }
    }

    let signed_area = (0..projected.len())
        .map(|index| {
            let next = (index + 1) % projected.len();
            projected[index][0] * projected[next][1] - projected[next][0] * projected[index][1]
        })
        .sum::<f32>()
        * 0.5;
    if signed_area.abs() <= AREA_EPSILON {
        return Err("a mesh face has no area".into());
    }
    let orientation = signed_area.signum();
    let mut remaining: Vec<usize> = (0..points.len()).collect();
    loop {
        let collinear = (0..remaining.len()).find(|at| {
            let previous = remaining[(*at + remaining.len() - 1) % remaining.len()];
            let current = remaining[*at];
            let next = remaining[(*at + 1) % remaining.len()];
            cross2(projected[previous], projected[current], projected[next]).abs() <= AREA_EPSILON
        });
        let Some(at) = collinear else { break };
        if remaining.len() <= 3 {
            return Err("a mesh face has a degenerate edge".into());
        }
        let previous = remaining[(at + remaining.len() - 1) % remaining.len()];
        let current = remaining[at];
        let next = remaining[(at + 1) % remaining.len()];
        if !on_segment(projected[previous], projected[next], projected[current]) {
            return Err("a mesh face doubles back on itself".into());
        }
        remaining.remove(at);
    }
    let mut triangles = Vec::with_capacity(points.len() - 2);
    while remaining.len() > 3 {
        let mut clipped = false;
        for at in 0..remaining.len() {
            let previous = remaining[(at + remaining.len() - 1) % remaining.len()];
            let current = remaining[at];
            let next = remaining[(at + 1) % remaining.len()];
            if orientation * cross2(projected[previous], projected[current], projected[next])
                <= AREA_EPSILON
            {
                continue;
            }
            let contains_vertex = remaining.iter().copied().any(|candidate| {
                candidate != previous
                    && candidate != current
                    && candidate != next
                    && in_triangle(
                        projected[candidate],
                        projected[previous],
                        projected[current],
                        projected[next],
                        orientation,
                    )
            });
            if contains_vertex {
                continue;
            }
            triangles.push([previous, current, next]);
            remaining.remove(at);
            clipped = true;
            break;
        }
        if !clipped {
            return Err("a mesh face cannot be triangulated".into());
        }
    }
    let final_triangle = [remaining[0], remaining[1], remaining[2]];
    if orientation
        * cross2(
            projected[final_triangle[0]],
            projected[final_triangle[1]],
            projected[final_triangle[2]],
        )
        <= AREA_EPSILON
    {
        return Err("a mesh face has a degenerate final triangle".into());
    }
    triangles.push(final_triangle);
    Ok(triangles)
}

/// The shape of Minecraft's own cape, for a picture in the same layout at any size.
pub(crate) fn cape() -> Vec<Part> {
    let areas: [Area; 6] = [
        [12.0, 1.0, 22.0, 17.0],
        [11.0, 1.0, 12.0, 17.0],
        [1.0, 1.0, 11.0, 17.0],
        [0.0, 1.0, 1.0, 17.0],
        [1.0, 0.0, 11.0, 1.0],
        [11.0, 1.0, 21.0, 0.0],
    ];
    let cube = Cube {
        from: [-5.0, 8.0, 2.0],
        to: [5.0, 24.0, 3.0],
        origin: [0.0; 3],
        rotation: [0.0; 3],
        faces: areas.map(|area| {
            Some(Face {
                area,
                turns: 0,
                picture: None,
            })
        }),
    };
    let mut shape = Shape {
        sources: &[Source {
            unit: [64.0, 32.0],
            start: 0.0,
            scale: [1.0; 2],
        }],
        default: 0,
        parts: Vec::new(),
    };
    shape.add(Place::cape(), &Placement::NONE, &cube);
    shape.finish()
}

pub(crate) fn read(file: &[u8], external: Option<Picture>, kind: &str) -> Result<Cosmetic, String> {
    if file.len() > MAX_BYTES {
        return Err("the model is larger than 8 MB".into());
    }
    let root: Value =
        serde_json::from_slice(file).map_err(|error| format!("not a Blockbench model: {error}"))?;
    let root = root.as_object().ok_or("not a Blockbench model")?;
    read_root(root, external, kind)
}

/// The compiler validates and parses the same root once, then hands it to this geometry reader.
pub(crate) fn read_root(
    root: &Object,
    external: Option<Picture>,
    kind: &str,
) -> Result<Cosmetic, String> {
    let meta = root.get("meta").and_then(Value::as_object);
    let box_uv = meta.is_some_and(|meta| flag(meta, "box_uv", false));

    let elements = list(root, "elements");
    if elements.len() > MAX_ELEMENTS {
        return Err(format!("the model has {} elements", elements.len()));
    }
    let mut shapes = HashMap::new();
    let mut texture_ids = HashMap::new();
    let mut total_mesh_vertices = 0usize;
    let mut total_mesh_faces = 0usize;
    let mut total_mesh_triangles = 0usize;
    for (index, texture) in list(root, "textures").iter().enumerate() {
        let Some(texture) = texture.as_object() else {
            continue;
        };
        if let Some(id) = texture.get("id") {
            let key = id
                .as_str()
                .map(str::to_owned)
                .or_else(|| id.as_i64().map(|id| id.to_string()));
            if let Some(key) = key {
                texture_ids.insert(key, index);
            }
        }
        if let Some(uuid) = text(texture, "uuid") {
            texture_ids.insert(uuid.to_owned(), index);
        }
    }
    let mut order = Vec::new();
    for element in elements.iter().filter_map(Value::as_object) {
        let id = text(element, "uuid").unwrap_or_default();
        let shape = match text(element, "type").unwrap_or("cube") {
            "cube" => shown(element).then(|| Element::Cube(cube(element, box_uv, &texture_ids))),
            "mesh" if shown(element) => {
                let mesh = mesh(element, &texture_ids)?;
                let mesh_triangles = mesh
                    .faces
                    .iter()
                    .map(|face| face.triangles.len())
                    .sum::<usize>();
                total_mesh_vertices = total_mesh_vertices.saturating_add(mesh.vertices.len());
                total_mesh_faces = total_mesh_faces.saturating_add(mesh.faces.len());
                total_mesh_triangles = total_mesh_triangles.saturating_add(mesh_triangles);
                if total_mesh_vertices > MAX_TOTAL_MESH_VERTICES
                    || total_mesh_faces > MAX_TOTAL_MESH_FACES
                    || total_mesh_triangles > MAX_TOTAL_MESH_TRIANGLES
                {
                    return Err("the model has too much mesh geometry".into());
                }
                Some(Element::Mesh(mesh))
            }
            "mesh" => None,
            // Such as the points that Blockbench fixes other things to.
            _ => None,
        };
        order.push(id);
        shapes.insert(id, shape);
    }

    let used: HashSet<Option<usize>> = shapes
        .values()
        .flatten()
        .flat_map(|shape| match shape {
            Element::Cube(cube) => cube
                .faces
                .iter()
                .flatten()
                .map(|face| face.picture)
                .collect::<Vec<_>>(),
            Element::Mesh(mesh) => mesh
                .faces
                .iter()
                .map(|face| face.picture)
                .collect::<Vec<_>>(),
        })
        .collect();
    let (sources, default, picture) = pictures(root, meta, external, &used)?;

    let mut tree = Tree {
        groups: list(root, "groups")
            .iter()
            .filter_map(Value::as_object)
            .filter_map(|group| Some((text(group, "uuid")?, group)))
            .collect(),
        shapes,
        count: 0,
        shape: Shape {
            sources: &sources,
            default,
            parts: Vec::new(),
        },
    };
    let place = Place::of_kind(kind);
    let inside = Inside {
        place,
        named: false,
        placement: Placement::NONE,
        visible: true,
    };
    tree.nodes(list(root, "outliner"), &inside, 0)?;
    // Whatever the outline leaves out.
    for id in order {
        tree.element(id, &inside);
    }
    let parts = tree.shape.finish();
    if parts.is_empty() {
        return Err("the model shows nothing".into());
    }
    Ok(Cosmetic { parts, picture })
}

/// Walks through the groups. An element is taken out when it has been seen.
struct Tree<'a> {
    /// Since version 5 the outline only refers to the groups.
    groups: HashMap<&'a str, &'a Object>,
    shapes: HashMap<&'a str, Option<Element>>,
    count: usize,
    shape: Shape<'a>,
}

/// What a group passes on to everything in it.
struct Inside {
    place: Place,
    /// Whether the place comes from a name. The kind of the cosmetic only counts where nothing is named.
    named: bool,
    placement: Placement,
    visible: bool,
}

impl<'a> Tree<'a> {
    fn element(&mut self, id: &str, inside: &Inside) {
        if let Some(Some(shape)) = self.shapes.remove(id) {
            if inside.visible {
                match shape {
                    Element::Cube(cube) => self.shape.add(inside.place, &inside.placement, &cube),
                    Element::Mesh(mesh) => {
                        self.shape.add_mesh(inside.place, &inside.placement, &mesh)
                    }
                }
            }
        }
    }

    fn nodes(&mut self, nodes: &'a [Value], inside: &Inside, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("the groups of the model are nested too deep".into());
        }
        for node in nodes {
            match node {
                Value::String(id) => self.element(id, inside),
                Value::Object(node) => {
                    self.count += 1;
                    if self.count > MAX_GROUPS {
                        return Err(format!("the model has more than {MAX_GROUPS} groups"));
                    }
                    let group = text(node, "uuid")
                        .and_then(|id| self.groups.get(id).copied())
                        .unwrap_or(node);
                    let origin = point(group, "origin");
                    let hinge = game(inside.placement.point(origin));
                    let own = text(group, "name")
                        .and_then(|name| Place::of_name(name, hinge))
                        // The tip of a wing moves with the wing.
                        .filter(|own| {
                            !inside.named
                                || own.bone != inside.place.bone
                                || inside.place.motion == Motion::Still
                        });
                    let inner = Inside {
                        place: own.unwrap_or(inside.place),
                        named: inside.named || own.is_some(),
                        placement: inside.placement.turned(origin, point(group, "rotation")),
                        visible: inside.visible && shown(group),
                    };
                    self.nodes(list(node, "children"), &inner, depth + 1)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Reads the pictures that are used and puts them on one. Returns where each one is, the number of the default one, and the result.
fn pictures(
    root: &Object,
    meta: Option<&Object>,
    external: Option<Picture>,
    used: &HashSet<Option<usize>>,
) -> Result<(Vec<Source>, usize, Picture), String> {
    let textures: Vec<&Object> = list(root, "textures")
        .iter()
        .filter_map(Value::as_object)
        .collect();
    if textures.len() > MAX_PICTURES {
        return Err(format!("the model has {} pictures", textures.len()));
    }
    let default = textures
        .iter()
        .position(|texture| flag(texture, "use_as_default", false))
        .unwrap_or(0);
    let size = |object: &Object, width: &str, height: &str| {
        let read =
            |key: &str| number(object.get(key)).filter(|value| (1.0..=16384.0).contains(value));
        Some([read(width)?, read(height)?])
    };
    let common = root
        .get("resolution")
        .and_then(Value::as_object)
        .and_then(|it| size(it, "width", "height"))
        .unwrap_or([64.0; 2]);
    // Generic models have a size for each picture. Elsewhere the one of the project counts.
    let own = meta.and_then(|meta| text(meta, "model_format")) == Some("free");
    let mut sources: Vec<Source> = textures
        .iter()
        .map(|texture| Source {
            unit: own
                .then(|| size(texture, "uv_width", "uv_height"))
                .flatten()
                .unwrap_or(common),
            start: 0.0,
            scale: [1.0; 2],
        })
        .collect();
    if let Some(picture) = external {
        if sources.is_empty() {
            sources.push(Source {
                unit: common,
                start: 0.0,
                scale: [1.0; 2],
            });
        }
        return Ok((sources, default, picture));
    }

    let mut wanted: Vec<usize> = used.iter().map(|it| it.unwrap_or(default)).collect();
    wanted.sort_unstable();
    wanted.dedup();
    wanted.retain(|&index| index < textures.len());
    let mut read = wanted
        .iter()
        .map(|&index| embedded(textures[index]))
        .collect::<Result<Vec<_>, _>>()?;
    if read.len() < 2 {
        let picture = read.pop().ok_or("the model has no picture")?;
        return Ok((sources, default, picture));
    }
    let (joined, starts) = Picture::join(&read.iter().collect::<Vec<_>>())?;
    let [width, height] = [joined.width, joined.height].map(|side| side as f32);
    for ((&index, picture), start) in wanted.iter().zip(&read).zip(starts) {
        sources[index].start = start as f32 / width;
        sources[index].scale = [picture.width as f32 / width, picture.height as f32 / height];
    }
    Ok((sources, default, joined))
}

fn embedded(texture: &Object) -> Result<Picture, String> {
    let data = text(texture, "source")
        .and_then(|source| source.strip_prefix("data:image/png;base64,"))
        .ok_or("a picture is not stored inside the model")?;
    let file = STANDARD
        .decode(data)
        .map_err(|_| "a picture inside the model is damaged")?;
    Picture::read(&file)
}

fn cube(element: &Object, box_uv: bool, texture_ids: &HashMap<String, usize>) -> Cube {
    let (a, b) = (point(element, "from"), point(element, "to"));
    let inflate = number(element.get("inflate"))
        .unwrap_or(0.0)
        .clamp(-MAX_INFLATE, MAX_INFLATE);
    let from = [0, 1, 2].map(|axis| a[axis].min(b[axis]) - inflate);
    let to = [0, 1, 2].map(|axis| a[axis].max(b[axis]) + inflate);
    let sides = element.get("faces").and_then(Value::as_object);
    let faces = match sides {
        Some(sides) if !flag(element, "box_uv", box_uv) => SIDES.map(|side| {
            let side = sides.get(side)?.as_object()?;
            face(side, texture_ids)
        }),
        _ => unfolded(element, a, b, sides, texture_ids),
    };
    Cube {
        from,
        to,
        origin: point(element, "origin"),
        rotation: point(element, "rotation"),
        faces,
    }
}

fn mesh(element: &Object, texture_ids: &HashMap<String, usize>) -> Result<Mesh, String> {
    let raw_vertices = element
        .get("vertices")
        .and_then(Value::as_object)
        .ok_or("a mesh has no vertices")?;
    if raw_vertices.len() > MAX_MESH_VERTICES {
        return Err(format!("a mesh has more than {MAX_MESH_VERTICES} vertices"));
    }
    let mut vertices = HashMap::new();
    for (id, value) in raw_vertices {
        if id.is_empty() || id.len() > 64 {
            return Err("a mesh vertex ID is empty or too long".into());
        }
        let values = value.as_array().ok_or("a mesh vertex is malformed")?;
        if values.len() != 3 {
            return Err("a mesh vertex must contain three coordinates".into());
        }
        let point: Vec<f32> = (0..3)
            .map(|axis| number(values.get(axis)).map(|value| value.clamp(-MAX_PLACE, MAX_PLACE)))
            .collect::<Option<_>>()
            .ok_or("a mesh vertex has an invalid coordinate")?;
        vertices.insert(
            id.clone(),
            point.try_into().expect("three mesh coordinates"),
        );
    }

    let raw_faces = element
        .get("faces")
        .or_else(|| element.get("meshFaces"))
        .and_then(Value::as_object);
    let raw_faces = raw_faces.ok_or("a mesh has no faces")?;
    if raw_faces.len() > MAX_MESH_FACES {
        return Err(format!("a mesh has more than {MAX_MESH_FACES} faces"));
    }
    let mut faces = Vec::new();
    for raw_face in raw_faces.values() {
        let face = raw_face.as_object().ok_or("a mesh face is malformed")?;
        let raw_ids = face
            .get("vertices")
            .and_then(Value::as_array)
            .ok_or("a mesh face has no vertex list")?;
        if !(3..=MAX_MESH_FACE_VERTICES).contains(&raw_ids.len()) {
            return Err(format!(
                "a mesh face must contain between 3 and {MAX_MESH_FACE_VERTICES} vertices"
            ));
        }
        let mut ids = Vec::with_capacity(raw_ids.len());
        let mut unique_ids = HashSet::new();
        for raw_id in raw_ids {
            let id = raw_id
                .as_str()
                .ok_or("a mesh face vertex ID is malformed")?;
            if !vertices.contains_key(id) {
                return Err("a mesh face references a missing vertex".into());
            }
            if !unique_ids.insert(id) {
                return Err("a mesh face repeats a vertex".into());
            }
            ids.push(id.to_owned());
        }

        // Blockbench can write quad vertices in any order; other polygons are expected to be cyclic.
        if ids.len() == 4 {
            let mut ordered: Vec<(Point, String)> = ids
                .iter()
                .map(|id| {
                    (
                        *vertices.get(id).expect("validated mesh vertex"),
                        id.clone(),
                    )
                })
                .collect();
            order_quad(&mut ordered);
            ids = ordered.into_iter().map(|(_, id)| id).collect();
        }
        let points: Vec<Point> = ids
            .iter()
            .map(|id| *vertices.get(id).expect("validated mesh vertex"))
            .collect();
        let triangles = triangulate_polygon(&points)?;

        let Some(picture) = picture_of(face, texture_ids) else {
            continue;
        };
        let mut uv = HashMap::new();
        if let Some(raw_uv) = face.get("uv") {
            let raw_uv = raw_uv
                .as_object()
                .ok_or("a mesh face UV map is malformed")?;
            for id in &ids {
                let Some(value) = raw_uv.get(id) else {
                    continue;
                };
                let values = value
                    .as_array()
                    .ok_or("a mesh face UV coordinate is malformed")?;
                if values.len() != 2 {
                    return Err("a mesh face UV coordinate needs two values".into());
                }
                let pair: Vec<f32> = (0..2)
                    .map(|axis| {
                        number(values.get(axis)).map(|value| value.clamp(-65_536.0, 65_536.0))
                    })
                    .collect::<Option<_>>()
                    .ok_or("a mesh face UV coordinate is invalid")?;
                uv.insert(id.clone(), pair.try_into().expect("two UV coordinates"));
            }
        }
        faces.push(MeshFace {
            vertices: ids,
            uv,
            picture,
            triangles,
        });
    }
    Ok(Mesh {
        origin: point(element, "origin"),
        rotation: point(element, "rotation"),
        vertices,
        faces,
    })
}

fn face(side: &Object, texture_ids: &HashMap<String, usize>) -> Option<Face> {
    let picture = picture_of(side, texture_ids)?;
    let area: Vec<f32> = side
        .get("uv")?
        .as_array()?
        .iter()
        .filter_map(|value| number(Some(value)))
        .collect();
    let turns = number(side.get("rotation")).unwrap_or(0.0) / 90.0;
    Some(Face {
        area: area.try_into().ok()?,
        turns: (turns.round() as i32).rem_euclid(4) as usize,
        picture,
    })
}

/// None when the side is switched off, which Blockbench writes as null. Without a number the side has the default picture.
fn picture_of(side: &Object, texture_ids: &HashMap<String, usize>) -> Option<Option<usize>> {
    match side.get("texture") {
        Some(Value::Null) => None,
        Some(Value::Bool(false)) => None,
        Some(Value::String(key)) => key
            .parse::<usize>()
            .ok()
            .or_else(|| texture_ids.get(key).copied())
            .map(Some),
        Some(value) => Some(value.as_u64().map(|index| index as usize)),
        None => Some(None),
    }
}

/// The areas of a cube whose sides lie next to each other on the picture, as on a player's skin.
fn unfolded(
    element: &Object,
    from: Point,
    to: Point,
    sides: Option<&Object>,
    texture_ids: &HashMap<String, usize>,
) -> [Option<Face>; 6] {
    let [width, height, depth] =
        [0, 1, 2].map(|axis| ((to[axis] - from[axis]).abs() + 1e-4).floor());
    let start = element.get("uv_offset").and_then(Value::as_array);
    let start = |index: usize| number(start.and_then(|start| start.get(index))).unwrap_or(0.0);
    let (u, v) = (start(0), start(1));
    let (front, back) = (u + depth, u + depth + width + depth);
    let row = |left: f32, length: f32| [left, v + depth, left + length, v + depth + height];
    let mut areas: [Area; 6] = [[0.0; 4]; 6];
    areas[EAST] = row(u, depth);
    areas[NORTH] = row(front, width);
    areas[WEST] = row(front + width, depth);
    areas[SOUTH] = row(back, width);
    areas[UP] = [front + width, v + depth, front, v];
    areas[DOWN] = [front + width + width, v, front + width, v + depth];
    if flag(element, "mirror_uv", false) {
        areas.swap(EAST, WEST);
        for area in &mut areas {
            area.swap(0, 2);
        }
    }
    let mut side = 0;
    areas.map(|area| {
        let picture = sides
            .and_then(|sides| sides.get(SIDES[side]))
            .and_then(Value::as_object)
            .map_or(Some(None), |face| picture_of(face, texture_ids));
        side += 1;
        Some(Face {
            area,
            turns: 0,
            picture: picture?,
        })
    })
}

fn list<'a>(object: &'a Object, key: &str) -> &'a [Value] {
    object
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn text<'a>(object: &'a Object, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

fn flag(object: &Object, key: &str, otherwise: bool) -> bool {
    object
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or(otherwise)
}

fn shown(object: &Object) -> bool {
    flag(object, "visibility", true) && flag(object, "export", true)
}

/// Blockbench writes some numbers as text.
fn number(value: Option<&Value>) -> Option<f32> {
    let value = match value? {
        Value::String(text) => text.trim().parse().ok()?,
        value => value.as_f64()?,
    } as f32;
    value.is_finite().then_some(value)
}

fn point(object: &Object, key: &str) -> Point {
    let values = list(object, key);
    [0, 1, 2].map(|axis| {
        number(values.get(axis))
            .unwrap_or(0.0)
            .clamp(-MAX_PLACE, MAX_PLACE)
    })
}

#[cfg(test)]
mod tests;
