//! The native side: the file is staged in a folder of its own, and Kotlin or
//! Swift takes it from there.

use super::{Action, FileOutcome};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Declared for its side effect: this is what tells `dx` to build and bundle
/// the Kotlin module. Android calls go through [`crate::android_bridge`] so
/// they resolve the class through the app's loader on Dioxus worker threads.
#[cfg(target_os = "android")]
#[manganis::ffi("src/android/file_sharing")]
unsafe extern "Kotlin" {
    pub type FileSharingPlugin;
}

#[cfg(target_os = "android")]
const FILE_SHARING_CLASS: &str = "net.g3tech.native_plugins.file_sharing.FileSharingPlugin";

#[cfg(target_os = "android")]
type FileSharingHandle = crate::android_bridge::AndroidPlugin;

#[cfg(target_os = "ios")]
type FileSharingHandle = FileSharingPlugin;

#[cfg(target_os = "ios")]
#[manganis::ffi("src/ios")]
unsafe extern "Swift" {
    pub type FileSharingPlugin;

    pub fn startFromRust(this: &FileSharingPlugin, requestJson: String);

    pub fn takeResultFromRust(this: &FileSharingPlugin, id: String) -> Option<String>;

    pub fn setNotifyFromRust(this: &FileSharingPlugin, address: u64);
}

/// Whether there is a sheet and a save dialog here: the phones have both.
pub(super) const IS_PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// How long a file stays after it was shared: the app it went to may read it
/// late, a mail draft for one.
const KEPT: Duration = Duration::from_hours(24);

/// Says at once what this platform cannot do, before any file is written.
pub(super) fn check(action: Action) -> Result<(), String> {
    match action {
        _ if IS_PHONE => Ok(()),
        Action::Share => Err("Sharing files isn't available here.".into()),
        Action::Save => Err("Choose where to save with the app's own dialog.".into()),
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
static PLUGIN: crate::native::Shared<FileSharingHandle> = crate::native::Shared::new();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn plugin() -> Result<&'static FileSharingHandle, String> {
    PLUGIN.get(|| {
        #[cfg(target_os = "android")]
        return FileSharingHandle::new(FILE_SHARING_CLASS);

        #[cfg(target_os = "ios")]
        {
            let created = FileSharingPlugin::new()
                .map_err(|error| format!("Failed to create FileSharingPlugin: {error:?}"))?;
            setNotifyFromRust(&created, crate::notify::swift_address())?;
            Ok(created)
        }
    })
}

/// Where files wait to be handed over. On Android the cache folder is the
/// app's to name, and the provider serves only this one.
fn directory() -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    return plugin()?
        .call_string("directoryFromRust")?
        .map(PathBuf::from)
        .ok_or_else(|| "The app has no cache folder.".to_string());

    #[cfg(not(target_os = "android"))]
    Ok(std::env::temp_dir().join("g3-shared-files"))
}

/// A file on its way out, in a folder of its own so that it keeps its exact
/// name beside others of the same one.
pub(crate) struct Staged {
    #[cfg_attr(desktop, allow(dead_code, reason = "Only the phones' sheets read it."))]
    id: String,
    folder: PathBuf,
    pub(crate) path: PathBuf,
    #[cfg_attr(desktop, allow(dead_code, reason = "Only the phones' sheets read it."))]
    name: String,
    #[cfg_attr(desktop, allow(dead_code, reason = "Only the phones' sheets read it."))]
    mime: String,
    file: Option<fs::File>,
    /// Set once an app may be reading it.
    keep: bool,
}

impl Staged {
    /// Makes an empty file called `name`, which must already be safe, and
    /// removes the ones left from days before.
    pub(crate) fn new(name: &str, mime: &str) -> Result<Self, String> {
        Self::new_in(&directory()?, name, mime)
    }

    pub(crate) fn new_in(directory: &Path, name: &str, mime: &str) -> Result<Self, String> {
        remove_old(directory);
        let id = next_id();
        let folder = directory.join(&id);
        let path = folder.join(name);
        fs::create_dir_all(&folder).map_err(|error| describe(&error))?;
        // Before the file, so that a failure to make it removes the folder.
        let mut staged = Self {
            id,
            folder,
            path,
            name: name.to_owned(),
            mime: mime.to_owned(),
            file: None,
            keep: false,
        };
        staged.file = Some(fs::File::create(&staged.path).map_err(|error| describe(&error))?);
        Ok(staged)
    }

    /// Adds to the file.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        match &mut self.file {
            Some(file) => file.write_all(bytes).map_err(|error| describe(&error)),
            None => Ok(()),
        }
    }

    /// Fills it with a copy of the file at `path`.
    pub(crate) fn copy_from(&mut self, path: &Path) -> Result<(), String> {
        let missing = |_| "The file to export could not be opened.".to_string();
        let mut source = fs::File::open(path).map_err(missing)?;
        if !source.metadata().is_ok_and(|metadata| metadata.is_file()) {
            return Err("The file to export could not be opened.".into());
        }
        match &mut self.file {
            Some(file) => io::copy(&mut source, file)
                .map(|_| ())
                .map_err(|error| describe(&error)),
            None => Ok(()),
        }
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Closed first: Windows does not remove an open file.
        self.file = None;
        if !self.keep {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }
}

/// An id no earlier run of the app has used either: Android can bring back a
/// save dialog that a process before this one opened. The process id keeps two
/// running at once apart, which can start in the same millisecond.
fn next_id() -> String {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let millis = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let process = std::process::id();
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{millis:x}-{process:x}-{next:x}")
}

fn remove_old(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > KEPT));
        if old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn describe(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::StorageFull {
        "There isn't enough free space on this device.".into()
    } else {
        "Couldn't prepare the file.".into()
    }
}

/// Opens the sheet or the dialog for a filled file, and waits for the answer.
pub(crate) async fn hand_over(action: Action, mut staged: Staged) -> Result<FileOutcome, String> {
    staged.file = None;
    // Until the answer says otherwise, someone may be reading: an app that
    // stops waiting must not pull the file away from an open sheet.
    staged.keep = true;
    let outcome = ask(action, &staged).await;
    staged.keep = matches!(outcome, Ok(FileOutcome::Shared));
    outcome
}

#[cfg(any(target_os = "android", target_os = "ios"))]
async fn ask(action: Action, staged: &Staged) -> Result<FileOutcome, String> {
    let plugin = plugin()?;
    let request = serde_json::json!({
        "id": staged.id,
        "action": action.as_str(),
        "path": staged.path.to_string_lossy(),
        "name": staged.name,
        "mime": staged.mime,
    })
    .to_string();
    let answer = crate::notify::request(
        "file_sharing",
        "result",
        || {
            #[cfg(target_os = "android")]
            return plugin.call_unit_str("startFromRust", &request);
            #[cfg(target_os = "ios")]
            {
                startFromRust(plugin, request)?;
                Ok(())
            }
        },
        || {
            #[cfg(target_os = "android")]
            return plugin.call_string_str("takeResultFromRust", &staged.id);
            #[cfg(target_os = "ios")]
            {
                Ok(takeResultFromRust(plugin, staged.id.clone())?)
            }
        },
    )
    .await?;
    super::read_answer(action, &answer)
}

/// Never reached: [`check`] has already answered.
#[cfg(desktop)]
async fn ask(action: Action, _staged: &Staged) -> Result<FileOutcome, String> {
    Err(action.failed().into())
}
