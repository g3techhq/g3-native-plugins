use super::production_source;

const RUST: &str = concat!(
    include_str!("../biometrics/mobile.rs"),
    include_str!("../biometrics/windows.rs"),
    include_str!("../biometrics/macos.rs"),
    include_str!("../biometrics/mod.rs"),
);
const KOTLIN: &str = include_str!(
    "../android/biometrics/src/main/kotlin/net/g3tech/native_plugins/biometrics/BiometricsPlugin.kt"
);
const SWIFT: &str = include_str!("../ios/Sources/BiometricsPlugin.swift");

/// Every word Kotlin and Swift can answer is one Rust reads, and each says
/// yes only where the system did.
#[test]
fn both_phones_answer_in_the_words_rust_reads() {
    let rust = production_source(RUST);
    for word in ["cancelled", "locked_out", "not_enrolled", "unavailable"] {
        let quoted = format!("\"{word}\"");
        assert!(rust.contains(&format!("{quoted} => BiometricError::")));
        assert!(KOTLIN.contains(&quoted), "Kotlin never says {word}");
        assert!(SWIFT.contains(&quoted), "Swift never says {word}");
    }
    assert_eq!(KOTLIN.matches("store(id, \"verified\")").count(), 1);
    assert!(SWIFT.contains("verified ? \"verified\""));
    for method in [
        "availabilityFromRust",
        "authenticateFromRust",
        "takeResultFromRust",
    ] {
        assert!(rust.contains(method));
        assert!(KOTLIN.contains(&format!("fun {method}(")));
        assert!(SWIFT.contains(&format!("func {method}(")));
    }
    for key in ["id", "reason", "biometricsOnly"] {
        assert!(rust.contains(&format!("\"{key}\":")));
        assert!(KOTLIN.contains(&format!("(\"{key}\")")));
        assert!(SWIFT.contains(&format!("let {key}:")));
    }
    assert!(KOTLIN.contains("private const val PLUGIN = \"biometrics\""));
    assert!(KOTLIN.contains("notifyRust(PLUGIN, \"result\")"));
    assert!(SWIFT.contains("RustNotify.send(\"biometrics\", \"result\")"));
}

/// An answer the page cannot tell from a yes would open the app's lock.
#[test]
fn a_hosted_page_and_its_host_agree_on_the_question() {
    let page = include_str!("../hosted/page.rs");
    let host = include_str!("../hosted/host.rs");
    let asked = include_str!("../biometrics/mod.rs");
    for key in ["reason", "biometrics_only"] {
        assert!(asked.contains(&format!("\"{key}\": prompt.{key}")));
        assert!(host.contains(&format!("args, \"{key}\"")));
    }
    assert!(page.contains("args[\"id\"] ="));
    assert!(host.contains("args, \"id\""));
    // The page takes the answer from under the name the host sends it by.
    assert!(asked.contains("hosted::page::ask(\"biometrics\", method, args)"));
    assert!(host.contains("answer(\"biometrics\", id,"));
    assert!(page.contains("const ASKED: [&str; 2] = [\"biometrics\","));
    assert!(page.contains("message.get(plugin)"));
    assert!(host.contains("message[*plugin] ="));
}
