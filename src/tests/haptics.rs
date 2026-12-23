/// A kind one platform does not know would silently play nothing there.
#[cfg(feature = "haptics")]
#[test]
fn both_phones_know_every_haptic() {
    let kotlin = include_str!(
        "../android/haptics/src/main/kotlin/net/g3tech/native_plugins/haptics/HapticsPlugin.kt"
    );
    let swift = include_str!("../ios/Sources/HapticsPlugin.swift");
    for haptic in crate::Haptic::ALL {
        let name = format!("\"{}\"", haptic.as_str());
        assert!(kotlin.contains(&name), "Kotlin has no {name}");
        assert!(swift.contains(&name), "Swift has no {name}");
    }
}
