//! Validation for the Website-owned Maple cosmetic package envelope.
//!
//! Blockbench is parsed only by the compiler in `compiler`; runtime consumers pass the
//! published package and its content-addressed assets here so attachment and rendering data
//! are validated at the same native boundary as model geometry.

use crate::{compiler::load_runtime_model, Cosmetic};
use serde_json::Value;
use sha2::{Digest, Sha256};

const MAX_PACKAGE_BYTES: usize = 1_000_000;
const MAX_ASSET_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeAttachment {
    pub package_version: String,
    pub cosmetic_id: String,
    pub anchor: String,
    pub pivot: [f32; 3],
    pub position: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub scale: [f32; 3],
    pub layer: String,
    pub first_person: bool,
    pub third_person: bool,
    pub multiplayer: bool,
    pub armor_policy: String,
    pub priority: i32,
    pub behavior: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeCosmeticPackage {
    pub cosmetic: Cosmetic,
    pub attachment: RuntimeAttachment,
    /// Opaque, bounded hierarchy and animation metadata retained by the runtime format.
    pub preserved: Value,
}

/// Validates the package-to-asset references and loads the one static package part currently
/// published by the Website compiler. No Blockbench parsing happens in this function.
pub fn load_runtime_package(
    package_json: &[u8],
    model_json: &[u8],
    texture_png: &[u8],
) -> Result<RuntimeCosmeticPackage, String> {
    if package_json.is_empty() || package_json.len() > MAX_PACKAGE_BYTES {
        return Err("the runtime package has an invalid size".into());
    }
    let package: Value = serde_json::from_slice(package_json)
        .map_err(|error| format!("not a Maple cosmetic package: {error}"))?;
    if package.get("schema").and_then(Value::as_str) != Some("maple.cosmetic-package")
        || package.get("schemaVersion").and_then(Value::as_u64) != Some(1)
    {
        return Err("unsupported Maple cosmetic package schema".into());
    }
    let package_version = package
        .get("packageVersion")
        .and_then(Value::as_str)
        .filter(|value| value.starts_with("sha256:") && is_sha256(&value[7..]))
        .ok_or("runtime package revision is invalid")?;
    let expected_version = content_addressed_package_version(&package)?;
    if !constant_time_eq(package_version, &expected_version) {
        return Err("runtime package revision does not match its canonical contents".into());
    }
    let cosmetic_id = package
        .get("cosmeticId")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= 96)
        .ok_or("runtime package cosmetic identity is invalid")?;
    if model_json.is_empty() || model_json.len() > MAX_ASSET_BYTES {
        return Err("the runtime model has an invalid size".into());
    }
    if texture_png.is_empty() || texture_png.len() > MAX_ASSET_BYTES {
        return Err("the runtime texture has an invalid size".into());
    }
    let assets = package
        .get("assets")
        .and_then(Value::as_object)
        .ok_or("runtime package assets are missing")?;
    let model_ref = assets
        .get("model")
        .and_then(Value::as_object)
        .ok_or("runtime package model reference is missing")?;
    if model_ref.get("format").and_then(Value::as_str) != Some("maple-model-v1")
        || model_ref.get("contentType").and_then(Value::as_str)
            != Some("application/vnd.maple.model+json")
        || model_ref.get("byteLength").and_then(Value::as_u64) != Some(model_json.len() as u64)
    {
        return Err("runtime model reference does not match its bytes".into());
    }
    let model_id = model_ref
        .get("id")
        .and_then(Value::as_str)
        .ok_or("runtime model asset id is missing")?;
    let model_hash = model_ref
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|hash| is_sha256(hash))
        .ok_or("runtime model hash is invalid")?;
    if !constant_time_eq(model_hash, &sha256(model_json)) {
        return Err("runtime model hash does not match its bytes".into());
    }
    let texture_refs = assets
        .get("textures")
        .and_then(Value::as_array)
        .filter(|textures| textures.len() == 1)
        .ok_or("static runtime package requires one texture atlas")?;
    let texture_ref = texture_refs[0]
        .as_object()
        .ok_or("runtime texture reference is invalid")?;
    if texture_ref.get("contentType").and_then(Value::as_str) != Some("image/png")
        || texture_ref.get("byteLength").and_then(Value::as_u64) != Some(texture_png.len() as u64)
    {
        return Err("runtime texture reference does not match its bytes".into());
    }
    let texture_id = texture_ref
        .get("id")
        .and_then(Value::as_str)
        .ok_or("runtime texture asset id is missing")?;
    let texture_hash = texture_ref
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|hash| is_sha256(hash))
        .ok_or("runtime texture hash is invalid")?;
    if !constant_time_eq(texture_hash, &sha256(texture_png)) {
        return Err("runtime texture hash does not match its bytes".into());
    }
    let parts = package
        .get("parts")
        .and_then(Value::as_array)
        .filter(|parts| parts.len() == 1)
        .ok_or("static runtime package requires one configured part")?;
    let part = parts[0]
        .as_object()
        .ok_or("runtime package part is invalid")?;
    if part.get("modelAssetId").and_then(Value::as_str) != Some(model_id)
        || !part
            .get("textureAssetIds")
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.len() == 1 && ids[0].as_str() == Some(texture_id))
    {
        return Err("runtime package part references different assets".into());
    }
    if part.get("animation").is_some() || part.get("bodyRegion").is_some() {
        return Err("runtime package part requests an unsupported v1 rendering feature".into());
    }
    let transform = part
        .get("transform")
        .and_then(Value::as_object)
        .ok_or("runtime attachment transform is missing")?;
    if transform.get("units").and_then(Value::as_str) != Some("model_pixel")
        || transform.get("coordinateSpace").and_then(Value::as_str) != Some("anchor_local")
    {
        return Err("runtime attachment coordinate system is unsupported".into());
    }
    let pivot = read_vec3(transform.get("pivot"), "attachment pivot", 256.0)?;
    let position = read_vec3(transform.get("position"), "attachment position", 256.0)?;
    let rotation_degrees = read_vec3(
        transform.get("rotationDegrees"),
        "attachment rotation",
        3600.0,
    )?;
    let scale = read_vec3(transform.get("scale"), "attachment scale", 16.0)?;
    if scale.iter().any(|value| *value <= 0.0) {
        return Err("runtime attachment scale must be positive".into());
    }
    let anchor = part
        .get("anchor")
        .and_then(Value::as_str)
        .filter(|anchor| {
            matches!(
                *anchor,
                "head"
                    | "face"
                    | "head_top"
                    | "body"
                    | "chest"
                    | "back"
                    | "left_shoulder"
                    | "right_shoulder"
                    | "left_arm"
                    | "right_arm"
                    | "left_wrist"
                    | "right_wrist"
                    | "waist"
                    | "left_leg"
                    | "right_leg"
                    | "left_foot"
                    | "right_foot"
                    | "root"
            )
        })
        .ok_or("runtime attachment anchor is invalid")?;
    let category = package
        .get("category")
        .and_then(Value::as_str)
        .ok_or("runtime package category is missing")?;
    let subcategory = package
        .get("subcategory")
        .and_then(Value::as_str)
        .ok_or("runtime package subcategory is missing")?;
    if !supported_category_anchor(category, subcategory, anchor) {
        return Err(
            "runtime package category, subcategory, and anchor are not supported by v1".into(),
        );
    }
    let render = part
        .get("render")
        .and_then(Value::as_object)
        .ok_or("runtime rendering policy is missing")?;
    if render.contains_key("conflictGroup") {
        return Err("runtime v1 does not resolve cosmetic conflict groups".into());
    }
    let layer = render
        .get("layer")
        .and_then(Value::as_str)
        .filter(|layer| matches!(*layer, "cutout" | "translucent" | "emissive"))
        .ok_or("runtime rendering layer is invalid")?;
    let armor_policy = render
        .get("armorPolicy")
        .and_then(Value::as_str)
        .filter(|policy| {
            matches!(
                *policy,
                "allow_under_armor" | "draw_over_armor" | "hide_when_armor"
            )
        })
        .ok_or("runtime armor policy is invalid")?;
    let first_person = read_bool(render.get("firstPerson"), "first-person visibility")?;
    let third_person = read_bool(render.get("thirdPerson"), "third-person visibility")?;
    let multiplayer = read_bool(render.get("multiplayer"), "multiplayer visibility")?;
    if first_person || !third_person {
        return Err("runtime v1 supports third-person attachments only".into());
    }
    if armor_policy == "draw_over_armor" {
        return Err(
            "runtime v1 does not distinguish draw_over_armor from under-armor rendering".into(),
        );
    }
    let priority = render
        .get("priority")
        .and_then(Value::as_i64)
        .filter(|priority| (-1000..=1000).contains(priority))
        .ok_or("runtime rendering priority is invalid")? as i32;
    let behavior = part
        .get("behavior")
        .and_then(Value::as_object)
        .and_then(|behavior| behavior.get("type"))
        .and_then(Value::as_str)
        .filter(|behavior| *behavior == "static_attachment")
        .ok_or("runtime package behavior is not supported by the static renderer")?;
    validate_compatibility(&package, anchor)?;
    validate_player_variants(&package)?;
    let model: Value = serde_json::from_slice(model_json)
        .map_err(|error| format!("not a Maple runtime model: {error}"))?;
    let preserved = model
        .get("preserved")
        .filter(|value| value.is_object())
        .cloned()
        .ok_or("runtime hierarchy metadata is missing")?;
    if serde_json::to_vec(&preserved)
        .map_err(|_| "runtime hierarchy metadata is invalid")?
        .len()
        > 1_000_000
    {
        return Err("runtime hierarchy metadata exceeds 1 MB".into());
    }
    let cosmetic = load_runtime_model(model_json, texture_png)?;
    if texture_ref
        .get("width")
        .and_then(Value::as_u64)
        .is_some_and(|width| width != u64::from(cosmetic.picture.width))
        || texture_ref
            .get("height")
            .and_then(Value::as_u64)
            .is_some_and(|height| height != u64::from(cosmetic.picture.height))
    {
        return Err("runtime package texture dimensions do not match its PNG asset".into());
    }
    Ok(RuntimeCosmeticPackage {
        cosmetic,
        preserved,
        attachment: RuntimeAttachment {
            package_version: package_version.to_owned(),
            cosmetic_id: cosmetic_id.to_owned(),
            anchor: anchor.to_owned(),
            pivot,
            position,
            rotation_degrees,
            scale,
            layer: layer.to_owned(),
            first_person,
            third_person,
            multiplayer,
            armor_policy: armor_policy.to_owned(),
            priority,
            behavior: behavior.to_owned(),
        },
    })
}

