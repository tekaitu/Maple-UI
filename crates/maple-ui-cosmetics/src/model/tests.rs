use super::*;
use crate::load;
use serde_json::json;

fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![shade; (width * height) as usize])
        .unwrap();
    writer.finish().unwrap();
    file
}

fn texture(width: u32, height: u32, shade: u8) -> Value {
    json!({
        "source": format!("data:image/png;base64,{}", STANDARD.encode(png(width, height, shade))),
        "uv_width": width, "uv_height": height,
    })
}

/// A cube whose north side alone shows the whole picture.
fn plate(id: &str, from: Point, to: Point) -> Value {
    json!({"uuid": id, "type": "cube", "from": from, "to": to, "faces": {"north": {"uv": [0, 0, 16, 16]}}})
}

fn model(elements: Value, outliner: Value) -> Value {
    json!({
        "meta": {"format_version": "4.10", "model_format": "free"},
        "resolution": {"width": 16, "height": 16},
        "elements": elements, "outliner": outliner, "textures": [texture(16, 16, 9)],
    })
}

fn read(model: &Value, kind: &str) -> Cosmetic {
    load(Some(model.to_string().as_bytes()), None, kind).unwrap()
}

/// Corners are counted here from the upper left, the way a clock turns.
fn start(corner: usize) -> usize {
    (corner / 4 * 4 + ORDER[corner % 4]) * CORNER
}

/// The place of a corner in pixels.
fn place(part: &Part, corner: usize) -> Point {
    [0, 1, 2].map(|axis| (part.corners[start(corner) + axis] * 16.0 * 1000.0).round() / 1000.0)
}

fn picture_place(part: &Part, corner: usize) -> [f32; 2] {
    [
        part.corners[start(corner) + 3],
        part.corners[start(corner) + 4],
    ]
}

#[test]
fn nothing_is_mirrored() {
    // East is to the right of someone who looks north, and the game counts to the left.
    let cosmetic = read(
        &model(
            json!([plate("a", [1., 25., -5.], [3., 28., -4.])]),
            json!([]),
        ),
        "hats",
    );
    let part = &cosmetic.parts[0];
    assert_eq!(part.bone, Bone::Head);
    assert_eq!(part.corners.len(), 4 * CORNER);
    // Someone in front of the player sees the player's right on their left.
    assert_eq!(place(part, 0), [-3., -4., -5.]);
    assert_eq!(picture_place(part, 0), [0., 0.]);
    assert_eq!(place(part, 1), [-1., -4., -5.]);
    assert_eq!(picture_place(part, 1), [1., 0.]);
    assert_eq!(place(part, 2), [-1., -1., -5.]);
    assert_eq!(picture_place(part, 2), [1., 1.]);
    assert_eq!(part.corners[5..8], [0., 0., -1.]);
}

#[test]
fn every_side_faces_outwards_and_is_seen_the_right_way_around() {
    let cube = json!([{"uuid": "a", "from": [-2, 24, -3], "to": [2, 30, 3], "box_uv": true}]);
    let part = &read(&model(cube, json!([])), "hats").parts[0];
    assert_eq!(part.corners.len(), 6 * 4 * CORNER);
    for (side, name) in SIDES.iter().enumerate() {
        let corner = |index: usize| {
            let start = (side * 4 + index) * CORNER;
            [0, 1, 2].map(|axis| part.corners[start + axis])
        };
        let [a, b, c] = [0, 1, 2].map(corner);
        let [ab, bc] = [(a, b), (b, c)].map(|(p, q)| [0, 1, 2].map(|axis| q[axis] - p[axis]));
        // The game's axes are turned, not mirrored, so to the left times down points at the viewer.
        let front = [
            ab[1] * bc[2] - ab[2] * bc[1],
            ab[2] * bc[0] - ab[0] * bc[2],
            ab[0] * bc[1] - ab[1] * bc[0],
        ];
        let first = side * 4 * CORNER;
        let normal = &part.corners[first + 5..first + 8];
        let length = front.iter().map(|it| it * it).sum::<f32>().sqrt();
        for axis in 0..3 {
            assert_eq!(front[axis] / length, normal[axis], "{name}");
        }
    }
}

