use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod native;
#[cfg(target_arch = "wasm32")]
mod web;

mod name;
pub(crate) mod turn;

pub(crate) use name::{safe_file_name, safe_mime};
#[cfg(all(feature = "hosted-host", not(target_arch = "wasm32")))]
pub(crate) use native::{Staged, hand_over};

/// Where a hosted page and its host disagree on what the host can do: the page
/// was updated over the air and the installed app is older than the plugin.
#[cfg(all(feature = "hosted-page", target_arch = "wasm32"))]
const HOST_TOO_OLD: &str = "Update the app to export files.";

/// Hands a file to the person: the system share sheet, or "save to files".
///
/// ```rust,ignore
/// spawn(async move {
///     let file = SharedFile::from_bytes("Nocturne.pdf", "application/pdf", pdf);
///     match FileSharing.share_file(file).await {
///         Ok(FileOutcome::Shared) => {}
///         Ok(FileOutcome::Saved) => toast("Saved"),
///         Ok(FileOutcome::Cancelled) => {}
///         Err(error) => toast(error),
///     }
/// });
/// ```
///
/// Android and iOS open their own sheet and their own save dialog, natively
/// and in a hosted page alike. A browser has the Web Share API, or a download.
/// A native desktop app uses its own save dialog (`rfd`) instead:
/// [`is_supported`](Self::is_supported) is false there, and both calls answer
/// an error.
///
/// No permission is asked for or declared on any platform.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileSharing;

/// How the person answered. A failure is the `Err` beside it, in words an app
/// can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileOutcome {
    /// Given to the app the person picked. What that app did with it is not
    /// known.
    Shared,
    /// Saved where the person chose, or in the browser's downloads: also what
    /// `share_file` answers in a browser that downloaded the file instead.
    Saved,
    /// Closed without choosing. Nothing went anywhere. Also the answer to a
    /// second press in the moment before the first one's sheet is up.
    Cancelled,
}

impl FileOutcome {
    /// Whether the file went somewhere.
    pub const fn is_done(self) -> bool {
        !matches!(self, Self::Cancelled)
    }

    #[allow(dead_code, reason = "Only a host sends it.")]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Saved => "saved",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Which of the two the app asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Share,
    Save,
}

impl Action {
    #[allow(dead_code, reason = "Only phones and a hosted page name it.")]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Share => "share",
            Self::Save => "save",
        }
    }

    /// What to say when it went wrong and the system gave no better reason.
    pub(crate) const fn failed(self) -> &'static str {
        match self {
            Self::Share => "Couldn't share the file.",
            Self::Save => "Couldn't save the file.",
        }
    }
}

/// Reads an answer from Kotlin, Swift or the host: an outcome's word, or
/// `error:` and a reason.
#[allow(dead_code, reason = "A desktop asks nobody.")]
pub(crate) fn read_answer(action: Action, answer: &str) -> Result<FileOutcome, String> {
    match answer {
        "shared" => Ok(FileOutcome::Shared),
        "saved" => Ok(FileOutcome::Saved),
        "cancelled" => Ok(FileOutcome::Cancelled),
        "error:no_space" => Err("There isn't enough free space on this device.".into()),
        "error:no_app" => Err("No app on this device can do that.".into()),
        _ => Err(action.failed().into()),
    }
}

/// A file to hand over: its name, its type and its content.
#[derive(Debug, Clone)]
pub struct SharedFile {
    name: String,
    mime: String,
    content: Content,
}

#[derive(Debug, Clone)]
enum Content {
    Bytes(Vec<u8>),
    #[cfg_attr(
        target_arch = "wasm32",
        allow(dead_code, reason = "Only a hosted page can use it.")
    )]
    Path(PathBuf),
}

impl SharedFile {
    /// A file made in memory. Any title will do for `name`: characters a
    /// system refuses are replaced, a long one is shortened, and its extension
    /// is kept. `mime` is the type apps are matched by, such as
    /// `application/pdf`.
    pub fn from_bytes(
        name: impl AsRef<str>,
        mime: impl AsRef<str>,
        bytes: impl Into<Vec<u8>>,
    ) -> Self {
        Self::new(name, mime, Content::Bytes(bytes.into()))
    }

    /// A file already on the device; it is copied, and the original left
    /// alone. In a hosted page this is a path on the host. A plain web page
    /// has no paths, and answers an error.
    pub fn from_path(
        name: impl AsRef<str>,
        mime: impl AsRef<str>,
        path: impl Into<PathBuf>,
    ) -> Self {
        Self::new(name, mime, Content::Path(path.into()))
    }

    fn new(name: impl AsRef<str>, mime: impl AsRef<str>, content: Content) -> Self {
        Self {
            name: safe_file_name(name.as_ref()),
            mime: safe_mime(mime.as_ref()),
            content,
        }
    }

