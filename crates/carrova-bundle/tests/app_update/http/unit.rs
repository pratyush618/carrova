use super::*;

#[test]
fn content_ranges_read_start_and_total() {
    assert_eq!(
        content_range(Some("bytes 100-199/200")),
        Some((100, Some(200)))
    );
    assert_eq!(content_range(Some("bytes 100-199/*")), Some((100, None)));
    assert_eq!(content_range(Some("items 1-2/3")), None);
    assert_eq!(content_range(None), None);
}

#[test]
fn ureq_failures_keep_only_their_kind() {
    let io = ureq::Error::Io(io::Error::new(
        io::ErrorKind::ConnectionReset,
        "https://example.com/?token=secret",
    ));
    let failure = net_failure(&io);
    assert_eq!(failure, NetFailure::Read(io::ErrorKind::ConnectionReset));
    assert!(!failure.to_string().contains("token"));
    assert_eq!(
        net_failure(&ureq::Error::ConnectionFailed),
        NetFailure::Connect
    );
}

/// `ureq` panics on the first HTTPS request of an agent with no crypto provider.
#[test]
fn https_requests_have_a_crypto_provider() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut hello = [0; 1];
        let (mut stream, _) = listener.accept().unwrap();
        stream.read_exact(&mut hello).unwrap();
        hello[0]
    });
    assert!(Https::default().get(&url, None).is_err());
    assert_eq!(server.join().unwrap(), 0x16, "a TLS handshake record");
}