#[test]
fn turns_follow_the_right_hand_around_x_then_y_then_z() {
    let turned = Placement::NONE.turned([0.0; 3], [90., 0., 90.]);
    let near = |a: Point, b: Point| (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-5);
    // Up goes to the back first, which the turn around z leaves alone. The right goes up.
    assert!(near(turned.point([0., 1., 0.]), [0., 0., 1.]));
    assert!(near(turned.point([1., 0., 0.]), [0., 1., 0.]));
    // Around its own origin, inside something that is turned as well.
    let inner = Placement::NONE
        .turned([1., 0., 0.], [0., 0., 90.])
        .turned([2., 0., 0.], [0., 0., 90.]);
    assert!(near(inner.point([2., 0., 0.]), [1., 1., 0.]));
    assert!(near(inner.point([3., 0., 0.]), [0., 1., 0.]));
}

#[test]
fn names_of_groups_choose_the_part_of_the_body() {
    let bone = |name| Place::of_name(name, [0.0; 3]).map(|it| (it.bone, it.motion));
    let still = |bone| Some((bone, Motion::Still));
    for name in ["right_arm", "RightArm", "rightarm", "arm_r", "Right Arm 2"] {
        assert_eq!(bone(name), still(Bone::RightArm), "{name}");
    }
    assert_eq!(bone("left_boot"), still(Bone::LeftLeg));
    assert_eq!(bone("leftWing2"), Some((Bone::Body, Motion::LeftWing)));
    assert_eq!(bone("headband"), still(Bone::Head));
    assert_eq!(bone("Cape"), Some((Bone::Body, Motion::Cape)));
    assert_eq!(bone("backpack"), still(Bone::Body));
    // Names that only contain another one.
    for name in [
        "leather_armor",
        "metal_armor",
        "carpet",
        "landscape",
        "chat",
        "root",
        "",
    ] {
        assert_eq!(bone(name), None, "{name}");
    }
}

#[test]
fn a_named_group_inside_another_goes_to_its_own_part() {
    let cosmetic = read(
        &model(
            json!([
                plate("band", [-4., 28., -5.], [4., 30., -4.]),
                plate("ring", [4., 14., -3.], [8., 15., -2.]),
                plate("tip", [9., 18., 3.], [12., 20., 3.]),
            ]),
            json!([{"name": "body", "origin": [0, 24, 0], "children": [
                {"name": "head", "origin": [0, 24, 0], "children": ["band"]},
                {"name": "right_arm", "origin": [5, 22, 0], "children": ["ring"]},
                {"name": "right_wing", "origin": [1, 20, 2], "children": [{"name": "back_tip", "children": ["tip"]}]},
            ]}]),
        ),
        "wings",
    );
    let part = |index: usize| &cosmetic.parts[index];
    assert_eq!((part(0).bone, part(0).motion), (Bone::Head, Motion::Still));
    assert_eq!(part(1).bone, Bone::RightArm);
    // The arm turns at -5, 2 and the ring lies 9 below it.
    assert_eq!(place(part(1), 0), [-3., 7., -3.]);
    assert_eq!(
        (part(2).bone, part(2).motion),
        (Bone::Body, Motion::RightWing)
    );
    assert_eq!(part(2).hinge.map(|it| it * 16.0), [-1., 4., 2.]);
}

#[test]
fn version_5_keeps_the_groups_apart() {
    let elements = json!([plate("a", [4., 14., -3.], [8., 15., -2.])]);
    let old = model(
        elements.clone(),
        json!([{"uuid": "g", "name": "right_arm", "origin": [5, 22, 0], "rotation": [10, 20, 30], "children": ["a"]}]),
    );
    let mut new = model(
        elements,
        json!([{"uuid": "g", "isOpen": true, "children": ["a"]}]),
    );
    new["groups"] =
        json!([{"uuid": "g", "name": "right_arm", "origin": [5, 22, 0], "rotation": [10, 20, 30]}]);
    assert_eq!(read(&old, "body"), read(&new, "body"));
    assert_eq!(read(&new, "body").parts[0].bone, Bone::RightArm);
}

