use super::production_source;

#[test]
fn auth_awaits_each_sign_in_and_has_every_flow_on_every_target() {
    let source = production_source(include_str!("../auth.rs"));
    let kotlin = include_str!(
        "../android/auth/src/main/kotlin/dev/dioxus/g3_native_plugins/auth/AuthPlugin.kt",
    );
    let swift = include_str!("../ios/Sources/AuthPlugin.swift");
    // One handle, and each flow exactly once: the same call sites build on
    // every target, and a flow a platform lacks answers Err there.
    assert!(source.contains("pub struct Auth;"));
    assert_eq!(source.matches("pub struct Auth").count(), 1);
    for signature in [
        "pub async fn sign_in_with_google(",
        "pub async fn sign_in_with_google_nonce(",
        "pub async fn sign_in_with_apple(",
        "pub async fn sign_in_with_apple_in_browser(",
    ] {
        assert_eq!(source.matches(signature).count(), 1, "{signature}");
    }
    assert!(!source.contains("pub fn poll_auth_result"));
    assert!(!source.contains("pub fn is_auth_awaiting"));
    assert!(!source.contains("pub fn start_"));
    // The native side wakes the future whenever an attempt settles.
    assert!(source.contains("crate::notify::request(\"auth\", \"result\""));
    assert!(kotlin.contains("@JvmStatic external fun notifyRust(plugin: String, kind: String)"));
    assert!(kotlin.contains("private const val PLUGIN = \"auth\""));
    assert!(kotlin.contains("if (current) notify(\"result\")"));
    assert!(swift.contains("RustNotify.send(\"auth\", \"result\")"));
    assert!(swift.contains("public func setNotifyFromRust(_ address: UInt64)"));
    assert!(source.contains("pub fn setNotifyFromRust(this: &AuthPlugin, address: u64);"));
    assert!(source.contains("setNotifyFromRust(&created, crate::notify::swift_address())"));
    // What Rust reads once woken, by the names the native sides give them.
    for read in ["getAuthState", "getPendingError", "getPendingResult"] {
        assert!(source.contains(&format!("\"{read}\"")), "{read}");
        assert!(kotlin.contains(&format!("fun {read}()")), "{read}");
        assert!(swift.contains(&format!("public func {read}()")), "{read}");
    }
    // A hosted page waits on its host's answer, which the host sends for
    // every attempt, a cancel included (`null`).
    assert!(source.contains("crate::notify::request(\n        \"auth\",\n        \"result\","));
    let host = include_str!("../hosted/host.rs");
    assert!(host.contains("Ok(None) => Value::Null,"));
    assert!(include_str!("../hosted/page.rs").contains("Value::Null => Some(Ok(None)),"));
    assert!(!kotlin.contains("CountDownLatch"));
    assert!(!swift.contains("DispatchSemaphore"));
}

#[test]
fn android_auth_plugin_exposes_google_sign_in() {
    let auth = include_str!("../auth.rs");
    let kotlin_auth = include_str!(
        "../android/auth/src/main/kotlin/dev/dioxus/g3_native_plugins/auth/AuthPlugin.kt",
    );
    assert!(auth.contains("#[manganis::ffi(\"src/android/auth\")]"));
    assert!(auth.contains("unsafe extern \"Kotlin\""));
    let android = auth
        .split("unsafe extern \"Kotlin\" {")
        .nth(1)
        .expect("auth declares its Kotlin module")
        .split('}')
        .next()
        .expect("the Kotlin block should be closed");
    assert!(!android.contains("pub fn "));
    assert!(auth.contains("type AuthHandle = crate::android_bridge::AndroidPlugin"));
    // The client id is the caller's, not the crate's. It names one Google
    // Cloud project and is checked against an Android client registered
    // there for the app's package and certificate, so a library carrying
    // its own could only ever authenticate the app it shipped with.
    // The ids travel as one value, so one call site serves every target.
    assert!(auth.contains("client: impl Into<GoogleClientIds>,"));
    assert!(auth.contains("let client_id = client.for_this_platform();"));
    assert!(auth.contains("plugin.call_unit_str(\"startGoogleAuthFromRust\", client_id)"));
    assert!(kotlin_auth.contains("fun startGoogleAuthFromRust(serverClientId: String)"));
    assert!(kotlin_auth.contains("fun getPendingResult(): String?"));
    assert!(kotlin_auth.contains("fun getAuthState(): String"));
    assert!(kotlin_auth.contains("setServerClientId(serverClientId)"));
    assert!(!kotlin_auth.contains("apps.googleusercontent.com"));
    assert!(!kotlin_auth.contains("CountDownLatch"));
    assert!(!kotlin_auth.contains("TimeUnit"));
    assert!(kotlin_auth.contains("GoogleIdTokenCredential.createFrom"));

    // The nonce-binding start: Rust passes two strings to a Kotlin method of
    // that name and shape, which sets the nonce on the Google ID option.
    assert!(auth.contains("pub async fn sign_in_with_google_nonce("));
    assert!(
        auth.contains("call_unit_str_str(\"startGoogleAuthWithNonceFromRust\", client_id, nonce)",)
    );
    assert!(
        kotlin_auth.contains(
            "fun startGoogleAuthWithNonceFromRust(serverClientId: String, nonce: String)",
        )
    );
    assert!(kotlin_auth.contains("builder.setNonce(nonce)"));
    // Without a nonce, the request is the one it always was.
    assert!(kotlin_auth.contains("startGoogleAuth(serverClientId, nonce = null)"));
}

