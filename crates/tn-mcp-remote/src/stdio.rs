//! Which handles stdio mode reads and writes its standard streams with (#514).
//!
//! # Why not always the plain handles
//!
//! `tokio::io::stdin()` and `tokio::io::stdout()` run every read and every write on the
//! runtime's blocking thread pool: one hand-off to another thread per message, each way.
//! Measured on 2026-12-22, that hand-off was more than half of a `ping` round trip
//! (`docs/04-ops-reference/PERFORMANCE.md`).
//!
//! | The two streams are | Read and written |
//! |---|---|
//! | anonymous pipes, on Linux | on the reactor, by rmcp's `stdio_pipes()` |
//! | connected Unix stream sockets, on Linux | on the reactor, as two `tokio::net::UnixStream` |
//! | anything else: another system, a terminal, a file, a named pipe | with the plain handles |
//!
//! A shell and most launchers hand a program anonymous pipes. A client built on Node hands
//! it sockets.
//!
//! # What is changed on a stream, and what is not
//!
//! rmcp opens each pipe a second time, so the stream this process was handed is left as it
//! was. A socket cannot be opened a second time. To read one on the reactor it is marked
//! non-blocking, and the mark is on the stream itself: a wrapper that holds the same stream
//! and uses it after this program would find it changed. So the mark is taken off again when
//! serving ends, a stream found already marked is left marked, and a socket that standard
//! error also writes to is not touched at all, because the log is written with calls that
//! expect to wait.
//!
//! A program stopped by a signal does not take the mark off. stdio mode handles no signal,
//! so that includes `SIGTERM` and `SIGINT`. A client that hands a program its own socket,
//! as Node does, never sees the mark: the client holds the other end.
//!
//! # Why a named pipe keeps the plain handles
//!
//! rmcp's second opening of a pipe does not wait. Linux tells such an opening of a named
//! pipe that the writer has gone only if a writer was there after it was opened. Input
//! written and closed before the program started was read, and then the program waited for
//! ever, where the plain handles see the end of input at once. An anonymous pipe is always
//! told. `pipes::any_named` tells the two apart.
//!
//! # What ends with the input
//!
//! When input ends, rmcp stops five seconds later, whatever is still in flight. Every
//! path here is served by `stdio_session.rs`, which keeps the end of input from it until the
//! requests already read are answered and their answers written (`owed.rs`), and stops the
//! program when `TN_MCP_STDIO_EOF_GRACE_SECS` have passed.
//!
//! # The way back
//!
//! `TN_MCP_STDIO=blocking` selects the plain handles whatever the streams are: the path
//! every release before 1.2.0 used, for a client the reactor paths do not suit.

/// How stdio mode reads and writes its standard streams, from `TN_MCP_STDIO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// On the reactor where rmcp's transport can, the plain handles where it cannot. The
    /// default.
    Auto,
    /// The plain blocking handles, always.
    Blocking,
}

impl Mode {
    /// Read `TN_MCP_STDIO`, defaulting to [`Mode::Auto`].
    pub(crate) fn from_env() -> Self {
        let requested = std::env::var("TN_MCP_STDIO").ok();
        if let Some(warning) = Self::unrecognised(requested.as_deref()) {
            tracing::warn!("{warning}");
        }
        Self::decide(requested.as_deref())
    }

    /// The decision itself, separated from how it is obtained.
    pub(crate) fn decide(requested: Option<&str>) -> Self {
        match requested.map(str::trim) {
            Some(value) if value.eq_ignore_ascii_case("blocking") => Self::Blocking,
            _ => Self::Auto,
        }
    }

    /// A warning, naming the variable, when `requested` is set to something that is neither
    /// `auto` nor `blocking`. Such a value means [`Mode::Auto`]; this says so, because the
    /// one reason to set the variable is that the default did not work.
    pub(crate) fn unrecognised(requested: Option<&str>) -> Option<String> {
        let value = requested?.trim();
        if value.is_empty()
            || value.eq_ignore_ascii_case("auto")
            || value.eq_ignore_ascii_case("blocking")
        {
            return None;
        }
        Some(format!(
            "TN_MCP_STDIO is `{value}`, which is neither `auto` nor `blocking`; \
             choosing by what the streams are. Write `blocking` for the plain handles."
        ))
    }
}

