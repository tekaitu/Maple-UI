//! Deterministic Blockbench to Maple runtime model compiler.
//!
//! Geometry is produced by `model::read_root`, the same validated path used by the existing
//! Maple renderer. This module only serializes that result and preserves bounded source
//! hierarchy/animation metadata for later runtime versions.

use crate::{model, Bone, Cosmetic, Motion, Part, Picture, CORNER};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub const RUNTIME_MODEL_FORMAT: &str = "maple-model-v1";
pub const RUNTIME_MODEL_VERSION: u32 = 1;
pub const COMPILER_VERSION: u32 = 1;
const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
const MAX_MODEL_BYTES: usize = 8 * 1024 * 1024;
const MAX_PRESERVED_METADATA_BYTES: usize = 1024 * 1024;
const MAX_PARTS: usize = 32;
const MAX_FLOATS: usize = 300_000;

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledRuntimeModel {
    /// Canonical JSON representation of `maple-model-v1`.
    pub model_json: Vec<u8>,
    /// One normalized PNG atlas referenced by the runtime model's texture table.
    pub texture_png: Vec<u8>,
    pub source_sha256: String,
    pub model_sha256: String,
    pub texture_sha256: String,
}

/// Compiles supported Blockbench 4.x/5.x geometry using the existing Maple geometry parser.
///
/// The source hash is over the original bytes. JSON output is deterministic for a given source
/// and attachment kind: object maps are serialized in key order by serde_json, while part order
/// follows Blockbench element/outliner order.
pub fn compile_blockbench(source: &[u8], kind: &str) -> Result<CompiledRuntimeModel, String> {
    if source.is_empty() || source.len() > MAX_SOURCE_BYTES {
        return Err("the Blockbench source must be between 1 byte and 8 MB".into());
    }
    let root: Value = serde_json::from_slice(source)
        .map_err(|error| format!("not a Blockbench model: {error}"))?;
    let root = root.as_object().ok_or("not a Blockbench model")?;
    validate_source(root)?;

    // Do not parse Blockbench a second time and do not maintain a second geometry interpreter.
    let Cosmetic { parts, picture } = model::read_root(root, None, kind)?;
    if parts.len() > MAX_PARTS {
        return Err("the compiled model has too many parts".into());
    }

    let source_sha256 = sha256(source);
    let hierarchy = json!({
        "groups": root.get("groups").cloned().unwrap_or_else(|| json!([])),
        "outliner": root.get("outliner").cloned().unwrap_or_else(|| json!([])),
        "animations": root.get("animations").cloned().unwrap_or_else(|| json!([])),
    });
    let hierarchy_bytes =
        serde_json::to_vec(&hierarchy).map_err(|_| "could not encode model hierarchy")?;
    if hierarchy_bytes.len() > MAX_PRESERVED_METADATA_BYTES {
        return Err("model hierarchy and animation metadata exceed 1 MB".into());
    }

    let runtime_parts: Vec<Value> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| part_json(index, part))
        .collect();
    let model = json!({
        "format": RUNTIME_MODEL_FORMAT,
        "version": RUNTIME_MODEL_VERSION,
        "compilerVersion": COMPILER_VERSION,
        "sourceSha256": source_sha256,
        "coordinateSystem": "maple-player-blocks-v1",
        "texture": {"id": "texture-0", "format": "image/png", "width": picture.width, "height": picture.height},
        "parts": runtime_parts,
        "preserved": hierarchy,
    });
    let model_json = serde_json::to_vec(&model).map_err(|_| "could not encode runtime model")?;
    if model_json.len() > MAX_MODEL_BYTES {
        return Err("compiled runtime model exceeds 32 MB".into());
    }
    let texture_png = encode_png(&picture)?;
    if texture_png.len() > MAX_SOURCE_BYTES {
        return Err("compiled texture atlas exceeds 8 MB".into());
    }
    Ok(CompiledRuntimeModel {
        source_sha256,
        model_sha256: sha256(&model_json),
        texture_sha256: sha256(&texture_png),
        model_json,
        texture_png,
    })
}