fn read_vec3(value: Option<&Value>, label: &str, max: f32) -> Result<[f32; 3], String> {
    let values = value
        .and_then(Value::as_array)
        .filter(|values| values.len() == 3)
        .ok_or_else(|| format!("{label} must have three values"))?;
    let mut result = [0.0; 3];
    for (index, value) in values.iter().enumerate() {
        let number = value
            .as_f64()
            .map(|number| number as f32)
            .filter(|number| number.is_finite() && number.abs() <= max)
            .ok_or_else(|| format!("{label} contains an invalid value"))?;
        result[index] = number;
    }
    Ok(result)
}

fn read_bool(value: Option<&Value>, label: &str) -> Result<bool, String> {
    value
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("{label} flag is invalid"))
}

fn supported_category_anchor(category: &str, subcategory: &str, anchor: &str) -> bool {
    match category {
        "headwear" => {
            matches!(
                subcategory,
                "fitted_hat" | "head_top" | "side_headpiece" | "floating_halo"
            ) && matches!(anchor, "head" | "head_top")
        }
        "facewear" => {
            matches!(subcategory, "glasses" | "mask") && matches!(anchor, "face" | "head")
        }
        "back" => {
            matches!(subcategory, "cape" | "wings" | "backpack")
                && matches!(anchor, "back" | "body" | "chest")
        }
        _ => false,
    }
}

