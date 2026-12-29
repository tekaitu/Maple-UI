//! JNI binds native methods by name only, so a Java declaration whose parameters differ from the Rust export still links and
//! then reads the wrong arguments. `fixtures/jni_signatures.txt` lists every export's parameters; Maple-Client keeps a copy and
//! checks its own declarations against it.
//!
//! Regenerate after an intended change with `MAPLE_UPDATE_FIXTURES=1 cargo test -p maple-ui-ffi --test jni_contract`, raise the
//! native API version, and copy the file to Maple-Client.

use std::{fs, path::Path};

const PREFIX: &str = "Java_dev_mapleclient_client_nativeui_MapleUiNative_";

fn exported_signatures(source: &str) -> Vec<String> {
    let mut signatures: Vec<String> = source
        .match_indices(PREFIX)
        .map(|(start, _)| {
            let export = &source[start + PREFIX.len()..];
            let open = export.find('(').expect("parameter list");
            let close = open + export[open..].find(')').expect("closed parameter list");
            let name = export[..open].split('<').next().unwrap();
            let kinds: Vec<&str> = export[open + 1..close]
                .split(',')
                .filter_map(|parameter| parameter.split_once(':'))
                // The first two are the JNI environment and the class.
                .skip(2)
                .map(|(_, rust_type)| kind(rust_type.trim()))
                .collect();
            format!("{name}({})", kinds.join(","))
        })
        .collect();
    signatures.sort();
    signatures
}

fn kind(rust_type: &str) -> &'static str {
    match rust_type.split('<').next().unwrap() {
        "jint" => "int",
        "jlong" => "long",
        "jfloat" => "float",
        "jdouble" => "double",
        "jboolean" => "boolean",
        "JString" => "String",
        "JIntArray" => "int[]",
        "JFloatArray" => "float[]",
        "JByteArray" => "byte[]",
        "JByteBuffer" => "ByteBuffer",
        "JObjectArray" => "String[]",
        "JObject" => "HostTextMeasurer",
        other => panic!("add {other} to the JNI contract"),
    }
}

#[test]
fn exports_match_the_shared_jni_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    let actual = exported_signatures(&source).join("\n") + "\n";
    let fixture = root.join("tests/fixtures/jni_signatures.txt");
    if std::env::var_os("MAPLE_UPDATE_FIXTURES").is_some() {
        fs::write(&fixture, &actual).unwrap();
    }
    let expected = fs::read_to_string(&fixture).unwrap().replace("\r\n", "\n");
    assert_eq!(
        actual, expected,
        "JNI exports changed; see the header of this test"
    );
}
