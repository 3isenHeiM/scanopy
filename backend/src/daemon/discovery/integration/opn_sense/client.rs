use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, RequestBuilder, StatusCode};

use crate::daemon::discovery::service::warnings::AttemptOutcome;
use crate::server::credentials::r#impl::mapping::OpnSenseQueryCredential;
use crate::server::shared::trusted_ca::{TrustedCaBundle, is_untrusted_certificate};

use super::inventory::InterfaceInventory;
use super::{InterfaceTransport, ProbeFailure};

const LABEL: &str = "OPNsense API connection";
const INTERFACES_PATH: &str = "/api/interfaces/overview/interfaces_info";

pub(super) struct OpnSenseClient {
    client: Client,
    url: String,
    key: redact::Secret<String>,
    secret: redact::Secret<String>,
}

impl OpnSenseClient {
    pub(super) fn new(
        ip: IpAddr,
        credential: &OpnSenseQueryCredential,
        accept_invalid_certs: bool,
        trusted_ca: Option<&TrustedCaBundle>,
    ) -> Result<Self, ProbeFailure> {
        let key = credential
            .api_key
            .resolve("api_key", LABEL)
            .map_err(|_| ProbeFailure::malformed("Could not read the OPNsense API key"))?;
        let secret = credential
            .api_secret
            .resolve("api_secret", LABEL)
            .map_err(|_| ProbeFailure::malformed("Could not read the OPNsense API secret"))?;
        let username = key.expose_secret().trim();
        if username.is_empty()
            || username.contains(':')
            || secret.expose_secret().trim().is_empty()
            || credential.port == 0
        {
            return Err(ProbeFailure::malformed(
                "Enter a valid OPNsense API key, secret, and HTTPS port",
            ));
        }
        let client = TrustedCaBundle::apply(
            trusted_ca,
            Client::builder()
                .https_only(true)
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(20))
                .danger_accept_invalid_certs(accept_invalid_certs),
        )
        .build()
        .map_err(|_| ProbeFailure::tls_failed("Could not initialize the OPNsense HTTPS client"))?;
        let url = format!(
            "https://{}{INTERFACES_PATH}",
            SocketAddr::new(ip, credential.port)
        );
        Ok(Self {
            client,
            url,
            key,
            secret,
        })
    }

    fn request(&self) -> RequestBuilder {
        self.client.get(&self.url).basic_auth(
            self.key.expose_secret().trim(),
            Some(self.secret.expose_secret().trim()),
        )
    }
}

#[async_trait]
impl InterfaceTransport for OpnSenseClient {
    async fn interfaces(&self) -> Result<InterfaceInventory, ApiError> {
        let response = self.request().send().await.map_err(ApiError::Request)?;
        if !response.status().is_success() {
            return Err(ApiError::Http(response.status()));
        }
        response.json().await.map_err(ApiError::Request)
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ApiError {
    #[error("OPNsense returned HTTP {0} for the interface inventory")]
    Http(StatusCode),
    #[error("Could not read the OPNsense interface inventory over HTTPS")]
    Request(#[source] reqwest::Error),
}

impl From<&ApiError> for AttemptOutcome {
    fn from(error: &ApiError) -> Self {
        match error {
            ApiError::Http(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => Self::Rejected,
            ApiError::Http(_) => Self::NotThisService,
            ApiError::Request(error) if is_untrusted_certificate(error) => Self::TlsFailed,
            ApiError::Request(error) => Self::from(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::credentials::r#impl::mapping::ResolvableSecret;

    #[test]
    fn opnsense_request_sends_basic_auth_to_the_assigned_https_address() {
        let credential = OpnSenseQueryCredential {
            port: 8443,
            api_key: ResolvableSecret::Value {
                value: "key".into(),
            },
            api_secret: ResolvableSecret::Value {
                value: "secret".into(),
            },
        };
        let client = OpnSenseClient::new("fd44::1".parse().unwrap(), &credential, false, None)
            .unwrap_or_else(|e| panic!("{}", e.message()));
        let request = client.request().build().unwrap();
        assert_eq!(request.method(), reqwest::Method::GET);
        assert_eq!(
            request.url().as_str(),
            format!("https://[fd44::1]:8443{INTERFACES_PATH}")
        );
        let header = &request.headers()[reqwest::header::AUTHORIZATION];
        assert_eq!(header, "Basic a2V5OnNlY3JldA==");
        assert!(header.is_sensitive());
    }
}
