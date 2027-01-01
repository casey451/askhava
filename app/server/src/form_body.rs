//! Reads a posted body once, under a size limit, for the layers that check a form first.
//!
//! The request checks need a field of the form before its handler runs, so the body is read here and
//! put back. A body over the limit is a 413. One that stops early or can't be read is a 400, so a
//! dropped upload is never reported as a file that is too big.
//! Requirements: SEC-010, SEC-014, SEC-042.

use axum::body::{Body, Bytes};
use axum::extract::multipart::{Field, MultipartError};
use axum::extract::{DefaultBodyLimit, FromRequest, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;

/// The whole `body` of the request `parts` head, at most `limit` bytes (SEC-010).
///
/// # Errors
///
/// 413 for a body over `limit`, 400 for one that could not be read to its end.
pub(crate) async fn whole_body(
    parts: &Parts,
    body: Body,
    limit: usize,
) -> Result<Bytes, StatusCode> {
    let mut request = Request::from_parts(parts.clone(), body);
    DefaultBodyLimit::max(limit).apply(&mut request);
    Bytes::from_request(request, &())
        .await
        .map_err(|rejection| rejection.status())
}

/// The `next` part of an upload; `None` at its end and once the body broke off, noted by
/// [`broke_off`].
pub(crate) fn still_open<'a>(
    next: Result<Option<Field<'a>>, MultipartError>,
    seen: (&mut bool, &mut bool),
) -> Option<Field<'a>> {
    next.unwrap_or_else(|error| {
        broke_off(&error, seen);
        None
    })
}

/// Marks an upload whose body ended early: `over` past the body limit; for any other reason refused
/// like a part that is not `known`, never called too big (SEC-010, PRIV-025).
pub(crate) fn broke_off(error: &MultipartError, (over, known): (&mut bool, &mut bool)) {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
        *over = true;
    } else if !*over {
        *known = false;
    }
}

#[cfg(test)]
mod tests {
    //! The two refusals of a posted body are told apart.

    use axum::Router;
    use axum::body::{Body, Bytes};
    use axum::extract::Request;
    use axum::http::StatusCode;
    use axum::routing::post;
    use tokio::io::AsyncWriteExt;
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::mpsc;

    use super::whole_body;

    const LIMIT: usize = 4;

    async fn read(request: Request) -> Result<Bytes, StatusCode> {
        let (parts, body) = request.into_parts();
        whole_body(&parts, body, LIMIT).await
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_413() {
        let fits = read(Request::new(Body::from("four"))).await;
        assert_eq!(fits, Ok(Bytes::from("four")));
        let over = read(Request::new(Body::from("fives"))).await;
        assert_eq!(over, Err(StatusCode::PAYLOAD_TOO_LARGE));
    }

    /// A real connection that promises four bytes, sends two and closes.
    #[tokio::test]
    async fn a_body_cut_off_on_the_way_is_400() {
        let (send, mut got) = mpsc::unbounded_channel();
        let app = Router::new().route(
            "/",
            post(move |request: Request| async move {
                send.send(read(request).await).expect("open");
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("port");
        let address = listener.local_addr().expect("address");
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        let mut client = TcpStream::connect(address).await.expect("connect");
        client
            .write_all(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\n\r\nab")
            .await
            .expect("write");
        client.shutdown().await.expect("close");
        assert_eq!(got.recv().await, Some(Err(StatusCode::BAD_REQUEST)));
        server.abort();
    }
}
