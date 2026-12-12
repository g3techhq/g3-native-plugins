//! Over-the-air pages for a hosted app (the Dioxus fork's hosted mode): a new
//! web build for the page, without a new app. A release lists them under
//! `pages`, one per platform, signed with the same key as the app's builds.
//!
//! A check looks for one after the app's own update. A page this host can run
//! (same page-host protocol, `host_min` met, newer than what it serves) is
//! downloaded, verified and handed to `dioxus::hosted::pages`, which serves it
//! from the next launch and drops it again if it never comes up. Nothing asks
//! the user: the page is the app's content, as a deploy is on the web.

use super::release::{self, Candidate};
use super::{Update, UpdaterConfig, engine, platform};
use dioxus::hosted::pages;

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
    let Some(page) = release::choose_page(
        &body,
        key.target,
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
