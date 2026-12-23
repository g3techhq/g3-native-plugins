//! Windows toasts under the app's own name and icon, with replies, and with
//! clicks that arrive after the app has closed.
//!
//! Windows ties all three to an identity. An installed (not Store) app gives
//! itself one in the registry, for this user only:
//!
//! - `Software\Classes\AppUserModelId\<id>`: the name and icon toasts show,
//!   and the class to call when one is clicked.
//! - `Software\Classes\CLSID\<class>\LocalServer32`: the executable Windows
//!   starts to answer for that class when the app is not running.
//!
//! The running app answers for the class itself, through a COM object on a
//! thread of its own. A click Windows starts the app for waits until `prepare`
//! has registered that object, so an app calls it early in `main`.
//!
//! Each toast carries the notification it shows, so a click means the same to
//! an app started by it as to the one that showed it.

use super::{Action, DeliveredNotification, Notification};
use crate::windows_registry::set_value;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, mpsc};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::UI::Notifications::{
    ToastActivatedEventArgs, ToastDismissalReason, ToastDismissedEventArgs, ToastNotification,
    ToastNotificationManager,
};
use windows::Win32::Foundation::CLASS_E_NOAGGREGATION;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoRegisterClassObject,
    IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, INotificationActivationCallback_Impl,
    NOTIFICATION_USER_INPUT_DATA,
};
use windows::core::{
    BOOL, GUID, HSTRING, IInspectable, IUnknown, Interface, PCWSTR, Ref, implement,
};

/// Groups this plugin's toasts, so that `close` finds one by its id.
const GROUP: &str = "g3";
/// Windows refuses a toast whose XML is longer than 5 KB.
const MAX_XML: usize = 5000;

/// Who Windows says the app is.
struct Identity {
    app_id: HSTRING,
}

/// The toasts on screen or in the notification centre from this run, by
/// notification id, with the key each was shown under. Dropping one would
/// drop its event handlers.
static SHOWN: Mutex<Option<HashMap<i32, (String, ToastNotification)>>> = Mutex::new(None);
/// The keys of toasts already answered: Windows can report one click both to
/// the COM object and to the toast's own event.
static ANSWERED: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// What a click hands back: which toast, what was pressed, and the
/// notification itself.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Arguments {
    key: String,
    action: String,
    /// Whether the press should bring the app to the front.
    front: bool,
    notification: DeliveredNotification,
}

pub(super) fn prepare() {
    let _ = identity();
}

/// Registers the app once. `None` if the registry refused, and then toasts go
/// out through `notify-rust`, without an identity.
fn identity() -> Option<&'static Identity> {
    static IDENTITY: OnceLock<Option<Identity>> = OnceLock::new();
    IDENTITY.get_or_init(|| register().ok()).as_ref()
}

fn register() -> Result<Identity, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let stem = exe
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app".into());
    let strings = crate::windows_version::VersionStrings::of(&exe);
    let field = |name: &str| strings.as_ref().and_then(|strings| strings.get(name));
    let app_id = app_id(field("CompanyName").as_deref(), &stem);
    let class = class_id(&app_id);
    let braced = format!("{{{class:?}}}");

    let server = format!(r"Software\Classes\CLSID\{braced}\LocalServer32");
    set_value(&server, "", &format!("\"{}\"", exe.display()))?;
    let model = format!(r"Software\Classes\AppUserModelId\{app_id}");
    set_value(&model, "DisplayName", &field("ProductName").unwrap_or(stem))?;
    set_value(&model, "CustomActivator", &braced)?;

    let (send, answered) = mpsc::channel();
    std::thread::Builder::new()
        .name("g3-notification-clicks".into())
        .spawn(move || {
            // SAFETY: the first COM call on a new thread, which never ends,
            // so there is no balancing uninitialize.
            let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
                .ok()
                .and_then(|()| {
                    let factory: IClassFactory = Factory.into();
                    // SAFETY: COM keeps its own reference to the factory for
                    // the life of the process.
                    unsafe {
                        CoRegisterClassObject(
                            &class,
                            &factory,
                            CLSCTX_LOCAL_SERVER,
                            REGCLS_MULTIPLEUSE,
                        )
                    }
                });
            if ready.is_ok()
                && let Some(icon) = icon_file(&icon_folder(&exe), &exe)
            {
                let _ = set_value(&model, "IconUri", &icon);
            }
            // Without the class, clicks still reach the running app through
            // each toast's own event.
            let _ = send.send(());
            loop {
                std::thread::park();
            }
        })
        .map_err(|error| error.to_string())?;
    let _ = answered.recv();
    Ok(Identity {
        app_id: HSTRING::from(app_id),
    })
}