/// Reads only the compiled runtime format. Raw Blockbench JSON is rejected at this boundary.
pub fn load_runtime_model(model_json: &[u8], texture_png: &[u8]) -> Result<Cosmetic, String> {
    if model_json.is_empty() || model_json.len() > MAX_MODEL_BYTES {
        return Err("the runtime model has an invalid size".into());
    }
    let value: Value = serde_json::from_slice(model_json)
        .map_err(|error| format!("not a Maple runtime model: {error}"))?;
    let root = value.as_object().ok_or("not a Maple runtime model")?;
    if root.get("format").and_then(Value::as_str) != Some(RUNTIME_MODEL_FORMAT)
        || root.get("version").and_then(Value::as_u64) != Some(RUNTIME_MODEL_VERSION as u64)
    {
        return Err("unsupported Maple runtime model format or version".into());
    }
    if root.get("coordinateSystem").and_then(Value::as_str) != Some("maple-player-blocks-v1") {
        return Err("unsupported Maple runtime coordinate system".into());
    }
    let texture = root
        .get("texture")
        .and_then(Value::as_object)
        .ok_or("runtime texture metadata is missing")?;
    if texture.get("format").and_then(Value::as_str) != Some("image/png")
        || texture.get("id").and_then(Value::as_str) != Some("texture-0")
    {
        return Err("unsupported runtime texture reference".into());
    }
    let picture = Picture::read(texture_png)?;
    if texture.get("width").and_then(Value::as_u64) != Some(u64::from(picture.width))
        || texture.get("height").and_then(Value::as_u64) != Some(u64::from(picture.height))
    {
        return Err("runtime texture dimensions do not match the PNG asset".into());
    }
    let raw_parts = root
        .get("parts")
        .and_then(Value::as_array)
        .ok_or("runtime parts are missing")?;
    if raw_parts.is_empty() || raw_parts.len() > MAX_PARTS {
        return Err("runtime model has an invalid part count".into());
    }
    let mut parts = Vec::with_capacity(raw_parts.len());
    let mut total_floats = 0usize;
    for raw in raw_parts {
        let part = raw.as_object().ok_or("runtime part must be an object")?;
        let bone = match part.get("bone").and_then(Value::as_str) {
            Some("head") => Bone::Head,
            Some("body") => Bone::Body,
            Some("right_arm") => Bone::RightArm,
            Some("left_arm") => Bone::LeftArm,
            Some("right_leg") => Bone::RightLeg,
            Some("left_leg") => Bone::LeftLeg,
            _ => return Err("runtime part has an unsupported bone".into()),
        };
        let motion = match part.get("motion").and_then(Value::as_str) {
            Some("still") => Motion::Still,
            Some("cape") => Motion::Cape,
            Some("pet") => Motion::Pet,
            Some("right_wing") => Motion::RightWing,
            Some("left_wing") => Motion::LeftWing,
            _ => return Err("runtime part has an unsupported motion".into()),
        };
        let hinge = read_vec3(part.get("hinge"), "runtime hinge")?;
        let corners = part
            .get("corners")
            .and_then(Value::as_array)
            .ok_or("runtime part corners are missing")?
            .iter()
            .map(|value| {
                value
                    .as_f64()
                    .map(|number| number as f32)
                    .filter(|number| number.is_finite())
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("runtime corners must contain finite numbers")?;
        if corners.is_empty() || corners.len() % (4 * CORNER) != 0 {
            return Err("runtime corners must contain complete triangulated faces".into());
        }
        total_floats = total_floats.saturating_add(corners.len());
        if total_floats > MAX_FLOATS {
            return Err("runtime model geometry exceeds the vertex limit".into());
        }
        parts.push(Part {
            bone,
            motion,
            hinge,
            corners,
        });
    }
    if root
        .get("compilerVersion")
        .and_then(Value::as_u64)
        .filter(|version| *version > 0)
        .is_none()
        || root
            .get("sourceSha256")
            .and_then(Value::as_str)
            .is_none_or(|hash| !is_sha256(hash))
    {
        return Err("runtime compiler metadata is invalid".into());
    }
    if !root.get("preserved").is_some_and(Value::is_object) {
        return Err("runtime hierarchy metadata is missing".into());
    }
    Ok(Cosmetic { parts, picture })
}

fn validate_source(root: &Map<String, Value>) -> Result<(), String> {
    let meta = root
        .get("meta")
        .and_then(Value::as_object)
        .ok_or("Blockbench metadata is missing")?;
    let version = meta
        .get("format_version")
        .and_then(Value::as_str)
        .ok_or("Blockbench format version is missing")?;
    let major = version
        .split('.')
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or("Blockbench format version is malformed")?;
    if major != 4 && major != 5 {
        return Err(format!(
            "Blockbench format version {version} is not supported"
        ));
    }
    let elements = root
        .get("elements")
        .and_then(Value::as_array)
        .ok_or("Blockbench elements are missing")?;
    if elements.is_empty() || elements.len() > 512 {
        return Err("Blockbench source has an invalid element count".into());
    }
    let textures = root
        .get("textures")
        .and_then(Value::as_array)
        .ok_or("Blockbench textures are missing")?;
    if textures.is_empty() || textures.len() > 16 {
        return Err("Blockbench source has an invalid texture count".into());
    }
    if let Some(groups) = root.get("groups") {
        let groups = groups
            .as_array()
            .ok_or("Blockbench groups must be an array")?;
        if groups.len() > 128 {
            return Err("Blockbench source has too many groups".into());
        }
    }
    if let Some(outliner) = root.get("outliner") {
        if !outliner.is_array() {
            return Err("Blockbench outliner must be an array".into());
        }
    }
    let animations = root.get("animations").cloned().unwrap_or_else(|| json!([]));
    let clips = animations
        .as_array()
        .ok_or("Blockbench animations must be an array")?;
    if clips.len() > 64 {
        return Err("Blockbench source has too many animation clips".into());
    }
    if clips.iter().any(|clip| !clip.is_object()) {
        return Err("Blockbench animation clips must be objects".into());
    }
    let preserved = json!({
        "groups": root.get("groups").cloned().unwrap_or_else(|| json!([])),
        "outliner": root.get("outliner").cloned().unwrap_or_else(|| json!([])),
        "animations": animations,
    });
    if serde_json::to_vec(&preserved)
        .map_err(|_| "invalid preserved model metadata")?
        .len()
        > MAX_PRESERVED_METADATA_BYTES
    {
        return Err("model hierarchy and animation metadata exceed 1 MB".into());
    }
    // Texture references are validated before the geometry reader, which intentionally treats
    // hidden and non-rendering elements leniently for legacy previews.
    let mut texture_ids = Vec::new();
    for texture in textures {
        let texture = texture
            .as_object()
            .ok_or("Blockbench texture must be an object")?;
        if let Some(id) = texture.get("id") {
            if let Some(id) = id.as_str() {
                texture_ids.push(id.to_owned());
            } else if let Some(id) = id.as_i64() {
                texture_ids.push(id.to_string());
            }
        }
        if let Some(uuid) = texture.get("uuid").and_then(Value::as_str) {
            texture_ids.push(uuid.to_owned());
        }
    }
    for element in elements {
        let Some(element) = element.as_object() else {
            return Err("Blockbench elements must be objects".into());
        };
        let kind = element
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("cube");
        if kind != "cube" && kind != "mesh" && kind != "locator" {
            return Err(format!("Blockbench element type {kind} is not supported"));
        }
        for face in element
            .get("faces")
            .or_else(|| element.get("meshFaces"))
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|faces| faces.values())
        {
            let Some(face) = face.as_object() else {
                continue;
            };
            match face.get("texture") {
                Some(Value::Null | Value::Bool(false)) | None => {}
                Some(Value::Number(index)) => {
                    if index
                        .as_u64()
                        .is_none_or(|index| index >= textures.len() as u64)
                    {
                        return Err("Blockbench texture index is invalid".into());
                    }
                }
                Some(Value::String(reference)) => {
                    if reference
                        .parse::<usize>()
                        .ok()
                        .is_some_and(|index| index < textures.len())
                        || texture_ids.contains(reference)
                    {
                    } else {
                        return Err("Blockbench texture reference is unresolved".into());
                    }
                }
                _ => return Err("Blockbench texture reference is malformed".into()),
            }
        }
    }
    Ok(())
}

fn part_json(index: usize, part: &Part) -> Value {
    let bone = match part.bone {
        Bone::Head => "head",
        Bone::Body => "body",
        Bone::RightArm => "right_arm",
        Bone::LeftArm => "left_arm",
        Bone::RightLeg => "right_leg",
        Bone::LeftLeg => "left_leg",
    };
    let motion = match part.motion {
        Motion::Still => "still",
        Motion::Cape => "cape",
        Motion::Pet => "pet",
        Motion::RightWing => "right_wing",
        Motion::LeftWing => "left_wing",
    };
    json!({ "id": format!("part-{index:03}"), "bone": bone, "motion": motion, "hinge": part.hinge, "corners": part.corners })
}

fn read_vec3(value: Option<&Value>, label: &str) -> Result<[f32; 3], String> {
    let values = value
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{label} is missing"))?;
    if values.len() != 3 {
        return Err(format!("{label} must have three coordinates"));
    }
    let values = values
        .iter()
        .map(|value| {
            value
                .as_f64()
                .map(|number| number as f32)
                .filter(|number| number.is_finite())
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| format!("{label} must contain finite numbers"))?;
    Ok([values[0], values[1], values[2]])
}

fn encode_png(picture: &Picture) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|error| format!("could not encode runtime texture: {error}"))?;
    writer
        .write_image_data(&picture.pixels)
        .map_err(|error| format!("could not encode runtime texture: {error}"))?;
    writer
        .finish()
        .map_err(|error| format!("could not encode runtime texture: {error}"))?;
    Ok(bytes)
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests;
