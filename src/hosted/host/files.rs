//! Files the page hands over: the body streams into the folder the native
//! sheet reads from, and how it ended goes back down the event stream.

use super::{PoisonError, StatusCode, Value, json, watcher};
use crate::file_sharing::{Action, FileOutcome, Staged, hand_over, safe_file_name, safe_mime};
use axum::{
    body::Body,
    extract::{Path, Query},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;

/// Answers a page may still be missing. One sheet is open at a time.
const REPEATED: usize = 8;

#[derive(serde::Deserialize)]
pub(super) struct Request {
    id: String,
    name: String,
    mime: String,
    /// A file already on this device, instead of a body: whatever the app can
    /// read, its private files included. `dioxus-hosted` lets only the app's
    /// own page reach these routes (its per-launch cookie, host and origin),
    /// and that page's `#[host]` functions can read as much.
    path: Option<String>,
}

pub(super) async fn share_or_save(
    Path(action): Path<String>,
    Query(request): Query<Request>,
    body: Body,
) -> Response {
    let action = match action.as_str() {
        "share" => Action::Share,
        "save" => Action::Save,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    match receive(action, &request, body).await {
        Ok(staged) => {
            tokio::spawn(async move {
                let outcome = hand_over(action, staged).await;
                store(request.id, &outcome);
            });
            StatusCode::ACCEPTED.into_response()
        }
        Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, error).into_response(),
    }
}

/// The page made the name and the type safe already; it is not taken at its
/// word, since the name becomes a path here.
async fn receive(action: Action, request: &Request, body: Body) -> Result<Staged, String> {
    let mut staged = Staged::new(&safe_file_name(&request.name), &safe_mime(&request.mime))?;
    if let Some(path) = &request.path {
        staged.copy_from(std::path::Path::new(path))?;
        return Ok(staged);
    }
    let mut chunks = body.into_data_stream();
    while let Some(chunk) = chunks.next().await {
        // Cut off half way: better no file than half of one.
        let chunk = chunk.map_err(|_| action.failed().to_string())?;
        staged.write(&chunk)?;
    }
    Ok(staged)
}

fn store(id: String, outcome: &Result<FileOutcome, String>) {
    let answer = match outcome {
        Ok(outcome) => json!(outcome.as_str()),
        Err(error) => json!({ "error": error }),
    };
    let watcher = watcher();
    {
        let mut files = watcher.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.push_back((id, answer));
        if files.len() > REPEATED {
            files.pop_front();
        }
    }
    watcher.changed.send_modify(|version| *version += 1);
}

/// The last answers by request id, for the event stream.
pub(super) fn ended() -> Value {
    let files = watcher()
        .files
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Value::Object(files.iter().cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::{Action, Body, Request, receive};
    use axum::body::Bytes;

    fn request(name: &str, path: Option<String>) -> Request {
        Request {
            id: "1".into(),
            name: name.into(),
            mime: "application/pdf".into(),
            path,
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a runtime")
            .block_on(future)
    }

    #[test]
    fn twenty_megabytes_arrive_whole() {
        let bytes: Vec<u8> = (0..20 * 1024 * 1024u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        let chunks: Vec<Result<Bytes, std::io::Error>> = bytes
            .chunks(64 * 1024 - 7)
            .map(|chunk| Ok(Bytes::copy_from_slice(chunk)))
            .collect();
        let body = Body::from_stream(futures_util::stream::iter(chunks));
        // The name is made safe here too, whatever the page sent.
        let staged = block_on(receive(Action::Save, &request("../月の光.pdf", None), body))
            .expect("received");
        assert!(staged.path.ends_with("-月の光.pdf"));
        assert!(std::fs::read(&staged.path).expect("readable") == bytes);
    }

    #[test]
    fn a_body_cut_off_half_way_is_a_failure() {
        let chunks = [
            Ok(Bytes::from_static(b"%PDF")),
            Err(std::io::Error::other("gone")),
        ];
        let body = Body::from_stream(futures_util::stream::iter(chunks));
        let error = block_on(receive(Action::Save, &request("a.pdf", None), body)).err();
        assert_eq!(error.as_deref(), Some("Couldn't save the file."));
    }

    #[test]
    fn a_path_on_the_host_needs_no_body() {
        let path = Some(file!().replace('\\', "/"));
        let staged = block_on(receive(
            Action::Share,
            &request("a.rs", path),
            Body::empty(),
        ))
        .expect("copied");
        assert!(std::fs::read_to_string(&staged.path).is_ok_and(|text| text.contains("no_body")));
        let missing = request("a.rs", Some("no/such/file".into()));
        let error = block_on(receive(Action::Share, &missing, Body::empty())).err();
        assert_eq!(
            error.as_deref(),
            Some("The file to export could not be opened.")
        );
    }
}