/// `Company.App`, in the characters and length Windows takes.
fn app_id(company: Option<&str>, stem: &str) -> String {
    let clean = |text: &str| -> String {
        text.chars()
            .filter(|letter| letter.is_ascii_alphanumeric() || "-_".contains(*letter))
            .take(60)
            .collect()
    };
    let stem = clean(stem);
    let stem = if stem.is_empty() { "app".into() } else { stem };
    match company.map(clean).filter(|company| !company.is_empty()) {
        Some(company) => format!("{company}.{stem}"),
        None => stem,
    }
}

/// The app's own class id, the same on every run and machine: FNV-1a over its
/// id, marked as a made-up (version 8) UUID.
fn class_id(app_id: &str) -> GUID {
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for byte in b"g3-native-plugins/".iter().chain(app_id.as_bytes()) {
        hash = (hash ^ u128::from(*byte)).wrapping_mul(0x0100_0000_0000_0000_013b);
    }
    hash = (hash & !(0xf << 76)) | (0x8 << 76);
    hash = (hash & !(0x3 << 62)) | (0x2 << 62);
    GUID::from_u128(hash)
}

/// Where the app's icon is saved for toasts, which take a picture file rather
/// than an executable. The app's own folder may be read-only.
fn icon_folder(exe: &Path) -> std::path::PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("g3-notification-icons")
        .join(exe.file_stem().unwrap_or_default())
}

/// The executable's icon as a PNG, saved again when the executable is newer.
fn icon_file(folder: &Path, exe: &Path) -> Option<String> {
    let file = folder.join("icon.png");
    let modified = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|data| data.modified())
            .ok()
    };
    if modified(&file).is_none_or(|saved| modified(exe).is_some_and(|built| built > saved)) {
        std::fs::create_dir_all(folder).ok()?;
        // SAFETY: called on the click thread, which has COM initialized.
        unsafe { save_icon(exe, &file) }.ok()?;
    }
    Some(file.to_string_lossy().into_owned())
}