#[test]
fn hidden_things_and_switched_off_sides_are_left_out() {
    let mut hidden = plate("a", [0., 0., 0.], [1., 1., 1.]);
    hidden["visibility"] = json!(false);
    let mut off = plate("b", [0., 0., 0.], [1., 1., 1.]);
    off["faces"]["south"] = json!({"uv": [0, 0, 1, 1], "texture": null});
    let part = &read(&model(json!([hidden, off]), json!(["a", "b"])), "body").parts[0];
    assert_eq!(part.corners.len(), 4 * CORNER);
    let group = json!([{"name": "x", "visibility": false, "children": ["b"]}]);
    let nothing = model(json!([plate("b", [0.; 3], [1.; 3])]), group);
    assert!(load(Some(nothing.to_string().as_bytes()), None, "body").is_err());
}

#[test]
fn both_sides_of_a_flat_piece_have_their_own_place() {
    let mut flat = plate("a", [0., 0., 2.], [4., 4., 2.]);
    flat["faces"]["south"] = json!({"uv": [16, 0, 0, 16]});
    // This side has no area.
    flat["faces"]["up"] = json!({"uv": [0, 0, 1, 1]});
    let part = &read(&model(json!([flat]), json!([])), "body").parts[0];
    assert_eq!(part.corners.len(), 2 * 4 * CORNER);
    assert!(place(part, 0)[2] < 2.0 && place(part, 4)[2] > 2.0);
}

#[test]
fn turned_and_mirrored_pictures() {
    let mut turned = plate("a", [0., 0., 0.], [4., 4., 4.]);
    turned["faces"]["north"]["rotation"] = json!(90);
    let part = &read(&model(json!([turned]), json!([])), "body").parts[0];
    // The lower left of the picture comes to the upper left.
    assert_eq!(
        [0, 1, 2, 3].map(|it| picture_place(part, it)),
        [[0., 1.], [0., 0.], [1., 0.], [1., 1.]]
    );

    let unfolded = |mirrored: bool| {
        let cube = json!([{"uuid": "a", "from": [0, 0, 0], "to": [4, 6, 2], "box_uv": true, "uv_offset": [0, 0], "mirror_uv": mirrored}]);
        read(&model(cube, json!([])), "body").parts.remove(0)
    };
    let (plain, mirrored) = (unfolded(false), unfolded(true));
    let u = |part: &Part, side: usize| {
        [0, 1].map(|corner| picture_place(part, side * 4 + corner)[0] * 16.0)
    };
    assert_eq!(
        [u(&plain, NORTH), u(&plain, EAST), u(&plain, WEST)],
        [[2., 6.], [0., 2.], [6., 8.]]
    );
    assert_eq!(
        [u(&mirrored, NORTH), u(&mirrored, EAST), u(&mirrored, WEST)],
        [[6., 2.], [8., 6.], [2., 0.]]
    );
}

#[test]
fn several_pictures_become_one() {
    let mut elements = [plate("a", [0.; 3], [1.; 3]), plate("b", [0.; 3], [1.; 3])];
    elements[1]["faces"]["north"] = json!({"uv": [0, 0, 32, 32], "texture": 2});
    let mut model = model(json!(elements), json!([]));
    // The second one is not used, and not stored in the file either.
    model["textures"] =
        json!([texture(16, 16, 1), {"source": "C:/picture.png"}, texture(32, 32, 2)]);
    let cosmetic = read(&model, "body");
    assert_eq!((cosmetic.picture.width, cosmetic.picture.height), (48, 32));
    let part = &cosmetic.parts[0];
    assert_eq!(picture_place(part, 2), [16. / 48., 0.5]);
    assert_eq!(
        [picture_place(part, 4), picture_place(part, 6)],
        [[16. / 48., 0.], [1., 1.]]
    );

    // A picture beside the model takes the place of all of them.
    let external = load(
        Some(model.to_string().as_bytes()),
        Some(&png(64, 64, 3)),
        "body",
    )
    .unwrap();
    assert_eq!(external.picture.width, 64);
    assert_eq!(picture_place(&external.parts[0], 6), [1., 1.]);
}

