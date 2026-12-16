use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::sync::{Mutex, OnceLock, PoisonError};

use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};

static LINKS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static PREPARED: OnceLock<()> = OnceLock::new();

fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "app".into())
}

fn socket_name() -> String {
    format!("g3-deep-links-{}.sock", app_name())
}

/// The URL among the process's arguments: the OS passes it as one.
fn launch_link() -> Option<String> {
    std::env::args().skip(1).find(|arg| {
        arg.split_once("://").is_some_and(|(scheme, _)| {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
    })
}

fn push(link: String) {
    LINKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push_back(link);
    crate::notify::wake("deep_links", "link");
}

pub(super) fn take() -> Result<Option<String>, String> {
    Ok(LINKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pop_front())
}

/// Become the app's one running instance, or hand the link to it and exit.
pub(super) fn prepare() -> Result<(), String> {
    if PREPARED.set(()).is_err() {
        return Ok(());
    }
    let link = launch_link();
    let name = socket_name();
    let ns = name
        .as_str()
        .to_ns_name::<GenericNamespaced>()
        .map_err(|error| format!("Deep links: bad socket name: {error}"))?;
    match ListenerOptions::new().name(ns).create_sync() {
        Ok(listener) => {
            if let Some(link) = link {
                push(link);
            }
            std::thread::Builder::new()
                .name("g3-deep-links".into())
                .spawn(move || {
                    for connection in listener.incoming().flatten() {
                        let mut line = String::new();
                        if BufReader::new(connection).read_line(&mut line).is_ok() {
                            let line = line.trim();
                            if !line.is_empty() {
                                push(line.to_string());
                            }
                        }
                    }
                })
                .map_err(|error| format!("Deep links: could not listen: {error}"))?;
            Ok(())
        }
        // Taken by a running instance. Windows says so as "access denied"
        // for a pipe that already exists, Unix as "address in use".
        Err(listen_error) => {
            let ns = name
                .as_str()
                .to_ns_name::<GenericNamespaced>()
                .map_err(|error| format!("Deep links: bad socket name: {error}"))?;
            match Stream::connect(ns) {
                // Another instance runs: give it the link, and leave.
                Ok(mut stream) => {
                    if let Some(link) = link {
                        let _ = writeln!(stream, "{link}");
                        let _ = stream.flush();
                    }
                    std::process::exit(0);
                }
                // A stale socket from an instance that is gone: carry on
                // alone, with this launch's link.
                Err(_) if listen_error.kind() == std::io::ErrorKind::AddrInUse => {
                    if let Some(link) = link {
                        push(link);
                    }
                    Ok(())
                }
                Err(_) => Err(format!("Deep links: could not listen: {listen_error}")),
            }
        }
    }
}

/// Tell the desktop to open `schemes` with this executable.
#[cfg(windows)]
pub(super) fn register(schemes: &[&str]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let command = format!("\"{}\" \"%1\"", exe.display());
    for scheme in schemes {
        let base = format!(r"Software\Classes\{scheme}");
        set_value(&base, "", &format!("URL:{scheme}"))?;
        set_value(&base, "URL Protocol", "")?;
        set_value(&format!(r"{base}\shell\open\command"), "", &command)?;
    }
    Ok(())
}

#[cfg(windows)]
fn set_value(key: &str, name: &str, value: &str) -> Result<(), String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::HSTRING;

    let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the data is the NUL-terminated UTF-16 value, `wide.len() * 2`
    // bytes long; the key is created if it does not exist.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        )
    };
    if set.is_err() {
        return Err(format!("Could not register {key}: {set:?}"));
    }
    Ok(())
}

/// A `.desktop` entry naming this executable as the handler, made the
/// default with `xdg-mime`.
#[cfg(target_os = "linux")]
pub(super) fn register(schemes: &[&str]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = app_name();
    let dir = dirs::data_dir()
        .ok_or("This system has no data folder")?
        .join("applications");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file = format!("{name}-links.desktop");
    let mimes: String = schemes
        .iter()
        .map(|scheme| format!("x-scheme-handler/{scheme};"))
        .collect();
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{}\" %u\nNoDisplay=true\nMimeType={mimes}\n",
        exe.display()
    );
    std::fs::write(dir.join(&file), entry).map_err(|error| error.to_string())?;
    for scheme in schemes {
        let _ = std::process::Command::new("xdg-mime")
            .args(["default", &file, &format!("x-scheme-handler/{scheme}")])
            .status();
    }
    Ok(())
}
