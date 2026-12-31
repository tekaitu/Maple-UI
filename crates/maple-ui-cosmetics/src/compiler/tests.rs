use super::*;
use crate::load;

const HAT: &[u8] = include_bytes!("../../tests/fixtures/hat.bbmodel");

#[test]
fn compiles_the_game_test_hat_deterministically_and_round_trips_the_runtime_model() {
    let compiled = compile_blockbench(HAT, "hats").unwrap();
    let again = compile_blockbench(HAT, "hats").unwrap();
    assert_eq!(compiled, again);
    assert_eq!(
        compiled.source_sha256,
        "0514528984bbdd3a22359ec9a7d51dd30f21307ded56201b9b7e2dd6dad80778"
    );
    assert_eq!(
        compiled.model_sha256,
        "042c4689eb3e802116a97844579593c5c5dba0741239cdc4aa005fc0760e7bf9"
    );
    assert_eq!(
        compiled.texture_sha256,
        "922b23476723269a333faf29ac14a67006d9823149068437b823939b0d4f16c3"
    );
    assert_eq!(compiled.model_sha256, sha256(&compiled.model_json));
    assert_eq!(compiled.texture_sha256, sha256(&compiled.texture_png));

    let json: Value = serde_json::from_slice(&compiled.model_json).unwrap();
    assert_eq!(json["format"], RUNTIME_MODEL_FORMAT);
    assert_eq!(json["version"], RUNTIME_MODEL_VERSION);
    assert_eq!(json["compilerVersion"], COMPILER_VERSION);
    assert_eq!(json["texture"]["width"], 32);
    assert_eq!(json["texture"]["height"], 32);
    assert_eq!(json["preserved"]["outliner"][0]["name"], "head");
    assert_eq!(json["parts"].as_array().unwrap().len(), 1);
    assert_eq!(json["parts"][0]["bone"], "head");
    assert_eq!(
        json["parts"][0]["corners"].as_array().unwrap().len(),
        72 * CORNER
    );

    let original = load(Some(HAT), None, "hats").unwrap();
    let runtime = load_runtime_model(&compiled.model_json, &compiled.texture_png).unwrap();
    assert_eq!(original, runtime);
}

#[test]
fn preserves_animation_and_hierarchy_payloads_for_later_playback() {
    let mut source: Value = serde_json::from_slice(HAT).unwrap();
    source["animations"] = json!([{
        "name": "idle",
        "loop": "loop",
        "animators": {"g_head": {"keyframes": [{"channel": "rotation", "time": 0.0, "data_points": [{"x": 0, "y": 0, "z": 0}]}]}}
    }]);
    let compiled =
        compile_blockbench(serde_json::to_string(&source).unwrap().as_bytes(), "hats").unwrap();
    let runtime: Value = serde_json::from_slice(&compiled.model_json).unwrap();
    assert_eq!(runtime["preserved"]["animations"][0]["name"], "idle");
    assert_eq!(
        runtime["preserved"]["animations"][0]["animators"]["g_head"]["keyframes"][0]["channel"],
        "rotation"
    );
    assert_eq!(runtime["preserved"]["groups"], json!([]));
}

#[test]
fn rejects_raw_blockbench_as_runtime_and_rejects_malformed_or_unbounded_sources() {
    assert!(load_runtime_model(HAT, &[]).unwrap_err().contains("format"));
    let compiled = compile_blockbench(HAT, "hats").unwrap();
    let mut malformed: Value = serde_json::from_slice(&compiled.model_json).unwrap();
    malformed["parts"][0]["corners"][0] = json!("not-a-number");
    assert!(load_runtime_model(
        &serde_json::to_vec(&malformed).unwrap(),
        &compiled.texture_png
    )
    .is_err());

    let mut malformed: Value = serde_json::from_slice(&compiled.model_json).unwrap();
    malformed["sourceSha256"] = json!(compiled.source_sha256.to_uppercase());
    assert!(load_runtime_model(
        &serde_json::to_vec(&malformed).unwrap(),
        &compiled.texture_png
    )
    .unwrap_err()
    .contains("compiler metadata is invalid"));

    let mut source: Value = serde_json::from_slice(HAT).unwrap();
    source["meta"]["format_version"] = json!("7.0");
    assert!(
        compile_blockbench(serde_json::to_string(&source).unwrap().as_bytes(), "hats")
            .unwrap_err()
            .contains("not supported")
    );
    source["meta"]["format_version"] = json!("4.10");
    source["animations"] = json!(vec![json!({"name": "idle"}); 65]);
    assert!(
        compile_blockbench(serde_json::to_string(&source).unwrap().as_bytes(), "hats")
            .unwrap_err()
            .contains("too many animation clips")
    );
}

#[test]
fn rejects_runtime_texture_dimension_mismatch() {
    let compiled = compile_blockbench(HAT, "hats").unwrap();
    let mut malformed: Value = serde_json::from_slice(&compiled.model_json).unwrap();
    malformed["texture"]["width"] = json!(31);
    assert!(load_runtime_model(
        &serde_json::to_vec(&malformed).unwrap(),
        &compiled.texture_png
    )
    .unwrap_err()
    .contains("dimensions"));
}
