//! TCP connections and their socket options.

use std::io;
use std::time::Duration;

use socket2::{SockRef, TcpKeepalive};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

/// Why a connection could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// The connection was not open within the time limit.
    #[error("connect timed out")]
    Timeout,
    /// Opening the connection failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Opens a TCP connection to `host`. Turns off Nagle's algorithm and turns on
/// keepalive.
pub async fn connect(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, ConnectError> {
    #[expect(
        clippy::disallowed_methods,
        reason = "this is the one place that connects"
    )]
    let stream = tokio::time::timeout(timeout, TcpStream::connect((host, port)))
        .await
        .map_err(|_| ConnectError::Timeout)??;
    configure(&stream);
    Ok(stream)
}

/// Writes and flushes all of `bytes`. Fails with
/// [`io::ErrorKind::TimedOut`] if the device does not read them within
/// `timeout`.
pub async fn write_all<W: AsyncWrite + Unpin>(
    writer: &mut W,
    bytes: &[u8],
    timeout: Duration,
) -> io::Result<()> {
    let write = async {
        #[expect(
            clippy::disallowed_methods,
            reason = "this is the write with a time limit"
        )]
        writer.write_all(bytes).await?;
        writer.flush().await
    };
    tokio::time::timeout(timeout, write)
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

/// Longest time that [`close`] waits for the device to close its side.
pub const CLOSE_LIMIT: Duration = Duration::from_secs(1);

/// Closes the connection so that the device does not lose sent data.
///
/// Shuts down the write side, then reads and drops data until the device
/// closes its side, a read fails, or [`CLOSE_LIMIT`] ends. A socket that is
/// closed while it has unread data sends a reset, and the device can then lose
/// data that it has not read yet.
pub async fn close<S: AsyncRead + AsyncWrite + Unpin>(mut stream: S) {
    let drain = async {
        let mut buffer = [0_u8; 512];
        // The reads below also stop on an error.
        #[expect(
            clippy::disallowed_methods,
            reason = "this is the close with a time limit"
        )]
        let _ = stream.shutdown().await;
        while stream.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
    };
    let _ = tokio::time::timeout(CLOSE_LIMIT, drain).await;
}

#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(
        target_arch = "mips",
        target_arch = "mips32r6",
        target_arch = "mips64",
        target_arch = "mips64r6"
    )
))]
const HOST_DOWN: Option<i32> = Some(147);
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    any(target_arch = "sparc", target_arch = "sparc64")
))]
const HOST_DOWN: Option<i32> = Some(64);
#[cfg(any(
    all(
        any(target_os = "linux", target_os = "android"),
        not(any(
            target_arch = "mips",
            target_arch = "mips32r6",
            target_arch = "mips64",
            target_arch = "mips64r6",
            target_arch = "sparc",
            target_arch = "sparc64"
        ))
    ),
    target_os = "fuchsia"
))]
const HOST_DOWN: Option<i32> = Some(112);
#[cfg(any(
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
const HOST_DOWN: Option<i32> = Some(64);
#[cfg(any(target_os = "illumos", target_os = "solaris"))]
const HOST_DOWN: Option<i32> = Some(147);
#[cfg(windows)]
const HOST_DOWN: Option<i32> = Some(10064);
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "fuchsia",
    target_vendor = "apple",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "illumos",
    target_os = "solaris",
    windows
)))]
const HOST_DOWN: Option<i32> = None;

/// `EHOSTDOWN` of the target (`WSAEHOSTDOWN` on Windows), `None` if the
/// target has no such error. std has no [`io::ErrorKind`] for it.
pub const EHOSTDOWN: Option<i32> = HOST_DOWN;

/// True if the error says that the host is down (`EHOSTDOWN`), for example
/// asleep.
#[must_use]
pub fn is_host_down(error: &io::Error) -> bool {
    EHOSTDOWN.is_some() && error.raw_os_error() == EHOSTDOWN
}

/// Idle time before the first keepalive probe.
const KEEPALIVE_TIME: Duration = Duration::from_secs(10);
/// Time that sent data can wait for an acknowledgement before the connection
/// fails. Keepalive probes do not run while sent data waits.
#[cfg(any(target_os = "linux", target_os = "android"))]
const USER_TIMEOUT: Duration = Duration::from_secs(25);

/// Turns off Nagle's algorithm and turns on keepalive. On most systems,
/// keepalive finds a device that is gone without closing the connection, for
/// example after a power loss, in about 25 s. While sent data waits for an
/// acknowledgement, keepalive may not run. On Linux and Android, a send time
/// limit then finds the device in about 25 s. Options that the system refuses
/// are skipped.
fn configure(stream: &TcpStream) {
    // Commands are short. Do not wait to fill a packet.
    let _ = stream.set_nodelay(true);
    let socket = SockRef::from(stream);
    let _ = socket.set_tcp_keepalive(&with_probes(TcpKeepalive::new().with_time(KEEPALIVE_TIME)));
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let _ = socket.set_tcp_user_timeout(Some(USER_TIMEOUT));
}

