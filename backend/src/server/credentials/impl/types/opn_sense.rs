use serde::{Deserialize, Serialize};

use crate::server::credentials::r#impl::mapping::ResolvableSecret;

pub fn default_opn_sense_port() -> u16 {
    443
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq, Hash)]
pub struct OpnSenseQueryCredential {
    pub port: u16,
    pub api_key: ResolvableSecret,
    pub api_secret: ResolvableSecret,
}