fn validate_compatibility(package: &Value, anchor: &str) -> Result<(), String> {
    let capabilities = package
        .get("compatibility")
        .and_then(Value::as_object)
        .and_then(|value| value.get("requiredCapabilities"))
        .and_then(Value::as_array)
        .ok_or("runtime package required capabilities are missing")?;
    for capability in capabilities {
        let capability = capability
            .as_str()
            .ok_or("runtime package capability is invalid")?;
        if capability != "behavior.static_attachment" && capability != format!("anchor.{anchor}") {
            return Err(format!(
                "runtime package requires unsupported capability {capability}"
            ));
        }
    }
    Ok(())
}

fn validate_player_variants(package: &Value) -> Result<(), String> {
    let variants = package
        .get("variants")
        .and_then(Value::as_object)
        .ok_or("runtime package player variants are missing")?;
    if variants.contains_key("classic") || variants.contains_key("slim") {
        return Err("runtime v1 does not support player-model-specific package overrides".into());
    }
    let supported = variants
        .get("supportedPlayerModels")
        .and_then(Value::as_array)
        .ok_or("runtime package player model compatibility is missing")?;
    if supported.len() != 2
        || !supported
            .iter()
            .any(|model| model.as_str() == Some("classic"))
        || !supported.iter().any(|model| model.as_str() == Some("slim"))
    {
        return Err(
            "runtime v1 static attachments must support both classic and slim player models".into(),
        );
    }
    Ok(())
}

