use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock, PoisonError};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{AllocAnyThread, define_class, msg_send, sel};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter,
    NSOperationQueue, NSString,
};

/// `kInternetEventClass` and `kAEGetURL` are both 'GURL'; the URL is the
/// event's direct object, `keyDirectObject` ('----').
const GURL: u32 = u32::from_be_bytes(*b"GURL");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

static LINKS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static PREPARED: OnceLock<()> = OnceLock::new();

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "G3NativePluginsUrlHandler"]
    struct UrlHandler;

    impl UrlHandler {
        #[unsafe(method(handleURL:withReply:))]
        fn handle(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let url: Option<Retained<NSAppleEventDescriptor>> =
                unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
            if let Some(url) = url.and_then(|url| url.stringValue()) {
                LINKS
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push_back(url.to_string());
                crate::notify::wake("deep_links", "link");
            }
        }
    }
);

/// Points `GetURL` at the handler, which lives for the process.
fn install() {
    let this = UrlHandler::alloc().set_ivars(());
    let handler: Retained<UrlHandler> = unsafe { msg_send![super(this), init] };
    let manager = NSAppleEventManager::sharedAppleEventManager();
    let _: () = unsafe {
        msg_send![
            &manager,
            setEventHandler: &*handler,
            andSelector: sel!(handleURL:withReply:),
            forEventClass: GURL,
            andEventID: GURL
        ]
    };
    std::mem::forget(handler);
}

/// Installs the handler now, and again as the app finishes launching:
/// AppKit points `GetURL` at its own handler then, and the launch link is
/// sent after. Called from `main`, before `dioxus::launch`, it catches the
/// link that started the app.
pub(super) fn prepare() -> Result<(), String> {
    if PREPARED.set(()).is_err() {
        return Ok(());
    }
    let queue = NSOperationQueue::mainQueue();
    let install_block = RcBlock::new(install);
    // SAFETY: the block runs on the main queue and touches nothing else.
    unsafe { queue.addOperationWithBlock(&install_block) };
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(&NSString::from_str(
                "NSApplicationWillFinishLaunchingNotification",
            )),
            None,
            Some(&queue),
            &RcBlock::new(|_: std::ptr::NonNull<NSNotification>| install()),
        )
    };
    // The centre keeps it for the life of the process.
    std::mem::forget(observer);
    if objc2::MainThreadMarker::new().is_some() {
        install();
    }
    Ok(())
}

pub(super) fn take() -> Result<Option<String>, String> {
    Ok(LINKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pop_front())
}
