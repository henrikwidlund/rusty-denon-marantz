//! The HTTP client against a fake receiver.

#![cfg(feature = "http")]
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/local.rs"]
mod local;

use std::time::{Duration, Instant};

use bytes::Bytes;
use common::{CLOSED_PORT, Fake, Reply, is_refused, test_http_config};
use denon_marantz::{Error, HttpClient, HttpConfig, Pacing};
use tokio::task::JoinHandle;

fn fake_client(fake: &Fake, config: HttpConfig) -> HttpClient {
    HttpClient::new("127.0.0.1", fake.port, config).unwrap()
}

#[tokio::test]
async fn get_returns_the_body() {
    let fake = Fake::start(|_| Reply::Body(b"<rx/>".to_vec())).await;
    let body = fake_client(&fake, test_http_config())
        .get("/goform/Deviceinfo.xml")
        .await
        .unwrap();
    assert_eq!(&body[..], b"<rx/>");
    let seen = fake.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("GET", "/goform/Deviceinfo.xml")
    );
}

#[tokio::test]
async fn post_sends_the_body() {
    let fake = Fake::start(|seen| Reply::Body(seen.body.clone())).await;
    let sent = Bytes::from_static(b"<tx><cmd id=\"1\">GetECO</cmd></tx>");
    let body = fake_client(&fake, test_http_config())
        .post("/goform/AppCommand.xml", sent.clone())
        .await
        .unwrap();
    assert_eq!(body, sent);
    let seen = fake.requests();
    assert_eq!(seen[0].method, "POST");
    assert_eq!(seen[0].body, sent.to_vec());
}

#[tokio::test]
async fn query_in_the_path_is_sent() {
    let fake = Fake::start(|_| Reply::Body(Vec::new())).await;
    fake_client(&fake, test_http_config())
        .get("/goform/formMainZone_MainZoneXml.xml?ZoneName=ZONE2")
        .await
        .unwrap();
    assert_eq!(
        fake.requests()[0].path,
        "/goform/formMainZone_MainZoneXml.xml?ZoneName=ZONE2"
    );
}

#[tokio::test]
async fn connections_are_reused() {
    let fake = Fake::start(|_| Reply::Body(b"x".to_vec())).await;
    let client = fake_client(&fake, test_http_config());
    for _ in 0..4 {
        client.get("/a").await.unwrap();
    }
    assert_eq!(fake.requests().len(), 4);
    assert_eq!(fake.connection_count(), 1);
}

