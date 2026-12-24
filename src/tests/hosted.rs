use super::{CLIPBOARD, production_source};

/// Every call a hosted page forwards has a handler on the host, under the
/// same plugin and method names, with the same argument names; and the
/// page and the host agree on the event stream's address and shape.
#[test]
fn hosted_page_calls_match_the_host_routes() {
    let host = production_source(include_str!("../hosted/host.rs"));
    let page = include_str!("../hosted/page.rs");
    let plugins = [
        include_str!("../appearance.rs"),
        include_str!("../back_button.rs"),
        CLIPBOARD,
        include_str!("../external_url.rs"),
        include_str!("../haptics.rs"),
        include_str!("../media.rs"),
        include_str!("../safe_area.rs"),
    ];
    let mut forwarded = 0;
    for source in plugins.map(production_source) {
        for call in source.split("forward_to_host!(").skip(1) {
            let mut names = call.split('"').skip(1).step_by(2);
            let plugin = names.next().expect("a plugin name");
            let method = names.next().expect("a method name");
            assert!(
                host.contains(&format!("\"{plugin}\" =>")),
                "no host plugin {plugin}"
            );
            assert!(
                host.contains(&format!("\"{method}\" =>")),
                "no host method {plugin}/{method}"
            );
            let args = call
                .split_once('{')
                .map(|(_, rest)| rest)
                .unwrap_or_default();
            let args = args
                .split_once('}')
                .map(|(args, _)| args)
                .unwrap_or_default();
            for key in args.split('"').skip(1).step_by(2) {
                assert!(
                    host.contains(&format!("args, \"{key}\"")),
                    "host reads no {key} for {plugin}/{method}"
                );
            }
            forwarded += 1;
        }
    }
    assert!(forwarded >= 12, "only {forwarded} forwarded calls found");
    for shared in ["/__g3/native/", "/__g3/events", "\"values\"", "\"links\""] {
        assert!(host.contains(shared), "host lacks {shared}");
        assert!(page.contains(shared), "page lacks {shared}");
    }
    assert!(host.contains("\"appearance.dark\""));
    assert!(include_str!("../appearance.rs").contains("value(\"appearance.dark\")"));
}

/// One plugin's calls are sent one at a time: requests sent side by side
/// overtake each other, and a player's "stopped" landing after its "playing"
/// had the next screen lock pause the video.
#[test]
fn a_hosted_page_sends_a_plugins_calls_in_order() {
    let page = include_str!("../hosted/page.rs");
    let command = page
        .split_once("pub(crate) fn command(")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .expect("the page's command function");
    assert!(command.contains(".push_back(call)"));
    assert!(command.contains("if sending {\n        return;\n    }"));
    assert!(command.contains(
        "while let Some((url, args)) = next_call(&plugin) {\n            let _ = post(&url, &args).await;"
    ));
}

/// A desktop host tells its page to run Media itself, since the host cannot
/// reach the page, and the page keeps every Media call when told.
#[test]
fn a_desktop_host_leaves_media_to_the_page() {
    let host = production_source(include_str!("../hosted/host.rs"));
    let media = production_source(include_str!("../media.rs"));
    assert!(host.contains(
        "#[cfg(all(feature = \"media\", desktop))]\n    values.insert(\"media.in_page\".into(), json!(true));"
    ));
    assert!(media.contains("value(\"media.in_page\") == Some(serde_json::Value::Bool(true))"));
    let forwards = media.matches("forward_to_host!(").count();
    assert_eq!(forwards, 6);
    assert_eq!(
        media
            .matches("forward_to_host!(unless runs_in_page(); \"media\"")
            .count(),
        forwards
    );
}

/// An iPhone or a Mac answers its page's location questions itself, since the
/// WebView would ask again in the name of the page's address. Every method the
/// page calls is one the host knows.
#[test]
fn an_apple_host_answers_for_the_location() {
    let host = production_source(include_str!("../hosted/host.rs"));
    let page = include_str!("../geolocation/web.rs");
    assert!(host.contains(
        "#[cfg(all(feature = \"geolocation\", any(target_os = \"ios\", target_os = \"macos\")))]\n    values.insert(\"geolocation.native\".into(), json!(true));"
    ));
    assert!(page.contains("value(\"geolocation.native\") == Some(Value::Bool(true))"));
    for method in ["check", "request", "position"] {
        assert!(
            host.contains(&format!("\"{method}\" => Question::")),
            "{method}"
        );
        assert!(page.contains(&format!("(\"{method}\"")), "{method}");
    }
    let bridge = include_str!("../hosted/page.rs");
    for plugin in ["biometrics", "geolocation"] {
        assert!(bridge.contains(&format!("\"{plugin}\"")), "{plugin}");
        assert!(
            host.contains(&format!("if plugin == \"{plugin}\"")),
            "{plugin}"
        );
    }
}