    /// The name the file will have, as made safe.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl FileSharing {
    /// A handle on the process-wide plugin, which is made on first use. Every
    /// handle reaches the same one.
    pub const fn new() -> Self {
        Self
    }

    /// Whether a file can be handed over here at all: everywhere but a native
    /// desktop app, and a hosted page whose installed app is older than this
    /// plugin.
    pub fn is_supported(&self) -> bool {
        self.has_share_sheet() || self.can_save()
    }

    /// Whether [`share_file`](Self::share_file) opens a sheet. In a browser
    /// without one it downloads the file, so a "Save" label fits better there.
    pub fn has_share_sheet(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return native::IS_PHONE;

        #[cfg(target_arch = "wasm32")]
        match host() {
            Host::Phone => true,
            Host::TooOld => false,
            Host::None => web::has_share_sheet(),
        }
    }

    /// Whether [`save_file`](Self::save_file) works: on phones and in a
    /// browser. A desktop app shows its own dialog instead.
    pub fn can_save(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return native::IS_PHONE;

        #[cfg(target_arch = "wasm32")]
        return host() != Host::TooOld;
    }

    /// Opens the share sheet with `file` and waits for the person's answer.
    ///
    /// Android and iOS know that an app was picked, not what it did with the
    /// file. A few of Android's own actions in the sheet (Copy) are not
    /// reported, and answer [`Cancelled`](FileOutcome::Cancelled). In a
    /// browser, call it in answer to a tap: without one, or for a type the
    /// browser does not share, the file is downloaded.
    pub async fn share_file(&self, file: SharedFile) -> Result<FileOutcome, String> {
        one_at_a_time(Action::Share, file).await
    }

    /// Lets the person choose where to save `file`, and saves it there. In a
    /// browser it goes to the downloads. Desktop answers an error: see
    /// [`can_save`](Self::can_save).
    pub async fn save_file(&self, file: SharedFile) -> Result<FileOutcome, String> {
        one_at_a_time(Action::Save, file).await
    }
}

async fn one_at_a_time(action: Action, file: SharedFile) -> Result<FileOutcome, String> {
    let Some(_turn) = turn::Turn::take() else {
        return Ok(FileOutcome::Cancelled);
    };
    hand(action, file).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn hand(action: Action, file: SharedFile) -> Result<FileOutcome, String> {
    native::check(action)?;
    let mut staged = native::Staged::new(&file.name, &file.mime)?;
    match file.content {
        Content::Bytes(bytes) => staged.write(&bytes)?,
        Content::Path(path) => staged.copy_from(&path)?,
    }
    native::hand_over(action, staged).await
}

#[cfg(target_arch = "wasm32")]
async fn hand(action: Action, file: SharedFile) -> Result<FileOutcome, String> {
    match host() {
        #[cfg(feature = "hosted-page")]
        Host::Phone => {
            let (bytes, path) = match &file.content {
                Content::Bytes(bytes) => (bytes.as_slice(), None),
                Content::Path(path) => (&[][..], path.to_str()),
            };
            let answer = crate::hosted::page::hand_file(
                action.as_str(),
                &file.name,
                &file.mime,
                bytes,
                path,
            )
            .await;
            match answer {
                Ok(answer) => read_answer(action, &answer),
                Err(error) => Err(error.unwrap_or_else(|| action.failed().into())),
            }
        }
        #[cfg(feature = "hosted-page")]
        Host::TooOld => Err(HOST_TOO_OLD.into()),
        _ => {
            let Content::Bytes(bytes) = &file.content else {
                return Err("A web page can't read files by their path.".into());
            };
            match action {
                Action::Share => web::share(&file.name, &file.mime, bytes).await,
                Action::Save => web::download(&file.name, &file.mime, bytes),
            }
        }
    }
}

/// What the page is running in, as far as handing files over goes.
#[cfg(target_arch = "wasm32")]
#[derive(PartialEq, Eq)]
#[allow(dead_code, reason = "Only a hosted page meets a host.")]
enum Host {
    /// A browser, or a desktop host's WebView, which downloads like one.
    None,
    /// A phone's host, which has the sheet and the dialog. Its WebView ignores
    /// downloads.
    Phone,
    /// A host from before this plugin, in a page updated since.
    TooOld,
}

#[cfg(target_arch = "wasm32")]
fn host() -> Host {
    #[cfg(feature = "hosted-page")]
    if crate::hosted::page::is_hosted() {
        return match crate::hosted::page::value("file_sharing.native") {
            Some(native) if native.as_bool() == Some(true) => Host::Phone,
            Some(_) => Host::None,
            None => Host::TooOld,
        };
    }
    Host::None
}
