//! Collect the firewall's interface inventory through OPNsense's read-only overview API.

mod client;
mod inventory;

use async_trait::async_trait;

use crate::daemon::discovery::service::ops::HostData;
use crate::server::credentials::r#impl::mapping::{
    CredentialQueryPayload, CredentialQueryPayloadDiscriminants,
};
use crate::server::ports::r#impl::base::PortType;
use crate::server::services::r#impl::patterns::ClientProbe;

use self::client::{ApiError, OpnSenseClient};
use self::inventory::InterfaceInventory;
use super::{
    Checkpoint, Completeness, DiscoveryIntegration, IntegrationContext, IntegrationFailure,
    ProbeContext, ProbeFailure, ProbeSuccess, merge_subnets,
};

pub struct OpnSenseIntegration;

#[async_trait]
trait InterfaceTransport: Sync {
    async fn interfaces(&self) -> Result<InterfaceInventory, ApiError>;
}

async fn probe_interfaces(
    transport: &impl InterfaceTransport,
    port: u16,
) -> Result<ProbeSuccess, ProbeFailure> {
    // Reuse the authenticated snapshot in execute, so discovery needs one request.
    let inventory = transport
        .interfaces()
        .await
        .map_err(|e| ProbeFailure::from_error(&e))?;
    Ok(ProbeSuccess {
        client_probe: Some(ClientProbe::OpnSense),
        ports: vec![PortType::new_tcp(port)],
        handle: Some(Box::new(inventory)),
    })
}

#[async_trait]
impl DiscoveryIntegration for OpnSenseIntegration {
    fn credential_type(&self) -> CredentialQueryPayloadDiscriminants {
        CredentialQueryPayloadDiscriminants::OpnSense
    }

    fn estimated_seconds(&self) -> u32 {
        5
    }

    async fn probe(&self, ctx: &ProbeContext<'_>) -> Result<ProbeSuccess, ProbeFailure> {
        let CredentialQueryPayload::OpnSense(credential) = ctx.credential else {
            return Err(ProbeFailure::malformed(
                "Expected an OPNsense API credential",
            ));
        };
        let client =
            OpnSenseClient::new(ctx.ip, credential, ctx.accept_invalid_certs, ctx.trusted_ca)?;
        probe_interfaces(&client, credential.port).await
    }

    async fn execute(
        &self,
        ctx: &IntegrationContext<'_>,
        host_data: &mut HostData,
        _checkpoint: &Checkpoint<'_>,
    ) -> Result<Completeness, IntegrationFailure> {
        let inventory = ctx
            .probe_handle
            .and_then(|handle| handle.downcast_ref::<InterfaceInventory>())
            .ok_or_else(|| {
                IntegrationFailure::collection_failed("OPNsense probe inventory is missing")
            })?;
        if ctx.cancel.is_cancelled() {
            return Err(IntegrationFailure::cancelled());
        }
        let subnets = merge_subnets(ctx.known_subnets, ctx.scanning_subnet, &host_data.subnets);
        Ok(inventory.apply(host_data, ctx.interface_source, &subnets))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::discovery::integration::IntegrationRegistry;
    use crate::daemon::discovery::service::warnings::AttemptOutcome;
    use crate::server::credentials::r#impl::types::CredentialTypeDiscriminants;
    use reqwest::StatusCode;

    struct FixtureTransport(StatusCode);

    #[async_trait]
    impl InterfaceTransport for FixtureTransport {
        async fn interfaces(&self) -> Result<InterfaceInventory, ApiError> {
            if self.0 != StatusCode::OK {
                return Err(ApiError::Http(self.0));
            }
            Ok(serde_json::from_str(include_str!("fixtures/interfaces.json")).unwrap())
        }
    }

    #[tokio::test]
    async fn opnsense_probe_matches_the_service_on_its_configured_port() {
        let credential_type = CredentialTypeDiscriminants::OpnSenseApiKey;
        let wire_type = credential_type.wire_discriminant();
        assert_eq!(
            IntegrationRegistry::get(wire_type)
                .unwrap()
                .credential_type(),
            wire_type
        );
        let service = credential_type.to_credential_type().associated_service();
        let success = probe_interfaces(&FixtureTransport(StatusCode::OK), 8443)
            .await
            .unwrap_or_else(|e| panic!("{}", e.message()));
        assert_eq!(success.client_probe, Some(ClientProbe::OpnSense));
        assert_eq!(success.ports, [PortType::new_tcp(8443)]);
        assert!(
            service
                .discovery_pattern()
                .client_probes()
                .contains(&ClientProbe::OpnSense)
        );
        assert!(success.handle.unwrap().is::<InterfaceInventory>());
    }

    #[tokio::test]
    async fn opnsense_probe_classifies_permission_and_endpoint_failures() {
        for (status, outcome) in [
            (StatusCode::UNAUTHORIZED, AttemptOutcome::Rejected),
            (StatusCode::FORBIDDEN, AttemptOutcome::Rejected),
            (StatusCode::NOT_FOUND, AttemptOutcome::NotThisService),
            (StatusCode::FOUND, AttemptOutcome::NotThisService),
        ] {
            let failure = probe_interfaces(&FixtureTransport(status), 443)
                .await
                .err()
                .expect("failed requests should not match the OPNsense service");
            assert_eq!(failure.outcome(), outcome);
        }
    }
}