/// SAFETY: COM must be initialized on this thread.
unsafe fn save_icon(exe: &Path, file: &Path) -> windows::core::Result<()> {
    use windows::Win32::Foundation::{E_FAIL, GENERIC_WRITE};
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
        IWICImagingFactory, WICBitmapEncoderNoCache,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

    const SIZE: u32 = 256;
    let mut icon = HICON::default();
    // SAFETY: every out pointer outlives its call, and the icon is destroyed
    // once the bitmap has its own copy.
    unsafe {
        SHDefExtractIconW(&HSTRING::from(exe), 0, 0, Some(&mut icon), None, SIZE).ok()?;
        if icon.is_invalid() {
            return Err(E_FAIL.into());
        }
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromHICON(icon);
        let _ = DestroyIcon(icon);
        let bitmap = bitmap?;
        let (mut width, mut height) = (0, 0);
        bitmap.GetSize(&mut width, &mut height)?;

        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(file), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(E_FAIL)?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        frame.SetPixelFormat(&mut GUID_WICPixelFormat32bppBGRA.clone())?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

// ---- Showing ----

/// Shows a toast. `None` if the app has no identity to show it under.
pub(super) fn show(notification: &Notification, buttons: &[Action]) -> Option<Result<(), String>> {
    let identity = identity()?;
    Some(
        show_as(identity, notification, buttons)
            .map_err(|error| format!("Failed to show the notification: {}", error.message())),
    )
}

fn show_as(
    identity: &Identity,
    notification: &Notification,
    buttons: &[Action],
) -> windows::core::Result<()> {
    let key = next_key();
    let mut carried = super::local::delivered(notification);
    let mut xml = toast_xml(&key, notification, &carried, buttons);
    if xml.len() > MAX_XML {
        // The running app still has the whole of it; only an app started by
        // the click gets less.
        carried.body = None;
        carried.extra.clear();
        xml = toast_xml(&key, notification, &carried, buttons);
    }
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    toast.SetTag(&HSTRING::from(notification.id.to_string()))?;
    toast.SetGroup(&HSTRING::from(GROUP))?;

    toast.Activated(&TypedEventHandler::new(|_, event: Ref<IInspectable>| {
        let event: ToastActivatedEventArgs = event.ok()?.cast()?;
        clicked(&event.Arguments()?.to_string(), |input| {
            let value = event.UserInput().ok()?.Lookup(&HSTRING::from(input)).ok()?;
            let value: IPropertyValue = value.cast().ok()?;
            Some(value.GetString().ok()?.to_string())
        });
        Ok(())
    }))?;
    let (id, dismissed) = (notification.id, key.clone());
    toast.Dismissed(&TypedEventHandler::new(
        move |_, event: Ref<ToastDismissedEventArgs>| {
            // One that timed out waits in the notification centre.
            if event.ok()?.Reason()? != ToastDismissalReason::TimedOut {
                forget(id, &dismissed);
            }
            Ok(())
        },
    ))?;

    ToastNotificationManager::CreateToastNotifierWithId(&identity.app_id)?.Show(&toast)?;
    SHOWN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(notification.id, (key, toast));
    Ok(())
}

/// The toast is gone, unless a newer one has taken its id.
fn forget(id: i32, key: &str) {
    let removed = {
        let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let shown = shown.get_or_insert_with(HashMap::new);
        if shown.get(&id).is_some_and(|(current, _)| current == key) {
            shown.remove(&id)
        } else {
            None
        }
    };
    if removed.is_some() {
        super::local::closed(id);
    }
}

/// Takes a toast off the screen and out of the notification centre.
pub(super) fn close(id: i32) {
    let Some(identity) = identity() else {
        return;
    };
    let _ = ToastNotificationManager::History().and_then(|history| {
        history.RemoveGroupedTagWithId(
            &HSTRING::from(id.to_string()),
            &HSTRING::from(GROUP),
            &identity.app_id,
        )
    });
}

/// Different for every toast, across runs of the app too.
fn next_key() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        "{:x}-{:x}",
        super::local::now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

fn toast_xml(
    key: &str,
    notification: &Notification,
    carried: &DeliveredNotification,
    buttons: &[Action],
) -> String {
    let arguments = |action: &str, front: bool| {
        let arguments = Arguments {
            key: key.to_owned(),
            action: action.to_owned(),
            front,
            notification: carried.clone(),
        };
        escape(&serde_json::to_string(&arguments).unwrap_or_default())
    };
    let mut xml = format!(
        r#"<toast launch="{}"><visual><binding template="ToastGeneric"><text>{}</text>"#,
        arguments(super::TAP_ACTION, true),
        escape(&notification.title)
    );
    if let Some(body) = &notification.body {
        let _ = write!(xml, "<text>{}</text>", escape(body));
    }
    xml.push_str("</binding></visual>");
    // Windows refuses a toast with more than five buttons or inputs.
    let buttons = &buttons[..buttons.len().min(5)];
    if !buttons.is_empty() {
        xml.push_str("<actions>");
        // Every input comes before every button.
        for (index, button) in buttons
            .iter()
            .enumerate()
            .filter(|(_, button)| button.input)
        {
            let _ = write!(
                xml,
                r#"<input id="{index}" type="text" placeHolderContent="{}"/>"#,
                escape(button.input_placeholder.as_deref().unwrap_or_default())
            );
        }
        for (index, button) in buttons.iter().enumerate() {
            let label = match &button.input_button_title {
                Some(send) if button.input => send,
                _ => &button.title,
            };
            let _ = write!(
                xml,
                r#"<action content="{}" arguments="{}""#,
                escape(label),
                arguments(&button.id, button.foreground)
            );
            if button.input {
                let _ = write!(xml, r#" hint-inputId="{index}""#);
            }
            xml.push_str("/>");
        }
        xml.push_str("</actions>");
    }
    if notification.silent {
        xml.push_str(r#"<audio silent="true"/>"#);
    }
    xml.push_str("</toast>");
    xml
}

/// Text for an element or an attribute, without the characters XML cannot
/// hold at all.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(letter),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            _ => escaped.push(letter),
        }
    }
    escaped
}

// ---- Clicks ----

/// A toast or one of its buttons was pressed. `input` reads what was typed
/// into a field, by the field's id.
fn clicked(arguments: &str, input: impl Fn(&str) -> Option<String>) {
    let Ok(arguments) = serde_json::from_str::<Arguments>(arguments) else {
        return;
    };
    {
        let mut answered = ANSWERED.lock().unwrap_or_else(PoisonError::into_inner);
        if answered.contains(&arguments.key) {
            return;
        }
        answered.push_back(arguments.key.clone());
        if answered.len() > 64 {
            answered.pop_front();
        }
    }
    // The reply is in the only field with text: one button is pressed, and
    // each field belongs to one.
    let typed = (0..5).find_map(|field| input(&field.to_string()).filter(|text| !text.is_empty()));
    let typed = typed.filter(|_| arguments.action != super::TAP_ACTION);
    if arguments.front {
        crate::windows_window::bring_to_front();
    }
    super::local::acted_on(arguments.notification, arguments.action, typed);
}

/// Makes the object Windows reports a click to.
#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        interface: *const GUID,
        object: *mut *mut std::ffi::c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let callback: INotificationActivationCallback = Clicks.into();
        // SAFETY: COM passes a valid interface id and out pointer.
        unsafe { callback.query(interface, object) }.ok()
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        // The app decides when it ends, not its last COM client.
        Ok(())
    }
}