/// The streams stdio mode serves on, chosen by [`choose`].
#[derive(Debug)]
pub(crate) enum Streams {
    /// Both are Unix stream sockets, registered with the runtime.
    #[cfg(target_os = "linux")]
    Sockets(sockets::Sockets),
    /// Left to rmcp: pipes on the reactor when it can open them a second time, the plain
    /// handles for anything else. It does not say which it chose, except in its own log.
    Library,
    /// The plain handles. The text is the reason, as the start-up log gives it.
    Blocking(&'static str),
}

/// What the start-up log says when `TN_MCP_STDIO` selects the plain handles.
const BY_SETTING: &str = "the blocking handles (TN_MCP_STDIO=blocking)";
/// What it says when one of the streams is a named pipe.
#[cfg(target_os = "linux")]
const NAMED_PIPE: &str = "the blocking handles (a named pipe)";
/// What it says when the streams could not be looked at.
#[cfg(target_os = "linux")]
const NOT_EXAMINED: &str = "the blocking handles (the streams could not be examined)";

impl Streams {
    /// What the start-up log says is in use.
    pub(crate) const fn label(&self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            Self::Sockets(_) => "sockets on the reactor",
            Self::Library => "pipes on the reactor, or the blocking handles",
            Self::Blocking(reason) => reason,
        }
    }
}

/// What puts the streams back as they were found. `run` keeps it until serving has ended.
#[cfg(target_os = "linux")]
pub(crate) type Restore = sockets::Restore;
/// What puts the streams back as they were found. Outside Linux nothing is ever changed on
/// a stream, so the type has no value: it exists so that `run` names one type everywhere.
/// It is its own type and not `Infallible`, which is `Copy`: `run` drops what it holds
/// before it exits, and dropping a `Copy` value is refused as an error.
#[cfg(not(target_os = "linux"))]
#[derive(Debug)]
pub(crate) enum Restore {}

/// Look at what this process was handed and choose. Must run inside the runtime, which the
/// sockets are registered with.
pub(crate) fn choose(mode: Mode) -> Streams {
    if mode == Mode::Blocking {
        return Streams::Blocking(BY_SETTING);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsFd as _;
        // The handles are named here to duplicate their descriptors. Nothing is written
        // through them: the transport alone writes to standard output.
        let (input, output, log) = (std::io::stdin(), std::io::stdout(), std::io::stderr());
        match sockets::Sockets::from_descriptors(input.as_fd(), output.as_fd(), log.as_fd()) {
            Ok(Some(sockets)) => return Streams::Sockets(sockets),
            Ok(None) => {}
            Err(error) => {
                tracing::debug!(%error, "standard streams not taken as sockets");
            }
        }
        // A named pipe is not handed to rmcp: opened a second time, it is never told that
        // a writer which had already gone is gone. `pipes::any_named` has the reason.
        match pipes::any_named(&[input.as_fd(), output.as_fd()]) {
            Ok(false) => {}
            Ok(true) => return Streams::Blocking(NAMED_PIPE),
            Err(error) => {
                tracing::debug!(%error, "standard streams not examined");
                return Streams::Blocking(NOT_EXAMINED);
            }
        }
    }
    Streams::Library
}

