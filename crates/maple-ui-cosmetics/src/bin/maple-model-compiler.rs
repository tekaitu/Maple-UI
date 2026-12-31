use maple_ui_cosmetics::compile_blockbench;
use std::{env, fs, process};

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--version")) {
        if args.next().as_deref() != Some(std::ffi::OsStr::new("--json")) || args.next().is_some() {
            return Err("usage: maple-model-compiler --version --json".into());
        }
        println!(
            "{{\"compilerVersion\":{},\"runtimeModelFormat\":\"{}\",\"runtimeModelVersion\":{},\"sourceRevision\":\"{}\"}}",
            maple_ui_cosmetics::COMPILER_VERSION,
            maple_ui_cosmetics::RUNTIME_MODEL_FORMAT,
            maple_ui_cosmetics::RUNTIME_MODEL_VERSION,
            option_env!("MAPLE_UI_SOURCE_REVISION").unwrap_or("unbound"),
        );
        return Ok(());
    }
    let mut args = env::args_os().skip(1);
    let source_path = args
        .next()
        .ok_or("usage: maple-model-compiler <source.bbmodel> <model.json> <texture.png> <kind>")?;
    let model_path = args.next().ok_or("missing runtime model output path")?;
    let texture_path = args.next().ok_or("missing runtime texture output path")?;
    let kind = args
        .next()
        .and_then(|value| value.into_string().ok())
        .ok_or("missing cosmetic kind")?;
    if args.next().is_some() {
        return Err("too many compiler arguments".into());
    }
    let source = fs::read(source_path)
        .map_err(|error| format!("could not read Blockbench source: {error}"))?;
    let compiled = compile_blockbench(&source, &kind)?;
    fs::write(model_path, &compiled.model_json)
        .map_err(|error| format!("could not write runtime model: {error}"))?;
    fs::write(texture_path, &compiled.texture_png)
        .map_err(|error| format!("could not write runtime texture: {error}"))?;
    println!(
        "{{\"compilerVersion\":{},\"sourceSha256\":\"{}\",\"modelSha256\":\"{}\",\"modelByteLength\":{},\"textureSha256\":\"{}\",\"textureByteLength\":{}}}",
        maple_ui_cosmetics::COMPILER_VERSION,
        compiled.source_sha256,
        compiled.model_sha256,
        compiled.model_json.len(),
        compiled.texture_sha256,
        compiled.texture_png.len(),
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(2);
    }
}
