use super::*;

/// `ureq` panics on the first HTTPS request of an agent with no crypto provider.
#[test]
fn the_agent_has_a_crypto_provider() {
    let fetcher = HttpFetcher::new(&HttpConfig::new(DEFAULT_BASE_URL)).unwrap();
    let tls = fetcher.agent.config().tls_config();
    assert!(tls.unversioned_rustls_crypto_provider().is_some());
}