#[implement(INotificationActivationCallback)]
struct Clicks;

impl INotificationActivationCallback_Impl for Clicks_Impl {
    fn Activate(
        &self,
        _app_id: &PCWSTR,
        arguments: &PCWSTR,
        data: *const NOTIFICATION_USER_INPUT_DATA,
        count: u32,
    ) -> windows::core::Result<()> {
        // SAFETY: Windows passes NUL-terminated strings, and `count` fields
        // that live for the length of the call.
        let (arguments, fields) = unsafe {
            let fields: &[NOTIFICATION_USER_INPUT_DATA] = if data.is_null() {
                &[]
            } else {
                std::slice::from_raw_parts(data, count as usize)
            };
            let fields: HashMap<String, String> = fields
                .iter()
                .filter_map(|field| {
                    Some((field.Key.to_string().ok()?, field.Value.to_string().ok()?))
                })
                .collect();
            (arguments.to_string().unwrap_or_default(), fields)
        };
        clicked(&arguments, |field| fields.get(field).cloned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(xml: &str) -> XmlDocument {
        let document = XmlDocument::new().expect("an XML document");
        document.LoadXml(&HSTRING::from(xml)).expect("valid XML");
        document
    }

    fn attribute(document: &XmlDocument, path: &str) -> String {
        document
            .SelectSingleNode(&HSTRING::from(path))
            .and_then(|node| node.InnerText())
            .expect("the node")
            .to_string()
    }

    #[test]
    fn a_toast_carries_its_notification_through_windows_own_parser() {
        let mut notification = Notification::new(7, "Tee <time> & \"more\"")
            .body("Hole 1\nPine's \u{1}月の光")
            .extra("route", "/games/7?a=1&b=2");
        notification.silent = true;
        let carried = super::super::local::delivered(&notification);
        let buttons = [
            Action {
                id: "reply".into(),
                title: "Reply".into(),
                input: true,
                input_placeholder: Some("Say \"hi\"".into()),
                ..Action::default()
            },
            Action {
                id: "open".into(),
                title: "Open".into(),
                foreground: true,
                ..Action::default()
            },
        ];
        let document = parse(&toast_xml("k1", &notification, &carried, &buttons));

        assert_eq!(attribute(&document, "//text[1]"), notification.title);
        let launch: Arguments =
            serde_json::from_str(&attribute(&document, "/toast/@launch")).expect("arguments");
        assert_eq!(launch.action, super::super::TAP_ACTION);
        assert!(launch.front);
        assert_eq!(launch.notification, carried);
        let reply: Arguments =
            serde_json::from_str(&attribute(&document, "//action[1]/@arguments")).expect("reply");
        assert_eq!((reply.action.as_str(), reply.front), ("reply", false));
        let open: Arguments =
            serde_json::from_str(&attribute(&document, "//action[2]/@arguments")).expect("open");
        assert_eq!((open.action.as_str(), open.front), ("open", true));
        // The reply's button is tied to its field.
        assert_eq!(
            attribute(&document, "//input/@id"),
            attribute(&document, "//action[1]/@hint-inputId")
        );
        assert_eq!(attribute(&document, "//audio/@silent"), "true");
    }

    #[test]
    fn the_app_keeps_one_class_id_and_apps_do_not_share_one() {
        assert_eq!(app_id(Some("G3 Tech"), "big dill"), "G3Tech.bigdill");
        assert_eq!(app_id(None, "月"), "app");
        // Written to users' registries: it must never change.
        assert_eq!(
            format!("{:?}", class_id("g3-toast-probe")),
            "068FDC98-0A2A-84F6-81D1-82E257A85AFA"
        );
        assert_ne!(class_id("G3Tech.tally"), class_id("G3Tech.tawny"));
    }
}
