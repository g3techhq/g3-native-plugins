//! Over-the-air pages for a hosted app (the Dioxus fork's hosted mode): a new
//! web build for the page, without a new app. A release lists them under
//! `pages`, one per platform, signed with the same key as the app's builds.
//!
//! A check looks for one after the app's own update. A page this host can run
//! (same page-host protocol, `host_min` met, newer than what it serves) is
//! downloaded, verified and handed to `dioxus::hosted::pages`, which serves it
//! from the next launch and drops it again if it never comes up. Nothing asks
//! the user: the page is the app's content, as a deploy is on the web.

use std::sync::Mutex;

use super::release::{self, Candidate};
use super::{Update, UpdaterConfig, engine, platform};
use dioxus::hosted::pages;

/// [`refresh`], one at a time, with the outcome logged: a launch-time check
/// and one after an update check can overlap, and two installs must not.
pub(super) fn refresh_and_report(config: &UpdaterConfig) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    match platform::Native::new().and_then(|native| refresh(config, &native)) {
        Ok(Some(version)) => eprintln!("g3 updater: page {version} installed for the next launch"),
        Ok(None) => {}
        Err(error) => eprintln!("g3 updater: page update failed: {error}"),
    }
}

/// Install the page the release offers this host, if any. Returns the version
/// installed for the next launch.
pub(super) fn refresh(
    config: &UpdaterConfig,
    native: &platform::Native,
) -> Result<Option<String>, String> {
    if !pages::supported() {
        return Ok(None);
    }
    let key = platform::Native::key();
    let data = native.data_dir()?;
    let Some(body) = engine::release_body(config, &key, native, &data.join("page-check"))? else {
        return Ok(None);
    };
    let installed = pages::installed();
    let page_key = match &config.page_variant {
        Some(variant) => format!("{}-{variant}", key.target),
        None => key.target.to_string(),
    };
    let Some(page) = release::choose_page(
        &body,
        &page_key,
        &config.current_version,
        pages::ABI,
        installed.as_deref(),
        &pages::rejected(),
    )?
    else {
        return Ok(None);
    };
    let candidate = Candidate {
        update: Update {
            version: page.version.clone(),
            current_version: config.current_version.clone(),
            notes: None,
            pub_date: None,
            store: false,
        },
        url: page.url,
        signature: Some(page.signature),
        installer: None,
    };
    let directory = data.join("page");
    let installed = engine::fetch(&candidate, config, native, &directory, &mut |_, _| {})
        .and_then(|file| pages::install(&page.version, &file));
    let _ = std::fs::remove_dir_all(&directory);
    installed.map(|()| Some(page.version))
}
