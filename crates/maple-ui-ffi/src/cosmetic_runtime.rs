//! Stable C ABI for non-Java hosts that need Maple-UI's canonical runtime interpretation.
use std::{ffi::CString, panic::catch_unwind, slice};

use maple_ui_cosmetics::{load_runtime_package, Bone, Motion};
use serde_json::{json, Value};

const MAX_PACKAGE_BYTES: usize = 1_000_000;
const MAX_ASSET_BYTES: usize = 8 * 1024 * 1024;

#[no_mangle]
pub extern "C" fn maple_ui_cosmetic_runtime_abi_version() -> u32 {
    1
}

/// Parses and validates a complete runtime package and returns the Maple-UI interpreted result
/// as UTF-8 JSON. The caller releases a non-null result with `maple_ui_cosmetic_runtime_free`.
/// Returns null only for invalid pointer/length pairs or an internal panic. Package validation
/// errors are represented as `{"ok":false,"error":"..."}`.
///
/// # Safety
/// Each non-null input pointer must refer to a readable buffer of at least its paired length for
/// the duration of this call. Buffers must not be mutated concurrently.
#[no_mangle]
pub unsafe extern "C" fn maple_ui_cosmetic_runtime_interpret(
    package: *const u8,
    package_len: usize,
    model: *const u8,
    model_len: usize,
    texture: *const u8,
    texture_len: usize,
) -> *mut std::ffi::c_char {
    if package_len == 0
        || package_len > MAX_PACKAGE_BYTES
        || model_len == 0
        || model_len > MAX_ASSET_BYTES
        || texture_len == 0
        || texture_len > MAX_ASSET_BYTES
        || package.is_null()
        || model.is_null()
        || texture.is_null()
    {
        return std::ptr::null_mut();
    }

    let output = catch_unwind(|| {
        let package_bytes = slice::from_raw_parts(package, package_len);
        let model_bytes = slice::from_raw_parts(model, model_len);
        let texture_bytes = slice::from_raw_parts(texture, texture_len);
        match interpret(package_bytes, model_bytes, texture_bytes) {
            Ok(value) => value,
            Err(error) => json!({"ok": false, "error": error}),
        }
    })
    .unwrap_or_else(|_| json!({"ok": false, "error": "Maple-UI runtime parser failed safely"}));

    CString::new(output.to_string())
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

/// Releases JSON returned by `maple_ui_cosmetic_runtime_interpret`.
///
/// # Safety
/// `value` must be null or a pointer returned by `maple_ui_cosmetic_runtime_interpret` that has
/// not already been released.
#[no_mangle]
pub unsafe extern "C" fn maple_ui_cosmetic_runtime_free(value: *mut std::ffi::c_char) {
    if !value.is_null() {
        drop(CString::from_raw(value));
    }
}

fn interpret(package: &[u8], model: &[u8], texture: &[u8]) -> Result<Value, String> {
    let loaded = load_runtime_package(package, model, texture)?;
    let parts: Vec<Value> = loaded
        .cosmetic
        .parts
        .iter()
        .map(|part| {
            json!({
                "bone": bone_name(part.bone),
                "motion": motion_name(part.motion),
                "hinge": part.hinge,
                "corners": part.corners,
            })
        })
        .collect();
    let attachment = loaded.attachment;
    Ok(json!({
        "ok": true,
        "packageVersion": attachment.package_version,
        "cosmeticId": attachment.cosmetic_id,
        "texture": {
            "width": loaded.cosmetic.picture.width,
            "height": loaded.cosmetic.picture.height,
            "seeThrough": loaded.cosmetic.picture.see_through(),
        },
        "parts": parts,
        "attachment": {
            "anchor": attachment.anchor,
            "pivot": attachment.pivot,
            "position": attachment.position,
            "rotationDegrees": attachment.rotation_degrees,
            "scale": attachment.scale,
            "layer": attachment.layer,
            "firstPerson": attachment.first_person,
            "thirdPerson": attachment.third_person,
            "multiplayer": attachment.multiplayer,
            "armorPolicy": attachment.armor_policy,
            "priority": attachment.priority,
            "behavior": attachment.behavior,
        },
        "preserved": loaded.preserved,
    }))
}

fn bone_name(bone: Bone) -> &'static str {
    match bone {
        Bone::Head => "head",
        Bone::Body => "body",
        Bone::RightArm => "right_arm",
        Bone::LeftArm => "left_arm",
        Bone::RightLeg => "right_leg",
        Bone::LeftLeg => "left_leg",
    }
}

fn motion_name(motion: Motion) -> &'static str {
    match motion {
        Motion::Still => "still",
        Motion::Cape => "cape",
        Motion::Pet => "pet",
        Motion::RightWing => "right_wing",
        Motion::LeftWing => "left_wing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maple_ui_cosmetics::compile_blockbench;
    use serde_json::json;

    fn fixture() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let compiled = compile_blockbench(
            include_bytes!("../../maple-ui-cosmetics/tests/fixtures/hat.bbmodel"),
            "hats",
        )
        .unwrap();
        let package = json!({
            "schema": "maple.cosmetic-package",
            "schemaVersion": 1,
            "packageVersion": format!("sha256:{}", "a".repeat(64)),
            "cosmeticId": "fixture_hat",
            "assets": {
                "model": {"id": "runtime-model", "format": "maple-model-v1", "sha256": compiled.model_sha256,
                    "byteLength": compiled.model_json.len(), "contentType": "application/vnd.maple.model+json"},
                "textures": [{"id": "runtime-texture", "sha256": compiled.texture_sha256,
                    "byteLength": compiled.texture_png.len(), "contentType": "image/png", "width": 32, "height": 32}]
            },
            "parts": [{"id": "main", "modelAssetId": "runtime-model", "textureAssetIds": ["runtime-texture"],
                "anchor": "head_top", "transform": {"units": "model_pixel", "coordinateSpace": "anchor_local",
                    "pivot": [1, 2, 3], "position": [4, 5, 6], "rotationDegrees": [7, 8, 9], "scale": [1, 1, 1]},
                "render": {"layer": "cutout", "firstPerson": false, "thirdPerson": true, "multiplayer": true,
                    "armorPolicy": "allow_under_armor", "priority": 0}, "behavior": {"type": "static_attachment"}}]
        });
        (
            serde_json::to_vec(&package).unwrap(),
            compiled.model_json,
            compiled.texture_png,
        )
    }

    #[test]
    fn c_boundary_returns_the_canonical_parsed_runtime_package() {
        let (package, model, texture) = fixture();
        let interpreted = interpret(&package, &model, &texture).unwrap();
        assert_eq!(interpreted["cosmeticId"], "fixture_hat");
        assert_eq!(interpreted["attachment"]["anchor"], "head_top");
        assert_eq!(interpreted["texture"]["width"], 32);
        assert_eq!(interpreted["parts"][0]["bone"], "head");
        assert_eq!(interpreted["parts"][0]["motion"], "still");
        assert!(!interpreted["parts"][0]["corners"]
            .as_array()
            .unwrap()
            .is_empty());
        assert!(interpreted["preserved"]["outliner"].is_array());
    }

    #[test]
    fn c_boundary_rejects_corrupted_asset_references() {
        let (mut package, model, texture) = fixture();
        let mut json: Value = serde_json::from_slice(&package).unwrap();
        json["assets"]["model"]["sha256"] = json!("b".repeat(64));
        package = serde_json::to_vec(&json).unwrap();
        assert!(interpret(&package, &model, &texture)
            .unwrap_err()
            .contains("hash does not match"));
    }
}