#[test]
fn a_cape_hangs_like_the_one_of_the_game() {
    let cosmetic = load(None, Some(&png(64, 32, 1)), "cape").unwrap();
    let part = &cosmetic.parts[0];
    assert_eq!((part.bone, part.motion), (Bone::Body, Motion::Cape));
    assert_eq!(part.corners.len(), 6 * 4 * CORNER);
    // From behind, the player's left is on the left and the picture starts there.
    let outside = SOUTH * 4;
    assert_eq!(place(part, outside), [5., 0., 3.]);
    assert_eq!(picture_place(part, outside), [1. / 64., 1. / 32.]);
    assert!(load(None, None, "cape").is_err());
}

#[test]
fn mesh_faces_are_triangulated_for_the_game_quad_renderer() {
    let mesh = json!({
        "uuid": "mesh",
        "type": "mesh",
        "origin": [1, 2, 3],
        "vertices": {"a": [0, 0, 0], "b": [4, 0, 0], "c": [0, 4, 0]},
        "meshFaces": {"face": {
            "vertices": ["a", "b", "c"],
            "uv": {"a": [0, 0], "b": [16, 0], "c": [0, 16]},
            "texture": "skin-texture",
        }},
    });
    let mut file = model(json!([mesh]), json!(["mesh"]));
    file["textures"][0]["uuid"] = json!("skin-texture");
    let part = &read(&file, "other").parts[0];
    assert_eq!(part.corners.len(), 4 * CORNER);
    let mesh_uv = |corner: usize| {
        let at = corner * CORNER;
        [part.corners[at + 3], part.corners[at + 4]]
    };
    assert_eq!(mesh_uv(0), [0., 0.]);
    assert_eq!(mesh_uv(1), [1., 0.]);
    assert_eq!(mesh_uv(2), [0., 1.]);
    assert_eq!(place(part, 2), place(part, 3));
    assert_eq!(part.corners[5..8], [0., 0., 1.]);
}

#[test]
fn mesh_quad_order_and_concave_triangulation_keep_the_full_area() {
    let square = [[0., 0., 0.], [4., 0., 0.], [4., 4., 0.], [0., 4., 0.]];
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let order = [a, b, c, d];
                    if order.iter().copied().collect::<HashSet<_>>().len() != 4 {
                        continue;
                    }
                    let mut corners: Vec<(Point, usize)> =
                        order.iter().map(|index| (square[*index], *index)).collect();
                    order_quad(&mut corners);
                    let points: Vec<Point> = corners.iter().map(|(point, _)| *point).collect();
                    let triangles = triangulate_polygon(&points).unwrap();
                    let area = triangles
                        .iter()
                        .map(|triangle| {
                            cross2(
                                project(points[triangle[0]], 2),
                                project(points[triangle[1]], 2),
                                project(points[triangle[2]], 2),
                            )
                            .abs()
                                * 0.5
                        })
                        .sum::<f32>();
                    assert!((area - 16.0).abs() < 1e-4, "quad order {order:?}");
                }
            }
        }
    }

    let concave = [
        [0., 0., 0.],
        [4., 0., 0.],
        [4., 4., 0.],
        [2., 2., 0.],
        [0., 4., 0.],
    ];
    let triangles = triangulate_polygon(&concave).unwrap();
    assert_eq!(triangles.len(), 3);
    let area = triangles
        .iter()
        .map(|triangle| {
            cross2(
                project(concave[triangle[0]], 2),
                project(concave[triangle[1]], 2),
                project(concave[triangle[2]], 2),
            )
            .abs()
                * 0.5
        })
        .sum::<f32>();
    assert!((area - 12.0).abs() < 1e-4);

    let collinear = [
        [0., 0., 0.],
        [2., 0., 0.],
        [4., 0., 0.],
        [4., 4., 0.],
        [0., 4., 0.],
    ];
    let triangles = triangulate_polygon(&collinear).unwrap();
    assert_eq!(triangles.len(), 2);
}