#[tokio::test]
async fn error_status_is_an_error() {
    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/forbidden" => Reply::Status(403),
        "/redirect" => Reply::Status(302),
        _ => Reply::Status(404),
    })
    .await;
    let client = fake_client(&fake, test_http_config());
    let error = client.get("/missing").await.unwrap_err();
    assert!(
        matches!(error, Error::Status { status: 404, .. }),
        "{error:?}"
    );
    assert!(error.is_status() && !error.is_forbidden());
    assert!(
        error.to_string().contains("GET http://127.0.0.1:"),
        "{error}"
    );
    assert!(error.to_string().contains("/missing"), "{error}");

    let error = client.get("/forbidden").await.unwrap_err();
    assert!(error.is_forbidden() && error.is_status(), "{error:?}");

    // Redirects are not followed.
    let error = client.get("/redirect").await.unwrap_err();
    assert!(
        matches!(error, Error::Status { status: 302, .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn silence_is_a_timeout() {
    let fake = Fake::start(|_| Reply::Hang).await;
    let started = Instant::now();
    let error = fake_client(&fake, test_http_config())
        .get("/slow")
        .await
        .unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(error.request().unwrap().contains("/slow"));
}

#[tokio::test]
async fn a_connection_closed_before_the_answer_is_a_network_error() {
    let fake = Fake::start(|_| Reply::Close).await;
    let error = fake_client(&fake, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(error.is_network(), "{error:?}");
    assert!(error.is_unreachable());
}

#[tokio::test]
async fn garbage_is_an_invalid_response() {
    let fake = Fake::start(|_| Reply::Raw(b"this is not http\r\n\r\n".to_vec())).await;
    let error = fake_client(&fake, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(error.is_invalid_response(), "{error:?}");
}

#[tokio::test]
async fn a_body_that_ends_early_is_a_network_error() {
    // The head promises 100 bytes, and the connection ends after 5.
    let fake = Fake::start(|_| {
        Reply::Raw(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort".to_vec())
    })
    .await;
    let error = fake_client(&fake, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(error.is_network(), "{error:?}");
    assert!(error.is_unreachable());
}

#[tokio::test]
async fn a_forbidden_page_is_its_own_error() {
    let fake = Fake::start(|_| Reply::Status(403)).await;
    let error = fake_client(&fake, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Forbidden { .. }), "{error:?}");
    assert!(error.is_status());
    assert!(!error.is_unreachable());
}

#[tokio::test]
async fn refused_connection_is_a_network_error() {
    let client = HttpClient::new("127.0.0.1", CLOSED_PORT, test_http_config()).unwrap();
    let error = client.get("/x").await.unwrap_err();
    assert!(is_refused(&error), "{error:?}");
}

#[tokio::test]
async fn large_answers_are_refused() {
    let fake = Fake::start(|_| Reply::Body(vec![b'a'; 2000])).await;
    let mut small = test_http_config();
    small.max_response_bytes = 1000;
    let error = fake_client(&fake, small).get("/big").await.unwrap_err();
    assert!(
        matches!(error, Error::ResponseTooLarge { limit: 1000, .. }),
        "{error:?}"
    );
    assert!(error.is_invalid_response());

    let mut ok = test_http_config();
    ok.max_response_bytes = 2000;
    assert_eq!(
        fake_client(&fake, ok).get("/big").await.unwrap().len(),
        2000
    );
}

#[tokio::test]
async fn requests_are_spaced_by_the_pacer() {
    let fake = Fake::start(|_| Reply::Body(Vec::new())).await;
    let mut paced = test_http_config();
    paced.pacing = Pacing::Fixed {
        interval: Duration::from_millis(100),
    };
    let client = fake_client(&fake, paced);
    let started = Instant::now();
    for _ in 0..4 {
        client.get("/x").await.unwrap();
    }
    assert!(
        started.elapsed() >= Duration::from_millis(300),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn invalid_host_and_path_are_errors() {
    assert!(matches!(
        HttpClient::new("bad host", 80, test_http_config()),
        Err(Error::InvalidRequest(text)) if text.starts_with(r#"host "bad host": "#)
    ));
    let fake = Fake::start(|_| Reply::Body(Vec::new())).await;
    let error = fake_client(&fake, test_http_config())
        .get("no slash \n")
        .await
        .unwrap_err();
    assert!(
        matches!(
            &error,
            Error::InvalidRequest(text) if text.starts_with(r#"path "no slash \n": "#)
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn ipv6_hosts_are_accepted() {
    let client = HttpClient::new("::1", 8080, test_http_config()).unwrap();
    assert_eq!(client.authority(), "[::1]:8080");
    let client = HttpClient::new("[::1]", 80, test_http_config()).unwrap();
    assert_eq!(client.authority(), "[::1]:80");
    assert_eq!(
        HttpClient::new("denon.local", 80, test_http_config())
            .unwrap()
            .authority(),
        "denon.local:80"
    );
}

#[tokio::test]
async fn parsed_answers() {
    use denon_marantz_proto::DeviceInfo;

    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/html" => Reply::Body(b"<html><body>Form is not defined</body></html>".to_vec()),
        _ => Reply::Body(b"<Device_Info><ModelName>AVR-X1</ModelName></Device_Info>".to_vec()),
    })
    .await;
    let client = fake_client(&fake, test_http_config());
    let parse = |body: &[u8]| {
        DeviceInfo::parse(body).map(|info| info.model_name.map(std::borrow::Cow::into_owned))
    };

    assert_eq!(
        client.get_parsed("/info", parse).await.unwrap().as_deref(),
        Some("AVR-X1")
    );

    let error = client.get_parsed("/html", parse).await.unwrap_err();
    assert!(matches!(error, Error::Protocol { .. }), "{error:?}");
    assert!(error.is_invalid_response());
    assert!(
        error.to_string().contains("GET http://127.0.0.1:"),
        "{error}"
    );
    assert!(error.to_string().contains("/html"), "{error}");

    // Errors of the request come before the parser.
    let closed = Fake::start(|_| Reply::Status(404)).await;
    let error = fake_client(&closed, test_http_config())
        .get_parsed("/info", parse)
        .await
        .unwrap_err();
    assert!(error.is_status(), "{error:?}");
}

#[tokio::test]
async fn parsed_post_answers() {
    let fake = Fake::start(|seen| Reply::Body(seen.body.clone())).await;
    let length = fake_client(&fake, test_http_config())
        .post_parsed(
            "/goform/AppCommand.xml",
            Bytes::from_static(b"<tx/>"),
            |body| Ok(body.len()),
        )
        .await
        .unwrap();
    assert_eq!(length, 5);
    let error = fake_client(&fake, test_http_config())
        .post_parsed(
            "/goform/AppCommand.xml",
            Bytes::from_static(b"<tx"),
            |body| denon_marantz_proto::appcommand::Response::parse(body, 1).map(|_| ()),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Protocol { .. }), "{error:?}");
    assert!(error.to_string().contains("POST http://"), "{error}");
}

/// Tries to build a connection again within `connect_retry`. On Windows a
/// refused connection is reported after about two seconds, so a short
/// connect timeout ends each try sooner there.
fn retrying(connect_retry: Duration) -> HttpConfig {
    let mut config = test_http_config();
    config.connect_timeout = Duration::from_millis(100);
    config.request_timeout = Duration::from_secs(3);
    config.connect_retry = connect_retry;
    config
}

/// Returns a port that accepts no connection until `delay` has passed, then
/// answers one request with `ok`. The port stays bound the whole time, so no
/// other test can take it. Before `delay`, Linux and Windows refuse a
/// connection and macOS lets it time out. The test ends with [`answered`]
/// on the task.
fn answer_later(delay: Duration) -> (u16, JoinHandle<()>) {
    let socket = common::free_socket(common::LOOPBACK);
    let port = socket.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        let listener = socket.listen(1).unwrap();
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0_u8; 1024];
        let _ = tokio::io::AsyncReadExt::read(&mut socket, &mut buffer).await;
        #[expect(clippy::disallowed_methods, reason = "fake receiver")]
        tokio::io::AsyncWriteExt::write_all(
            &mut socket,
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
        )
        .await
        .unwrap();
    });
    (port, task)
}

/// Waits for the task of [`answer_later`]. Fails the test if the task
/// panicked or does not end within [`WAIT_LIMIT`](common::WAIT_LIMIT).
async fn answered(task: JoinHandle<()>) {
    tokio::time::timeout(common::WAIT_LIMIT, task)
        .await
        .expect("the fake did not end")
        .unwrap();
}

#[tokio::test]
async fn a_connection_that_cannot_be_built_is_tried_again() {
    let (port, task) = answer_later(Duration::from_millis(200));
    let client = HttpClient::new("127.0.0.1", port, retrying(Duration::from_secs(2))).unwrap();
    assert_eq!(&client.get("/x").await.unwrap()[..], b"ok");
    answered(task).await;
}

#[tokio::test]
async fn without_connect_retry_a_connection_is_tried_once() {
    let client = HttpClient::new("127.0.0.1", CLOSED_PORT, retrying(Duration::ZERO)).unwrap();
    let started = Instant::now();
    let error = client.get("/x").await.unwrap_err();
    assert!(error.is_not_sent(), "{error:?}");
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_millis(300), "{elapsed:?}");
}

#[tokio::test]
async fn connect_retry_ends_at_its_limit() {
    let client = HttpClient::new(
        "127.0.0.1",
        CLOSED_PORT,
        retrying(Duration::from_millis(300)),
    )
    .unwrap();
    let started = Instant::now();
    let error = client.get("/x").await.unwrap_err();
    assert!(error.is_not_sent(), "{error:?}");
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(150), "{elapsed:?}");
    // The last try can start just before the limit and take the connect
    // timeout.
    assert!(elapsed < Duration::from_millis(800), "{elapsed:?}");
}

#[tokio::test]
async fn a_request_that_was_sent_is_not_sent_again() {
    let fake = Fake::start(|_| Reply::Close).await;
    let error = fake_client(&fake, retrying(Duration::from_secs(2)))
        .post("/goform/AppCommand.xml", Bytes::from_static(b"<tx/>"))
        .await
        .unwrap_err();
    // Another try can work, but the client does not make it.
    assert!(error.is_unreachable(), "{error:?}");
    assert_eq!(fake.requests().len(), 1);
}

#[tokio::test]
async fn a_connect_retry_without_end_works() {
    let (port, task) = answer_later(Duration::from_millis(100));
    let client = HttpClient::new("127.0.0.1", port, retrying(Duration::MAX)).unwrap();
    assert_eq!(&client.get("/x").await.unwrap()[..], b"ok");
    answered(task).await;
}

#[tokio::test]
async fn only_a_connection_that_was_not_opened_is_not_sent() {
    let refused = HttpClient::new("127.0.0.1", CLOSED_PORT, retrying(Duration::ZERO))
        .unwrap()
        .get("/x")
        .await
        .unwrap_err();
    assert!(refused.is_not_sent(), "{refused:?}");
    let closed = Fake::start(|_| Reply::Close).await;
    let error = fake_client(&closed, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(!error.is_not_sent(), "{error:?}");
    let silent = Fake::start(|_| Reply::Hang).await;
    let error = fake_client(&silent, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    assert!(error.is_timeout() && !error.is_not_sent(), "{error:?}");
}

#[tokio::test]
async fn a_panic_in_a_task_of_the_fake_fails_its_drop() {
    let fake = Fake::start(|_| panic!("the handler fails")).await;
    fake_client(&fake, test_http_config())
        .get("/x")
        .await
        .unwrap_err();
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(fake)));
    assert!(
        dropped.is_err_and(|panic| common::is_task_panic(&*panic)),
        "the fake did not see the panic"
    );
}