#[test]
fn android_signs_in_with_apple_in_a_custom_tab_and_waits_for_the_return_link() {
    let auth = include_str!("../auth.rs");
    let kotlin_auth = include_str!(
        "../android/auth/src/main/kotlin/dev/dioxus/g3_native_plugins/auth/AuthPlugin.kt",
    );
    let gradle = include_str!("../android/auth/build.gradle.kts");
    // Two strings, in this order, to a Kotlin method of this name.
    assert!(
        auth.contains(
            "plugin.call_unit_str_str(\"startAppleAuthFromRust\", start_url, return_url)"
        )
    );
    assert!(
        kotlin_auth.contains("fun startAppleAuthFromRust(startUrl: String, returnUrl: String)")
    );
    // The browser, never the WebView, and a Custom Tab's dependency.
    assert!(kotlin_auth.contains("CustomTabsIntent.Builder()"));
    assert!(gradle.contains("androidx.browser:browser:"));
    // The return arrives as a new Intent on the running Activity, before
    // it resumes; resuming without one ends the attempt with no result.
    assert!(kotlin_auth.contains("owner.addOnNewIntentListener(this)"));
    assert!(kotlin_auth.contains("override fun onResume(owner: LifecycleOwner)"));
    assert!(kotlin_auth.contains("settle(generation, returned, error)"));
    // Only the return link with a query, so the app's own `/open` link
    // does not end the attempt.
    assert!(kotlin_auth.contains("!link.query.isNullOrEmpty()"));
    // The result slot and state are the ones Google uses.
    assert!(kotlin_auth.contains("fun getPendingResult(): String?"));
}

#[test]
fn ios_signs_in_with_google_in_the_system_authentication_browser() {
    let auth = include_str!("../auth.rs");
    let swift_auth = include_str!("../ios/Sources/AuthPlugin.swift");
    // The Swift method Rust declares, and its JSON request's keys.
    assert!(auth.contains(
        "pub fn startGoogleAuthFromRust(this: &AuthPlugin, requestJson: String) -> Option<String>;"
    ));
    assert!(
        swift_auth
            .contains("public func startGoogleAuthFromRust(_ requestJson: String) -> String?")
    );
    assert!(auth.contains("serde_json::json!({ \"client_id\": client_id, \"nonce\": nonce })"));
    assert!(swift_auth.contains("let client_id: String"));
    assert!(swift_auth.contains("let nonce: String?"));
    // Not the app's WKWebView, where Google refuses OAuth.
    assert!(swift_auth.contains("ASWebAuthenticationSession("));
    assert!(!swift_auth.contains("import WebKit"));
    // Authorization code with PKCE, to the reversed client id, exchanged
    // on the device: an iOS client has no secret.
    assert!(swift_auth.contains("\"code_challenge_method\", value: \"S256\""));
    assert!(swift_auth.contains("callbackScheme = \"com.googleusercontent.apps.\\(prefix)\""));
    assert!(swift_auth.contains("redirectUri = \"\\(callbackScheme):/oauth2redirect\""));
    assert!(swift_auth.contains("(\"code_verifier\", verifier)"));
    assert!(!swift_auth.contains("client_secret"));
    assert!(swift_auth.contains("https://oauth2.googleapis.com/token"));
    // The redirect is this attempt's only when its state matches.
    assert!(swift_auth.contains("items.first(where: { $0.name == \"state\" })?.value == state"));
    // The server's nonce goes to Google as it is: Google does not hash it.
    assert!(swift_auth.contains("URLQueryItem(name: \"nonce\", value: nonce)"));
}