#[test]
fn malformed_mesh_polygons_and_excessive_geometry_are_refused() {
    let crossing = [
        [0., 0., 0.],
        [4., 4., 0.],
        [0., 4., 0.],
        [4., 0., 0.],
        [2., -1., 0.],
    ];
    assert!(triangulate_polygon(&crossing)
        .unwrap_err()
        .contains("self-intersects"));
    let warped = [[0., 0., 0.], [4., 0., 0.], [4., 4., 0.5], [0., 4., 0.]];
    assert!(triangulate_polygon(&warped)
        .unwrap_err()
        .contains("not planar"));

    let missing = json!({
        "uuid": "mesh",
        "type": "mesh",
        "vertices": {"a": [0, 0, 0], "b": [4, 0, 0], "c": [0, 4, 0]},
        "faces": {"face": {"vertices": ["a", "b", "missing"]}},
    });
    let missing = model(json!([missing]), json!([])).to_string();
    assert!(load(Some(missing.as_bytes()), None, "other")
        .unwrap_err()
        .contains("missing vertex"));

    let ids: Vec<String> = (0..32).map(|index| format!("v{index}")).collect();
    let mut vertices = Map::new();
    for (index, id) in ids.iter().enumerate() {
        let angle = std::f32::consts::TAU * index as f32 / ids.len() as f32;
        vertices.insert(
            id.clone(),
            json!([4.0 * angle.cos(), 4.0 * angle.sin(), 0.0]),
        );
    }
    let mut faces = Map::new();
    for index in 0..32 {
        faces.insert(format!("f{index}"), json!({"vertices": ids}));
    }
    let elements: Vec<Value> = (0..35)
        .map(|index| json!({"uuid": format!("mesh-{index}"), "type": "mesh", "vertices": vertices, "faces": faces}))
        .collect();
    assert!(load(
        Some(model(json!(elements), json!([])).to_string().as_bytes()),
        None,
        "other"
    )
    .unwrap_err()
    .contains("too much mesh geometry"));
}

#[test]
fn damaged_and_oversized_models_are_refused() {
    let fails = |file: &[u8]| load(Some(file), None, "hats").unwrap_err();
    fails(b"");
    fails(b"[]");
    fails(b"{}");
    fails("[".repeat(100_000).as_bytes());
    let cube = plate("a", [0.; 3], [1.; 3]);
    let good = model(json!([cube.clone()]), json!(["a"])).to_string();
    for length in 0..good.len() {
        fails(&good.as_bytes()[..length]);
    }
    fails(
        model(json!(vec![cube.clone(); MAX_ELEMENTS + 1]), json!([]))
            .to_string()
            .as_bytes(),
    );
    fails(
        model(
            json!([cube.clone()]),
            json!(vec![json!({"children": []}); MAX_GROUPS + 1]),
        )
        .to_string()
        .as_bytes(),
    );
    let mut deep = json!(["a"]);
    for _ in 0..30 {
        deep = json!([{"children": deep}]);
    }
    fails(model(json!([cube]), deep).to_string().as_bytes());
    assert!(fails(
        model(json!([{"type": "mesh"}]), json!([]))
            .to_string()
            .as_bytes()
    )
    .contains("mesh"));
}

#[test]
fn strange_values_do_no_harm() {
    let odd = json!([
        {"uuid": 5, "from": "x", "to": [1e300, null, "7"], "faces": {"north": {"uv": [0, 0, "8", 8], "rotation": 1e30, "texture": 999}, "up": 3}},
        {"uuid": "a", "from": [0, 0, 0], "to": [1, 1, 1], "rotation": [1e30, 0, 0], "faces": {"north": {"uv": [0, 0, 1e38, 8], "rotation": -90}}},
    ]);
    let outliner = json!(["a", "a", "missing", 5, {"name": 7, "origin": {}, "children": "a"}]);
    let cosmetic = read(&model(odd, outliner), "");
    assert!(cosmetic
        .parts
        .iter()
        .flat_map(|part| &part.corners)
        .all(|it| it.is_finite()));
}