/// Standard streams that are pipes: telling a named one from an anonymous one.
#[cfg(target_os = "linux")]
pub(crate) mod pipes {
    use std::io;
    use std::os::fd::{BorrowedFd, OwnedFd};
    use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};

    /// Whether any of `streams` is a named pipe: a FIFO with a name in a file system, as
    /// `mkfifo` makes.
    ///
    /// # Why it matters
    ///
    /// rmcp reads a pipe on the reactor through a second opening of it that does not wait.
    /// Linux tells such an opening of a named pipe that the writer has gone only if a
    /// writer was there after it was opened. A program whose input was written and closed
    /// before it started was never told, and waited for ever, where the plain handles see
    /// the end of input at once. An anonymous pipe is always told.
    ///
    /// # How the two are told apart
    ///
    /// Every anonymous pipe lives on the kernel's own pipe device. A FIFO on any other
    /// device has a name.
    pub(crate) fn any_named(streams: &[BorrowedFd<'_>]) -> io::Result<bool> {
        let mut pipe_device = None;
        for stream in streams {
            let metadata = std::fs::File::from(stream.try_clone_to_owned()?).metadata()?;
            if !metadata.file_type().is_fifo() {
                continue;
            }
            let anonymous = match pipe_device {
                Some(device) => device,
                None => {
                    let (reader, _writer) = io::pipe()?;
                    let device = std::fs::File::from(OwnedFd::from(reader)).metadata()?.dev();
                    pipe_device = Some(device);
                    device
                }
            };
            if metadata.dev() != anonymous {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Standard streams that are sockets: what a client built on Node hands its child.
#[cfg(target_os = "linux")]
pub(crate) mod sockets {
    use std::io;
    use std::os::fd::{BorrowedFd, OwnedFd};
    use std::os::unix::fs::MetadataExt as _;

    use socket2::{Domain, SockRef, Socket, Type};
    use tokio::net::UnixStream;

    /// The two streams, registered with the runtime, and what puts them back.
    #[derive(Debug)]
    pub(crate) struct Sockets {
        /// Standard input. Only read.
        pub(crate) reader: UnixStream,
        /// Standard output. Only written.
        pub(crate) writer: UnixStream,
        /// Takes the non-blocking mark off again. Keep it until serving has ended.
        pub(crate) restore: Restore,
    }

    /// Takes the non-blocking mark off the streams it was put on, when dropped.
    #[derive(Debug)]
    pub(crate) struct Restore(Vec<OwnedFd>);

    impl Drop for Restore {
        fn drop(&mut self) {
            for stream in &self.0 {
                // Nothing to do about a failure: the process is about to exit.
                let _ = SockRef::from(stream).set_nonblocking(false);
            }
        }
    }

    impl Sockets {
        /// Take `input` and `output` if both are connected Unix stream sockets that `log`
        /// does not write to. `Ok(None)` means they are something else and nothing was
        /// changed.
        pub(crate) fn from_descriptors(
            input: BorrowedFd<'_>,
            output: BorrowedFd<'_>,
            log: BorrowedFd<'_>,
        ) -> io::Result<Option<Self>> {
            // Duplicates: the runtime closes what it is given, and descriptors 0 and 1 stay
            // open for the life of the process.
            let input = Socket::from(input.try_clone_to_owned()?);
            let output = Socket::from(output.try_clone_to_owned()?);
            if !is_connected_unix_stream(&input) || !is_connected_unix_stream(&output) {
                return Ok(None);
            }
            // A closed standard error shares nothing, and is no reason to refuse.
            if let Ok(log) = identity(log)
                && (identity_of(&input)? == log || identity_of(&output)? == log)
            {
                return Ok(None);
            }

            // From here a stream may carry the mark, so every way out goes through `restore`.
            let mut restore = Restore(Vec::new());
            for stream in [&input, &output] {
                if !stream.nonblocking()? {
                    restore.0.push(stream.try_clone()?.into());
                    stream.set_nonblocking(true)?;
                }
            }
            let reader = UnixStream::from_std(OwnedFd::from(input).into())?;
            let writer = UnixStream::from_std(OwnedFd::from(output).into())?;
            Ok(Some(Self {
                reader,
                writer,
                restore,
            }))
        }
    }

    /// Whether `socket` is a Unix stream socket with a peer. A descriptor that is not a
    /// socket at all fails every question, and that is a no.
    ///
    /// A socket that listens, or one that was never connected, cannot carry a session. On
    /// the reactor a read of it would wait for ever where the plain handles fail at once,
    /// so it is left to them.
    fn is_connected_unix_stream(socket: &Socket) -> bool {
        matches!(socket.r#type(), Ok(kind) if kind == Type::STREAM)
            && matches!(socket.domain(), Ok(domain) if domain == Domain::UNIX)
            && matches!(socket.is_listener(), Ok(false))
            && socket.peer_addr().is_ok()
    }

    /// What tells one open socket from another: its device and inode numbers.
    fn identity(descriptor: BorrowedFd<'_>) -> io::Result<(u64, u64)> {
        let file = std::fs::File::from(descriptor.try_clone_to_owned()?);
        let metadata = file.metadata()?;
        Ok((metadata.dev(), metadata.ino()))
    }

    fn identity_of(socket: &Socket) -> io::Result<(u64, u64)> {
        use std::os::fd::AsFd as _;
        identity(socket.as_fd())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn only_the_word_blocking_selects_the_plain_handles() {
        assert_eq!(Mode::decide(None), Mode::Auto);
        assert_eq!(Mode::decide(Some("")), Mode::Auto);
        assert_eq!(Mode::decide(Some("auto")), Mode::Auto);
        assert_eq!(Mode::decide(Some("blocking")), Mode::Blocking);
        assert_eq!(Mode::decide(Some(" Blocking ")), Mode::Blocking);
        // A typo keeps the default, and the warning below says so.
        assert_eq!(Mode::decide(Some("blokcing")), Mode::Auto);
    }

    #[test]
    fn a_value_that_is_neither_setting_is_named_in_a_warning() {
        assert_eq!(Mode::unrecognised(None), None);
        assert_eq!(Mode::unrecognised(Some("")), None);
        assert_eq!(Mode::unrecognised(Some("AUTO")), None);
        assert_eq!(Mode::unrecognised(Some("blocking")), None);
        let warning = Mode::unrecognised(Some("blokcing")).unwrap_or_default();
        assert!(warning.contains("TN_MCP_STDIO"), "{warning}");
        assert!(warning.contains("blokcing"), "{warning}");
    }

    #[tokio::test]
    async fn the_setting_is_obeyed_and_named_in_the_log() {
        let chosen = choose(Mode::Blocking);
        assert!(matches!(chosen, Streams::Blocking(_)));
        assert!(chosen.label().contains("TN_MCP_STDIO=blocking"));
        assert_ne!(Streams::Library.label(), chosen.label());
    }

    /// Telling a named pipe from an anonymous one.
    #[cfg(target_os = "linux")]
    mod pipes {
        use std::os::fd::AsFd as _;

        use crate::stdio::pipes::any_named;

        #[test]
        fn an_anonymous_pipe_is_not_named() {
            let (reader, writer) = std::io::pipe().unwrap();
            assert!(!any_named(&[reader.as_fd(), writer.as_fd()]).unwrap());
        }

        #[test]
        fn a_fifo_with_a_name_is_named_and_no_other_kind_of_stream_is() {
            let directory = std::env::temp_dir()
                .join(format!("tn-mcp-remote-named-pipe-{}", std::process::id()));
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join("fifo");
            let _ = std::fs::remove_file(&path);
            let made = std::process::Command::new("mkfifo").arg(&path).status();
            // Opened for both directions, which does not wait for another end.
            let fifo = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path);
            let _ = std::fs::remove_dir_all(&directory);
            assert!(made.unwrap().success(), "mkfifo failed");
            let fifo = fifo.unwrap();

            assert!(any_named(&[fifo.as_fd()]).unwrap());
            // One named pipe among the two streams is enough.
            let (reader, _writer) = std::io::pipe().unwrap();
            assert!(any_named(&[reader.as_fd(), fifo.as_fd()]).unwrap());

            let file = std::fs::File::open("/dev/null").unwrap();
            let (socket, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
            assert!(!any_named(&[file.as_fd(), socket.as_fd()]).unwrap());
        }
    }

    /// The socket path, over socket pairs made here.
    #[cfg(target_os = "linux")]
    mod sockets {
        use std::io::{Read as _, Write as _};
        use std::os::fd::AsFd as _;
        use std::os::unix::net::{UnixDatagram, UnixStream as StdStream};

        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

        use std::os::fd::BorrowedFd;

        use socket2::SockRef;

        use crate::stdio::sockets::Sockets;

        /// A client's end and the program's end of one stream.
        fn stream() -> (StdStream, StdStream) {
            StdStream::pair().unwrap_or_else(|error| panic!("socket pair: {error}"))
        }

        fn marked(stream: &StdStream) -> bool {
            SockRef::from(stream).nonblocking().unwrap_or(false)
        }

        fn taken(input: &StdStream, output: &StdStream, log: &StdStream) -> Option<Sockets> {
            Sockets::from_descriptors(input.as_fd(), output.as_fd(), log.as_fd())
                .unwrap_or_else(|error| panic!("from_descriptors: {error}"))
        }

        #[tokio::test]
        async fn two_stream_sockets_are_read_and_written() {
            let (mut client_out, program_in) = stream();
            let (program_out, mut client_in) = stream();
            let (_log_peer, log) = stream();
            let Some(mut sockets) = taken(&program_in, &program_out, &log) else {
                panic!("two Unix stream sockets were not taken");
            };

            client_out.write_all(b"ping\n").unwrap();
            let mut read = [0_u8; 5];
            sockets.reader.read_exact(&mut read).await.unwrap();
            assert_eq!(&read, b"ping\n");

            sockets.writer.write_all(b"pong\n").await.unwrap();
            let mut answer = [0_u8; 5];
            client_in.read_exact(&mut answer).unwrap();
            assert_eq!(&answer, b"pong\n");

            // The end of input reaches the reader as an end, not as an error.
            drop(client_out);
            assert_eq!(sockets.reader.read(&mut read).await.unwrap(), 0);
        }

        #[tokio::test]
        async fn a_write_larger_than_the_socket_holds_waits_for_the_reader() {
            let (_client_out, program_in) = stream();
            let (program_out, mut client_in) = stream();
            let (_log_peer, log) = stream();
            let Some(mut sockets) = taken(&program_in, &program_out, &log) else {
                panic!("two Unix stream sockets were not taken");
            };

            const SIZE: usize = 8 * 1024 * 1024;
            let reader = std::thread::spawn(move || {
                // Late on purpose: the socket is full long before this reads.
                std::thread::sleep(std::time::Duration::from_millis(100));
                let mut total = 0;
                let mut buffer = vec![0_u8; 64 * 1024];
                while total < SIZE {
                    match client_in.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => total += read,
                    }
                }
                total
            });
            sockets.writer.write_all(&vec![7_u8; SIZE]).await.unwrap();
            sockets.writer.flush().await.unwrap();
            assert_eq!(reader.join().unwrap(), SIZE);
        }

        #[tokio::test]
        async fn the_mark_is_taken_off_when_serving_ends() {
            let (_client_out, program_in) = stream();
            let (program_out, _client_in) = stream();
            let (_log_peer, log) = stream();
            assert!(!marked(&program_in) && !marked(&program_out));

            let sockets = taken(&program_in, &program_out, &log);
            assert!(sockets.is_some());
            assert!(
                marked(&program_in) && marked(&program_out),
                "not on the reactor"
            );

            drop(sockets);
            assert!(!marked(&program_in), "standard input was left non-blocking");
            assert!(
                !marked(&program_out),
                "standard output was left non-blocking"
            );
        }

        #[tokio::test]
        async fn a_stream_found_marked_is_left_marked() {
            let (_client_out, program_in) = stream();
            let (program_out, _client_in) = stream();
            let (_log_peer, log) = stream();
            program_in.set_nonblocking(true).unwrap();

            drop(taken(&program_in, &program_out, &log));
            assert!(
                marked(&program_in),
                "a mark this program did not set was removed"
            );
            assert!(!marked(&program_out));
        }

        #[tokio::test]
        async fn one_socket_for_both_directions_is_taken_once_and_restored() {
            let (mut client, program) = stream();
            let (_log_peer, log) = stream();
            let Some(mut sockets) = taken(&program, &program, &log) else {
                panic!("one socket for both directions was not taken");
            };
            client.write_all(b"a\n").unwrap();
            let mut read = [0_u8; 2];
            sockets.reader.read_exact(&mut read).await.unwrap();
            sockets.writer.write_all(b"b\n").await.unwrap();
            client.read_exact(&mut read).unwrap();
            assert_eq!(&read, b"b\n");

            drop(sockets);
            assert!(!marked(&program));
        }

        #[tokio::test]
        async fn a_stream_the_log_writes_to_is_not_touched() {
            let (_client_out, program_in) = stream();
            let (program_out, _client_in) = stream();
            // `2>&1`: standard error is standard output.
            let log = program_out.try_clone().unwrap();
            assert!(taken(&program_in, &program_out, &log).is_none());
            assert!(!marked(&program_in) && !marked(&program_out));
        }

        #[tokio::test]
        async fn anything_but_two_unix_stream_sockets_is_left_alone() {
            let (_peer, socket) = stream();
            let (_log_peer, log) = stream();
            let take = |input: BorrowedFd<'_>, output: BorrowedFd<'_>| {
                Sockets::from_descriptors(input, output, log.as_fd()).map(|taken| taken.is_some())
            };

            // A pipe, which rmcp reads on the reactor its own way.
            let (pipe_out, pipe_in) = std::io::pipe().unwrap();
            assert!(!take(pipe_out.as_fd(), socket.as_fd()).unwrap());
            assert!(!take(socket.as_fd(), pipe_in.as_fd()).unwrap());

            // A file.
            let file = std::fs::File::open("/dev/null").unwrap();
            assert!(!take(file.as_fd(), socket.as_fd()).unwrap());

            // A datagram socket, where one write is one message.
            let (datagram, _other) = UnixDatagram::pair().unwrap();
            assert!(!take(datagram.as_fd(), socket.as_fd()).unwrap());

            // A TCP socket.
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let tcp = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            assert!(!take(tcp.as_fd(), socket.as_fd()).unwrap());

            assert!(!marked(&socket), "a stream that was not taken was marked");
        }

        /// A socket that listens, as an inetd-style service may be handed, and one that
        /// was never connected: neither carries a session, and the plain handles say so
        /// at once.
        #[tokio::test]
        async fn a_socket_without_a_peer_is_left_alone() {
            use socket2::{Domain, Socket, Type};

            let (_log_peer, log) = stream();
            let take = |socket: &Socket| {
                Sockets::from_descriptors(socket.as_fd(), socket.as_fd(), log.as_fd())
                    .map(|taken| taken.is_some())
            };

            let never_connected = Socket::new(Domain::UNIX, Type::STREAM, None).unwrap();
            assert!(!take(&never_connected).unwrap());
            assert!(!never_connected.nonblocking().unwrap());

            let directory = std::env::temp_dir().join(format!(
                "tn-mcp-remote-listening-socket-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&directory).unwrap();
            let path = directory.join("socket");
            let _ = std::fs::remove_file(&path);
            let listening = Socket::new(Domain::UNIX, Type::STREAM, None).unwrap();
            listening
                .bind(&socket2::SockAddr::unix(&path).unwrap())
                .unwrap();
            listening.listen(1).unwrap();
            let outcome = take(&listening);
            let marked = listening.nonblocking();
            let _ = std::fs::remove_dir_all(&directory);
            assert!(!outcome.unwrap(), "a listening socket was taken");
            assert!(!marked.unwrap(), "a listening socket was marked");
        }
    }
}
