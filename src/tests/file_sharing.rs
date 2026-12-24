use super::{FILE_SHARING, production_source};
use crate::file_sharing::{Action, FileOutcome, read_answer, safe_file_name, safe_mime};

const KOTLIN: &str = include_str!(
    "../android/file_sharing/src/main/kotlin/net/g3tech/native_plugins/file_sharing/FileSharingPlugin.kt"
);
const ACTIVITY: &str = include_str!(
    "../android/file_sharing/src/main/kotlin/net/g3tech/native_plugins/file_sharing/FileSharingActivity.kt"
);
const MANIFEST: &str = include_str!("../android/file_sharing/src/main/AndroidManifest.xml");
const SWIFT: &str = include_str!("../ios/Sources/FileSharingPlugin.swift");

#[test]
fn a_title_in_any_script_stays_as_it_is() {
    for name in [
        "Nocturne in E♭, Op. 9 No. 2.pdf",
        "月の光.musicxml",
        "Лунная соната.mid",
        "ضوء القمر.pdf",
        "می‌خواهم.pdf",
        "Für Elise.pdf",
        "👩‍👩‍👧 family.csv",
    ] {
        assert_eq!(safe_file_name(name), name);
    }
}

#[test]
fn a_name_is_one_file_on_every_system() {
    for (title, name) in [
        (
            "AC/DC: Back\\In \"Black\"?.pdf",
            "AC-DC- Back-In 'Black'-.pdf",
        ),
        ("../../etc/passwd", "-..-etc-passwd"),
        (".hidden.pdf", "hidden.pdf"),
        ("Duet\n for\t two .pdf", "Duet for two.pdf"),
        ("trailing. . ", "trailing"),
        ("con.pdf", "_con.pdf"),
        ("LPT1", "_LPT1"),
        ("Concerto.pdf", "Concerto.pdf"),
        // The override would show "gpj.exe" as "exe.jpg".
        ("photo\u{202e}gpj.exe", "photogpj.exe"),
        ("No. 5 in B", "No. 5 in B"),
        // Nothing usable in the title.
        ("", "file"),
        ("???.pdf", "file.pdf"),
        ("..", "file"),
        (".pdf", "file.pdf"),
    ] {
        assert_eq!(safe_file_name(title), name, "for {title:?}");
    }
}

#[test]
fn a_long_name_is_cut_before_its_extension() {
    let long = safe_file_name(&format!("{}.musicxml", "a".repeat(5000)));
    assert_eq!(long.len(), 180);
    assert!(long.ends_with("a.musicxml"));

    // Three bytes a character: never cut inside one.
    let long = safe_file_name(&format!("{}.pdf", "月".repeat(300)));
    assert!(long.len() <= 180 && long.ends_with("月.pdf"));

    // Never between a letter and its accent, or inside a joined emoji.
    let long = safe_file_name(&format!("{}{}.pdf", "a".repeat(175), "e\u{301}"));
    assert_eq!(long, format!("{}.pdf", "a".repeat(175)));
    let long = safe_file_name(&format!("{}👩‍👧.pdf", "a".repeat(169)));
    assert_eq!(long, format!("{}.pdf", "a".repeat(169)));

    // Making a safe name safe again changes nothing: the host does.
    assert_eq!(safe_file_name(&long), long);
}

#[test]
fn a_type_is_bare_or_plain_bytes() {
    assert_eq!(safe_mime("text/csv; charset=utf-8"), "text/csv");
    assert_eq!(safe_mime("Audio/MIDI"), "audio/midi");
    let musicxml = "application/vnd.recordare.musicxml+xml";
    assert_eq!(safe_mime(musicxml), musicxml);
    for odd in ["", "pdf", "a/b/c", "text/\"x\""] {
        assert_eq!(safe_mime(odd), "application/octet-stream");
    }
}

#[test]
fn done_cancelled_and_failed_are_told_apart() {
    for outcome in [
        FileOutcome::Shared,
        FileOutcome::Saved,
        FileOutcome::Cancelled,
    ] {
        assert_eq!(read_answer(Action::Share, outcome.as_str()), Ok(outcome));
        assert_eq!(outcome.is_done(), outcome != FileOutcome::Cancelled);
        // The same words on each side of the bridge.
        let word = format!("\"{}\"", outcome.as_str());
        assert!(KOTLIN.contains(&word), "Kotlin has no {word}");
        assert!(SWIFT.contains(&word), "Swift has no {word}");
    }
    let save = |answer| read_answer(Action::Save, answer).expect_err("a failure");
    assert!(save("error:no_space").contains("free space"));
    assert!(save("error:no_app").contains("No app"));
    assert_eq!(save("error:failed"), "Couldn't save the file.");
    assert_eq!(save("what is this"), "Couldn't save the file.");
    for word in ["\"error:no_space\"", "\"error:failed\""] {
        assert!(KOTLIN.contains(word) && SWIFT.contains(word), "{word}");
    }
}

#[test]
fn a_double_press_opens_one_sheet() {
    use crate::file_sharing::turn::Turn;
    use std::sync::atomic::AtomicU64;

    static SLOT: AtomicU64 = AtomicU64::new(0);
    let first = Turn::take_at(&SLOT, 1_000).expect("free");
    assert!(Turn::take_at(&SLOT, 1_050).is_none(), "a second press");
    // An answer that never came does not end sharing for good.
    let later = Turn::take_at(&SLOT, 11_000).expect("the first has expired");
    // The first ending late must not free the later one's turn.
    drop(first);
    assert!(Turn::take_at(&SLOT, 11_100).is_none());
    drop(later);
    drop(Turn::take_at(&SLOT, 11_200).expect("free again"));
    // Nor does a clock that was set back.
    let _held = Turn::take_at(&SLOT, 20_000).expect("free");
    assert!(Turn::take_at(&SLOT, 5_000).is_some());
}