/// Sends a probe every 5 s after the idle time, and fails after 3 probes
/// without an answer.
#[cfg(any(
    target_os = "android",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "fuchsia",
    target_os = "illumos",
    target_os = "ios",
    target_os = "linux",
    target_os = "macos",
    target_os = "netbsd",
    target_os = "tvos",
    target_os = "visionos",
    target_os = "watchos",
    target_os = "windows",
))]
const fn with_probes(keepalive: TcpKeepalive) -> TcpKeepalive {
    keepalive
        .with_interval(Duration::from_secs(5))
        .with_retries(3)
}

/// Keeps the probe values of the system. This system has no options for them.
#[cfg(not(any(
    target_os = "android",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "fuchsia",
    target_os = "illumos",
    target_os = "ios",
    target_os = "linux",
    target_os = "macos",
    target_os = "netbsd",
    target_os = "tvos",
    target_os = "visionos",
    target_os = "watchos",
    target_os = "windows",
)))]
const fn with_probes(keepalive: TcpKeepalive) -> TcpKeepalive {
    keepalive
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn connect_sets_options_and_gives_the_io_error() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let stream = connect("127.0.0.1", port, Duration::from_secs(5))
            .await
            .unwrap();
        assert!(stream.nodelay().unwrap());
        // Port 0 cannot be connected to.
        let error = connect("127.0.0.1", 0, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(matches!(error, ConnectError::Io(_)), "{error:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn write_all_times_out_when_the_device_does_not_read() {
        let (mut client, _device) = tokio::io::duplex(4);
        let start = tokio::time::Instant::now();
        let limit = Duration::from_secs(1);
        // Own limit: stops the test if `write_all` has no time limit.
        let error = tokio::time::timeout(limit * 2, write_all(&mut client, b"PWON\rMV50\r", limit))
            .await
            .expect("write_all did not stop at its limit")
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(start.elapsed(), limit);
    }

    #[tokio::test]
    async fn write_all_writes_all_bytes() {
        let (mut client, mut device) = tokio::io::duplex(4);
        let read = tokio::spawn(async move {
            let mut bytes = Vec::new();
            device.read_to_end(&mut bytes).await.unwrap();
            bytes
        });
        write_all(&mut client, b"PWON\rMV50\r", Duration::from_secs(1))
            .await
            .unwrap();
        drop(client);
        assert_eq!(read.await.unwrap(), b"PWON\rMV50\r");
    }

    #[tokio::test]
    async fn close_reads_until_the_device_closes() {
        let (client, mut device) = tokio::io::duplex(64);
        let device = tokio::spawn(async move {
            // More data than the buffer holds: the write ends only if the
            // client reads.
            #[expect(clippy::disallowed_methods, reason = "fake device")]
            device.write_all(&[b'x'; 200]).await.unwrap();
            let mut bytes = Vec::new();
            // Ends when the client shuts down its write side.
            device.read_to_end(&mut bytes).await.unwrap();
        });
        tokio::time::timeout(CLOSE_LIMIT / 2, close(client))
            .await
            .unwrap();
        device.await.unwrap();
    }

    #[test]
    fn close_limit_is_one_second() {
        // The docs of `Avr::telnet_connect`, `Avr::telnet_disconnect`,
        // `Avr::heos_disconnect`, `Heos::close`, `Heos::is_shut_down`,
        // `Drop for Heos` and `probe_tuner` say one second. So do README.md
        // (`### Close` and the `Heos::close` item) and docs/ARCHITECTURE.md
        // (`CLOSE_LIMIT` (1 s)).
        assert_eq!(CLOSE_LIMIT, Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn close_stops_at_the_limit() {
        let (client, _device) = tokio::io::duplex(64);
        let start = tokio::time::Instant::now();
        // Own limit: stops the test if `close` has no time limit.
        tokio::time::timeout(CLOSE_LIMIT * 2, close(client))
            .await
            .expect("close did not stop at its limit");
        assert_eq!(start.elapsed(), CLOSE_LIMIT);
    }

    #[test]
    fn host_down_is_found_by_its_code() {
        if let Some(code) = EHOSTDOWN {
            assert!(is_host_down(&io::Error::from_raw_os_error(code)));
        }
        assert!(!is_host_down(&io::ErrorKind::HostUnreachable.into()));
    }

    #[tokio::test]
    async fn sets_options() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        #[expect(
            clippy::disallowed_methods,
            reason = "tests `configure` on a stream without options"
        )]
        let stream = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        configure(&stream);
        let socket = SockRef::from(&stream);
        assert!(stream.nodelay().unwrap());
        assert!(socket.keepalive().unwrap());
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
        {
            assert_eq!(socket.tcp_keepalive_time().unwrap(), KEEPALIVE_TIME);
            assert_eq!(
                socket.tcp_keepalive_interval().unwrap(),
                Duration::from_secs(5)
            );
            assert_eq!(socket.tcp_keepalive_retries().unwrap(), 3);
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        assert_eq!(socket.tcp_user_timeout().unwrap(), Some(USER_TIMEOUT));
    }
}