fn content_addressed_package_version(package: &Value) -> Result<String, String> {
    let mut revision_input = package.clone();
    revision_input
        .as_object_mut()
        .ok_or("runtime package must be an object")?
        .insert("packageVersion".into(), Value::String("pending".into()));
    let canonical = canonical_json(&revision_input)?;
    Ok(format!("sha256:{}", sha256(canonical.as_bytes())))
}

fn canonical_json(value: &Value) -> Result<String, String> {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => serde_json::to_string(value)
            .map_err(|error| format!("could not canonicalize runtime package: {error}")),
        Value::String(value) => serde_json::to_string(value)
            .map_err(|error| format!("could not canonicalize runtime package string: {error}")),
        Value::Array(values) => {
            let encoded = values
                .iter()
                .map(canonical_json)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("[{}]", encoded.join(",")))
        }
        Value::Object(values) => {
            let mut keys = values.keys().collect::<Vec<_>>();
            keys.sort();
            let entries = keys
                .into_iter()
                .map(|key| {
                    let encoded_key = serde_json::to_string(key).map_err(|error| {
                        format!("could not canonicalize runtime package key: {error}")
                    })?;
                    let encoded_value = canonical_json(&values[key])?;
                    Ok(format!("{encoded_key}:{encoded_value}"))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(format!("{{{}}}", entries.join(",")))
        }
    }
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |diff, (left, right)| diff | (left ^ right))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile_blockbench;
    use crate::{Motion, CORNER};
    use serde_json::json;

    fn fixture_package() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let compiled =
            compile_blockbench(include_bytes!("../tests/fixtures/hat.bbmodel"), "hats").unwrap();
        let mut package = json!({
            "schema": "maple.cosmetic-package",
            "schemaVersion": 1,
            "packageVersion": "pending",
            "cosmeticId": "fixture_hat",
            "category": "headwear",
            "subcategory": "head_top",
            "assets": {
                "model": {
                    "id": "runtime-model",
                    "format": "maple-model-v1",
                    "sha256": compiled.model_sha256,
                    "byteLength": compiled.model_json.len(),
                    "contentType": "application/vnd.maple.model+json"
                },
                "textures": [{
                    "id": "runtime-texture",
                    "sha256": compiled.texture_sha256,
                    "byteLength": compiled.texture_png.len(),
                    "contentType": "image/png",
                    "width": 32,
                    "height": 32
                }]
            },
            "parts": [{
                "id": "main",
                "modelAssetId": "runtime-model",
                "textureAssetIds": ["runtime-texture"],
                "anchor": "head_top",
                "transform": {
                    "units": "model_pixel",
                    "coordinateSpace": "anchor_local",
                    "pivot": [1.0, 2.0, 3.0],
                    "position": [4.0, 5.0, 6.0],
                    "rotationDegrees": [7.0, 8.0, 9.0],
                    "scale": [1.0, 1.0, 1.0]
                },
                "render": {
                    "layer": "cutout",
                    "firstPerson": false,
                    "thirdPerson": true,
                    "multiplayer": true,
                    "armorPolicy": "allow_under_armor",
                    "priority": 0
                },
                "behavior": {"type": "static_attachment"}
            }],
            "variants": {"supportedPlayerModels": ["classic", "slim"]},
            "compatibility": {"supportedMinecraftVersions": ["1.21.11"], "requiredCapabilities": ["anchor.head_top", "behavior.static_attachment"]},
            "validation": {"compilerVersion": 1, "sourceSha256": compiled.source_sha256}
        });
        let package_version = content_addressed_package_version(&package).unwrap();
        package["packageVersion"] = json!(package_version);
        (
            serde_json::to_vec(&package).unwrap(),
            compiled.model_json,
            compiled.texture_png,
        )
    }

    fn rehash(value: &mut Value) {
        value["packageVersion"] = json!("pending");
        value["packageVersion"] = json!(content_addressed_package_version(value).unwrap());
    }

    #[test]
    fn validates_full_package_and_preserves_normalized_attachment_metadata() {
        let (package, model, texture) = fixture_package();
        let loaded = load_runtime_package(&package, &model, &texture).unwrap();
        assert_eq!(loaded.cosmetic.parts.len(), 1);
        assert_eq!(
            loaded.attachment.package_version,
            serde_json::from_slice::<Value>(&package).unwrap()["packageVersion"]
                .as_str()
                .unwrap()
        );
        assert_eq!(loaded.attachment.anchor, "head_top");
        assert_eq!(loaded.attachment.pivot, [1.0, 2.0, 3.0]);
        assert_eq!(loaded.attachment.position, [4.0, 5.0, 6.0]);
        assert_eq!(loaded.attachment.rotation_degrees, [7.0, 8.0, 9.0]);
        assert_eq!(loaded.attachment.layer, "cutout");
        assert!(loaded.attachment.third_person && loaded.attachment.multiplayer);
        assert!(loaded.preserved.get("groups").is_some_and(Value::is_array));
        assert!(loaded
            .preserved
            .get("outliner")
            .is_some_and(Value::is_array));
        assert!(loaded
            .preserved
            .get("animations")
            .is_some_and(Value::is_array));
    }

    #[test]
    fn accepts_the_shared_website_hat_package_fixture() {
        let compiled =
            compile_blockbench(include_bytes!("../tests/fixtures/hat.bbmodel"), "hats").unwrap();
        let loaded = load_runtime_package(
            include_bytes!("../tests/fixtures/cosmetics/hat.package.json"),
            &compiled.model_json,
            &compiled.texture_png,
        )
        .unwrap();
        assert_eq!(loaded.attachment.cosmetic_id, "fixture-hat");
        assert_eq!(loaded.attachment.anchor, "head_top");
    }

    #[test]
    fn validates_category_specific_geometry_texture_and_attachment_fixtures() {
        let (base, _, _) = fixture_package();
        let cases = [
            (
                "hat",
                include_bytes!("../tests/fixtures/hat.bbmodel").as_slice(),
                "hats",
                "headwear",
                "head_top",
                "head_top",
                vec![Motion::Still],
            ),
            (
                "wings",
                include_bytes!("../tests/fixtures/wings.bbmodel").as_slice(),
                "back_items",
                "back",
                "wings",
                "back",
                vec![Motion::LeftWing, Motion::RightWing],
            ),
            (
                "backpack",
                include_bytes!("../tests/fixtures/backpack.bbmodel").as_slice(),
                "back_items",
                "back",
                "backpack",
                "back",
                vec![Motion::Still],
            ),
            (
                "cloak",
                include_bytes!("../tests/fixtures/cloak.bbmodel").as_slice(),
                "back_items",
                "back",
                "cape",
                "back",
                vec![Motion::Cape],
            ),
        ];
        let mut model_hashes = std::collections::HashSet::new();
        let mut texture_hashes = std::collections::HashSet::new();
        for (id, source, kind, category, subcategory, anchor, expected_motions) in cases {
            let compiled = compile_blockbench(source, kind).unwrap();
            assert!(
                model_hashes.insert(compiled.model_sha256.clone()),
                "{id} reused another category's geometry"
            );
            assert!(
                texture_hashes.insert(compiled.texture_sha256.clone()),
                "{id} reused another category's texture"
            );

            let mut package: Value = serde_json::from_slice(&base).unwrap();
            package["cosmeticId"] = json!(format!("fixture_{id}"));
            package["category"] = json!(category);
            package["subcategory"] = json!(subcategory);
            package["assets"]["model"]["sha256"] = json!(compiled.model_sha256);
            package["assets"]["model"]["byteLength"] = json!(compiled.model_json.len());
            package["assets"]["textures"][0]["sha256"] = json!(compiled.texture_sha256);
            package["assets"]["textures"][0]["byteLength"] = json!(compiled.texture_png.len());
            package["assets"]["textures"][0]["width"] = json!(32);
            package["assets"]["textures"][0]["height"] = json!(32);
            package["parts"][0]["anchor"] = json!(anchor);
            package["parts"][0]["transform"]["pivot"] = json!([2.0, 1.0, 0.0]);
            package["parts"][0]["transform"]["position"] = json!([1.0, 2.0, 3.0]);
            package["parts"][0]["transform"]["rotationDegrees"] = json!([4.0, 5.0, 6.0]);
            package["parts"][0]["transform"]["scale"] = json!([1.25, 0.75, 1.5]);
            package["parts"][0]["render"]["layer"] = json!("translucent");
            package["compatibility"]["requiredCapabilities"] =
                json!([format!("anchor.{anchor}"), "behavior.static_attachment"]);
            package["validation"]["sourceSha256"] = json!(compiled.source_sha256);
            rehash(&mut package);

            let loaded = load_runtime_package(
                &serde_json::to_vec(&package).unwrap(),
                &compiled.model_json,
                &compiled.texture_png,
            )
            .unwrap();
            assert_eq!(loaded.attachment.anchor, anchor, "{id} anchor");
            assert_eq!(loaded.attachment.pivot, [2.0, 1.0, 0.0], "{id} pivot");
            assert_eq!(loaded.attachment.position, [1.0, 2.0, 3.0], "{id} position");
            assert_eq!(
                loaded.attachment.rotation_degrees,
                [4.0, 5.0, 6.0],
                "{id} orientation"
            );
            assert_eq!(loaded.attachment.scale, [1.25, 0.75, 1.5], "{id} scale");
            assert_eq!(
                loaded.attachment.layer, "translucent",
                "{id} transparency layer"
            );
            assert!(loaded.preserved.get("groups").is_some_and(Value::is_array));
            assert!(package["variants"]["supportedPlayerModels"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "classic"));
            assert!(package["variants"]["supportedPlayerModels"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "slim"));
            assert!(
                expected_motions.iter().all(|motion| loaded
                    .cosmetic
                    .parts
                    .iter()
                    .any(|part| part.motion == *motion)),
                "{id} motions"
            );
            assert!(
                loaded.cosmetic.parts.iter().all(|part| {
                    part.corners.chunks_exact(CORNER).all(|corner| {
                        (0.0..=1.0).contains(&corner[3]) && (0.0..=1.0).contains(&corner[4])
                    })
                }),
                "{id} texture coordinates"
            );
            assert!(
                loaded.cosmetic.parts.iter().any(|part| {
                    let uv: std::collections::HashSet<_> = part
                        .corners
                        .chunks_exact(CORNER)
                        .map(|corner| (corner[3].to_bits(), corner[4].to_bits()))
                        .collect();
                    uv.len() >= 4
                }),
                "{id} has mapped faces"
            );
            let alpha: std::collections::HashSet<u8> = loaded
                .cosmetic
                .picture
                .pixels
                .chunks_exact(4)
                .map(|pixel| pixel[3])
                .collect();
            if id == "hat" {
                assert!(alpha.contains(&255), "{id} opaque texture pixels");
            } else {
                assert!(
                    alpha.contains(&0) && alpha.contains(&128) && alpha.contains(&255),
                    "{id} transparency and translucency"
                );
            }
        }
    }

    #[test]
    fn rejects_incompatible_package_hashes_and_unsafe_transforms() {
        let (package, model, texture) = fixture_package();
        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["assets"]["model"]["sha256"] = Value::String("b".repeat(64));
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("hash does not match")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["parts"][0]["transform"]["scale"][0] = json!(0.0);
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("scale must be positive")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["schemaVersion"] = json!(2);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("unsupported Maple cosmetic package schema")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["packageVersion"] = json!(format!("sha256:{}", "A".repeat(64)));
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("package revision is invalid")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["parts"][0]["transform"]["position"][0] = json!(99.0);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("revision does not match")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["assets"]["textures"] = json!([]);
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("requires one texture atlas")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["parts"][0]["render"]["layer"] = json!("unknown");
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("rendering layer is invalid")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["parts"][0]["render"]["conflictGroup"] = json!("headwear");
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("does not resolve cosmetic conflict groups")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["compatibility"]["requiredCapabilities"] = json!(["behavior.flying_follower"]);
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("unsupported capability behavior.flying_follower")
        );

        let mut value: Value = serde_json::from_slice(&package).unwrap();
        value["parts"][0]["textureAssetIds"] = json!(["runtime-texture", "another-texture"]);
        rehash(&mut value);
        assert!(
            load_runtime_package(&serde_json::to_vec(&value).unwrap(), &model, &texture)
                .unwrap_err()
                .contains("different assets")
        );
    }
}