#[test]
fn a_staged_file_is_removed_unless_it_was_shared() {
    use crate::file_sharing::native::Staged;

    let directory = std::env::temp_dir().join(format!("g3-staged-{}", std::process::id()));
    let mut first = Staged::new_in(&directory, "月の光.pdf", "application/pdf").expect("made");
    first.write(b"%PDF").expect("written");
    first.write(b"-1.7").expect("written");
    // The same name at the same time is another file.
    let mut second = Staged::new_in(&directory, "月の光.pdf", "application/pdf").expect("made");
    assert_ne!(first.path, second.path);
    second.copy_from(&first.path).expect("copied");
    let path = second.path.clone();
    assert_eq!(std::fs::read(&path).expect("readable"), b"%PDF-1.7");
    drop(second);
    assert!(!path.parent().expect("a folder").exists());

    let gone = first.copy_from(&path).expect_err("no such file");
    assert_eq!(gone, "The file to export could not be opened.");
    assert!(first.copy_from(&directory).is_err(), "a folder is no file");
    drop(first);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn android_and_ios_read_the_request_rust_writes() {
    let rust = production_source(FILE_SHARING);
    for key in ["id", "action", "path", "name", "mime"] {
        assert!(
            rust.contains(&format!("\"{key}\": ")),
            "Rust sends no {key}"
        );
        assert!(
            ACTIVITY.contains(&format!("\"{key}\"")),
            "Kotlin reads no {key}"
        );
    }
    for key in ["id", "action", "path"] {
        assert!(SWIFT.contains(&format!("let {key}: String")), "{key}");
    }
    for method in ["directoryFromRust", "startFromRust", "takeResultFromRust"] {
        assert!(rust.contains(&format!("\"{method}\"")), "{method}");
        assert!(KOTLIN.contains(&format!("fun {method}(")), "{method}");
    }
    assert!(SWIFT.contains("public func startFromRust(_ requestJson: String)"));
    assert!(SWIFT.contains("public func takeResultFromRust(_ id: String) -> String?"));
    assert!(KOTLIN.contains("PLUGIN = \"file_sharing\"") && KOTLIN.contains("notify(\"result\")"));
    assert!(SWIFT.contains("RustNotify.send(\"file_sharing\", \"result\")"));
}

/// The provider serves one folder of the cache under an authority of its own,
/// and the plugin asks for no permission.
#[test]
fn android_serves_only_the_shared_folder_without_a_permission() {
    let paths = include_str!("../android/file_sharing/src/main/res/xml/g3_shared_files.xml");
    assert!(KOTLIN.contains("DIRECTORY = \"g3-shared-files\""));
    assert!(paths.contains("<cache-path name=\"files\" path=\"g3-shared-files/\" />"));
    assert_eq!(paths.matches("path=").count(), 1);
    assert!(MANIFEST.contains("${applicationId}.g3_shared_files"));
    assert!(ACTIVITY.contains("$packageName.g3_shared_files"));
    assert!(!MANIFEST.contains("uses-permission"));
    assert!(!MANIFEST.contains("exported=\"true\""));
    assert_eq!(MANIFEST.matches("android:exported=\"false\"").count(), 3);
}

/// iOS puts the sheet up after `present` has returned. Looking at once called
/// every share a failure, and took the file away from the open sheet.
#[test]
fn ios_gives_the_sheet_time_before_calling_it_refused() {
    let present = SWIFT
        .split_once("top.present(sheet, animated: true)")
        .expect("the sheet is presented")
        .1;
    let wait = present.find("asyncAfter").expect("it waits");
    let look = present
        .find("presentingViewController == nil")
        .expect("it looks");
    assert!(wait < look);
    // Late answers do not replace the first.
    assert!(SWIFT.contains("waiting.remove(id) != nil"));
}

/// An iPad stops an app that shows the sheet without an anchor.
#[test]
fn ios_anchors_the_sheet_and_exports_a_copy() {
    assert!(SWIFT.contains("popover.sourceView = top.view"));
    assert!(SWIFT.contains("UIDocumentPickerViewController(forExporting: [url], asCopy: true)"));
    assert!(SWIFT.contains("documentPickerWasCancelled"));
}

/// The page and the host agree on the route, its query and its answers.
#[test]
fn a_hosted_page_and_its_host_agree() {
    let page = include_str!("../hosted/page.rs");
    let host = include_str!("../hosted/host.rs");
    let files = include_str!("../hosted/host/files.rs");
    let rust = production_source(FILE_SHARING);
    assert!(page.contains("/__g3/files/{action}?id={id}&name={}&mime={}"));
    assert!(host.contains("\"/__g3/files/{action}\""));
    assert!(host.contains("DefaultBodyLimit::disable()"));
    // Mounted by `dioxus-hosted`, which guards what is registered with it, and
    // nowhere else: the route hands out files of the app's.
    assert!(host.contains("dioxus::hosted::HostRoutes(router)"));
    assert!(!host.contains("axum::serve") && !files.contains("axum::serve"));
    for key in [
        "id: String",
        "name: String",
        "mime: String",
        "path: Option<String>",
    ] {
        assert!(files.contains(key), "{key}");
    }
    assert!(host.contains("\"file_sharing.native\"") && rust.contains("\"file_sharing.native\""));
    assert!(host.contains("message[\"files\"]") && page.contains("message.get(\"files\")"));
    assert!(files.contains("\"error\"") && page.contains("other.get(\"error\")"));
}
