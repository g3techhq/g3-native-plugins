use super::production_source;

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
        include_str!("../clipboard.rs"),
        include_str!("../external_url.rs"),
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
