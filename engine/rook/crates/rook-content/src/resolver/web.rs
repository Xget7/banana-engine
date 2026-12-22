//! Sending content's web requests (asset delivery, thumbnails) through the
//! host's network (`rook_platform::network`), waiting and trying again
//! while Roblox says to slow down (HTTP 429).

use std::cell::Cell;
use std::time::Duration;

use rook_platform::network::{Request, Response};

use crate::{Failure, FailureKind};

/// Tries per request when Roblox says to slow down.
const TRIES: u32 = 4;

thread_local! {
    static LOCAL_ONLY: Cell<bool> = const { Cell::new(false) };
    /// Whether requests on this thread may come back unanswered
    /// ([`without_blocking`]).
    static MAY_WAIT: Cell<bool> = const { Cell::new(false) };
    /// Whether one did.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

/// The failure of a request whose answer isn't here yet.
const WAITING_MESSAGE: &str = "the answer has not arrived yet";

/// Run `resolve` with requests that don't block: one whose answer isn't
/// here yet is started and fails, and so does every request after it.
/// The flag says whether that happened: what `resolve` returned is then
/// not its answer, and running it again later finds the request
/// answered. Only a host with one thread leaves a request unanswered
/// ([`rook_platform::network::Network::try_send`]).
#[cfg_attr(
    not(target_os = "emscripten"),
    expect(dead_code, reason = "only a host with one thread asks this way")
)]
pub(crate) fn without_blocking<T>(resolve: impl FnOnce() -> T) -> (T, bool) {
    MAY_WAIT.set(true);
    WAITING.set(false);
    let out = resolve();
    MAY_WAIT.set(false);
    (out, WAITING.replace(false))
}

#[cfg_attr(
    target_os = "emscripten",
    expect(dead_code, reason = "a host with one thread has no fetch threads")
)]
pub(crate) fn without_network<T>(resolve: impl FnOnce() -> T) -> Option<T> {
    LOCAL_ONLY.set(true);
    WAITING.set(false);
    let out = resolve();
    LOCAL_ONLY.set(false);
    (!WAITING.replace(false)).then_some(out)
}

pub(super) fn may_ask() -> bool {
    if LOCAL_ONLY.get() {
        WAITING.set(true);
    }
    !LOCAL_ONLY.get()
}

#[cfg(target_os = "emscripten")]
pub(super) fn asynchronous() -> bool {
    MAY_WAIT.get()
}

/// Whether a request on this thread is still waiting for its answer:
/// what was resolved since [`without_blocking`] or [`without_network`]
/// began isn't final.
pub(crate) fn waiting() -> bool {
    WAITING.get()
}

/// The answer, whatever its status; `Err` when none came, or Roblox still
/// said to slow down after [`TRIES`].
pub(super) fn send(request: &Request<'_>) -> Result<Response, Failure> {
    if !may_ask() {
        return Err(Failure::new(FailureKind::Network, WAITING_MESSAGE));
    }
    if MAY_WAIT.get() {
        // After the first unanswered request nothing else is started:
        // what comes next may depend on its answer.
        let answer = if WAITING.get() {
            None
        } else {
            rook_platform::get().network.try_send(request)
        };
        return match answer {
            Some(answer) => answer.map_err(|e| Failure::new(FailureKind::Network, e)),
            None => {
                WAITING.set(true);
                Err(Failure::new(FailureKind::Network, WAITING_MESSAGE))
            }
        };
    }
    for attempt in 1..=TRIES {
        let response = rook_platform::get()
            .network
            .send(request)
            .map_err(|e| Failure::new(FailureKind::Network, e))?;
        if response.status != 429 || attempt == TRIES {
            return Ok(response);
        }
        let wait = response
            .header("retry-after")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1 << attempt)
            .min(30);
        std::thread::sleep(Duration::from_secs(wait));
    }
    unreachable!("the last try returns")
}

/// A failure's kind from an HTTP status (or an error code an API sends in
/// its body).
pub(super) fn failure_kind(code: u64, status: u16) -> FailureKind {
    match code {
        404 | 410 => FailureKind::NotFound,
        401 | 403 | 409 => FailureKind::Forbidden,
        // "Get Assets by AssetVersionId is deprecated" comes as code 0 with
        // HTTP 400.
        _ if status == 400 => FailureKind::Unsupported,
        _ => FailureKind::Network,
    }
}

/// GET `url` and return its body, which must come with HTTP 200 (a CDN's
/// bytes).
pub(super) fn download(url: &str, max_bytes: u64) -> Result<Vec<u8>, Failure> {
    let response = send(&Request {
        method: "GET",
        url,
        headers: &[],
        body: &[],
        max_bytes: max_bytes + 1,
    })?;
    if response.body.len() as u64 > max_bytes {
        Err(Failure::new(
            FailureKind::Invalid,
            format!("larger than {} MB", max_bytes >> 20),
        ))
    } else if response.status == 200 {
        Ok(response.body)
    } else {
        Err(Failure::new(
            failure_kind(u64::from(response.status), response.status),
            format!("HTTP {} from the CDN", response.status),
        ))
    }
}
