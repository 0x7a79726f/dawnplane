use std::env;
use std::net::SocketAddr;

use thiserror::Error;
use url::Url;

#[derive(Debug, Clone)]
pub struct ApplicationConfiguration {
    pub bind_address: SocketAddr,
    pub database_url: String,
    pub upstream_base_urls: Vec<Url>,
}

#[derive(Debug, Error)]
pub enum ApplicationConfigurationError {
    #[error("DATABASE_URL is required")]
    MissingDatabaseUrl,
    #[error("invalid BIND_ADDR {0:?}: {1}")]
    InvalidBindAddress(String, std::net::AddrParseError),
    #[error("invalid UPSTREAM_BASE_URLS entry {0:?}: {1}")]
    InvalidUpstreamBaseUrl(String, url::ParseError),
    #[error("UPSTREAM_BASE_URLS entry {0:?} must use http or https")]
    InvalidUpstreamScheme(String),
}

impl ApplicationConfiguration {
    pub fn from_env() -> Result<Self, ApplicationConfigurationError> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| ApplicationConfigurationError::MissingDatabaseUrl)?;
        let bind_address = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
        let bind_address = bind_address
            .parse()
            .map_err(|err| ApplicationConfigurationError::InvalidBindAddress(bind_address, err))?;
        let upstream_base_urls =
            parse_upstream_base_urls(&env::var("UPSTREAM_BASE_URLS").unwrap_or_default())?;
        Ok(Self {
            bind_address,
            database_url,
            upstream_base_urls,
        })
    }
}

fn parse_upstream_base_urls(raw: &str) -> Result<Vec<Url>, ApplicationConfigurationError> {
    raw.split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            let url = Url::parse(value).map_err(|err| {
                ApplicationConfigurationError::InvalidUpstreamBaseUrl(value.to_owned(), err)
            })?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(ApplicationConfigurationError::InvalidUpstreamScheme(
                    value.to_owned(),
                ));
            }
            Ok(url)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_upstream_base_urls;

    #[test]
    fn empty_upstream_base_urls_parses_to_empty_list() {
        assert!(parse_upstream_base_urls("").unwrap().is_empty());
        assert!(parse_upstream_base_urls(" , ").unwrap().is_empty());
    }

    #[test]
    fn upstream_base_urls_are_trimmed_and_parsed() {
        let urls =
            parse_upstream_base_urls("http://localhost:8080, https://example.com/api").unwrap();
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0].as_str(), "http://localhost:8080/");
        assert_eq!(urls[1].as_str(), "https://example.com/api");
    }

    #[test]
    fn invalid_upstream_base_url_is_rejected() {
        assert!(parse_upstream_base_urls("not a url").is_err());
        assert!(parse_upstream_base_urls("ftp://example.com").is_err());
    }
}
