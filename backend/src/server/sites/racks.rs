use std::{collections::HashSet, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Json as DbJson};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::server::{
    auth::middleware::permissions::{Authorized, Can, Read, Write},
    config::AppState,
    hosts::r#impl::base::Host,
    shared::types::api::{ApiError, ApiErrorResponse, ApiJson, ApiResponse, ApiResult},
};

#[derive(Debug, Default, Deserialize, Serialize, ToSchema)]
pub(super) struct RackLayout {
    revision: i64,
    racks: Vec<Rack>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
struct Rack {
    id: Uuid,
    name: String,
    units: u8,
    devices: Vec<RackDevice>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
struct RackDevice {
    host_id: Uuid,
    unit: u8,
    units: u8,
    /// The rack library profile an operator selected for this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    management_host_id: Option<Uuid>,
}

impl RackLayout {
    fn validate(&self) -> ApiResult<HashSet<Uuid>> {
        if self.revision < 0 || self.racks.len() > 100 {
            return Err(ApiError::bad_request("Invalid rack layout revision or rack count"));
        }
        let mut racks = HashSet::new();
        let mut devices = HashSet::new();
        let mut hosts = HashSet::new();
        for rack in &self.racks {
            if !racks.insert(rack.id)
                || rack.name.trim().is_empty()
                || rack.name.chars().count() > 100
                || !(1..=60).contains(&rack.units)
            {
                return Err(ApiError::bad_request(
                    "Each rack needs a unique ID, a name, and a height of 1–60 U",
                ));
            }
            let mut occupied = HashSet::new();
            for device in &rack.devices {
                if device.profile.as_ref().is_some_and(|profile| profile.len() > 64) {
                    return Err(ApiError::bad_request("Rack profile identifiers are limited to 64 bytes"));
                }
                let end = u16::from(device.unit) + u16::from(device.units);
                if device.unit == 0 || device.units == 0 || end > u16::from(rack.units) + 1 {
                    return Err(ApiError::bad_request("A device extends outside its rack"));
                }
                if !devices.insert(device.host_id)
                    || !(u16::from(device.unit)..end).all(|unit| occupied.insert(unit))
                {
                    return Err(ApiError::bad_request(
                        "Each host needs one placement and rack units cannot overlap",
                    ));
                }
                hosts.insert(device.host_id);
                if let Some(id) = device.management_host_id {
                    if id == device.host_id {
                        return Err(ApiError::bad_request(
                            "Choose a separate host for the management controller",
                        ));
                    }
                    hosts.insert(id);
                }
            }
        }
        Ok(hosts)
    }
}

async fn require_site(pool: &PgPool, site_ids: Vec<Uuid>, site_id: Uuid) -> ApiResult<()> {
    if site_ids.contains(&site_id)
        && sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM sites WHERE id = $1)")
            .bind(site_id)
            .fetch_one(pool)
            .await?
    {
        return Ok(());
    }
    Err(ApiError::not_found("Site not found".into()))
}

/// Get the current rack layout for a site.
#[utoipa::path(
    get, path = "/{id}/rack-layout", tags = ["Sites", "internal"],
    params(("id" = Uuid, Path, description = "Site ID")),
    responses(
        (status = 200, description = "Rack layout", body = ApiResponse<RackLayout>),
        (status = 404, description = "Site not found", body = ApiErrorResponse),
    ), security(("user_api_key" = []), ("session" = []))
)]
pub(super) async fn get_rack_layout(
    State(state): State<Arc<AppState>>,
    auth: Authorized<Can<Host, Read>>,
    Path(site_id): Path<Uuid>,
) -> ApiResult<Json<ApiResponse<RackLayout>>> {
    require_site(&state.pool, auth.site_ids(), site_id).await?;
    let row = sqlx::query_as::<_, (i64, DbJson<Vec<Rack>>)>(
        "SELECT revision, racks FROM rack_layouts WHERE site_id = $1",
    )
    .bind(site_id)
    .fetch_optional(&state.pool)
    .await?;
    let layout = row.map_or_else(RackLayout::default, |(revision, DbJson(racks))| {
        RackLayout { revision, racks }
    });
    Ok(Json(ApiResponse::success(layout)))
}

/// Save a site's rack layout if its revision still matches.
#[utoipa::path(
    put, path = "/{id}/rack-layout", tags = ["Sites", "internal"],
    params(("id" = Uuid, Path, description = "Site ID")), request_body = RackLayout,
    responses(
        (status = 200, description = "Rack layout saved", body = ApiResponse<RackLayout>),
        (status = 400, description = "Invalid rack layout", body = ApiErrorResponse),
        (status = 404, description = "Site not found", body = ApiErrorResponse),
        (status = 409, description = "Rack layout revision changed", body = ApiErrorResponse),
    ), security(("user_api_key" = []), ("session" = []))
)]
pub(super) async fn put_rack_layout(
    State(state): State<Arc<AppState>>,
    auth: Authorized<Can<Host, Write>>,
    Path(site_id): Path<Uuid>,
    ApiJson(mut layout): ApiJson<RackLayout>,
) -> ApiResult<Json<ApiResponse<RackLayout>>> {
    require_site(&state.pool, auth.site_ids(), site_id).await?;
    let hosts: Vec<_> = layout.validate()?.into_iter().collect();
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM hosts WHERE site_id = $1 AND valid_to IS NULL AND id = ANY($2)",
    )
    .bind(site_id)
    .bind(&hosts)
    .fetch_one(&state.pool)
    .await?;
    if count != hosts.len() as i64 {
        return Err(ApiError::bad_request(
            "Remove placements or management links for hosts that no longer belong to this site",
        ));
    }
    let next = if layout.revision == 0 {
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO rack_layouts (site_id, revision, racks) VALUES ($1, 1, $2)
             ON CONFLICT (site_id) DO NOTHING RETURNING revision",
        )
        .bind(site_id)
        .bind(DbJson(&layout.racks))
        .fetch_optional(&state.pool)
        .await?
    } else {
        sqlx::query_scalar::<_, i64>(
            "UPDATE rack_layouts SET revision = revision + 1, racks = $2
             WHERE site_id = $1 AND revision = $3 RETURNING revision",
        )
        .bind(site_id)
        .bind(DbJson(&layout.racks))
        .bind(layout.revision)
        .fetch_optional(&state.pool)
        .await?
    };
    layout.revision = next.ok_or_else(|| {
        ApiError::conflict("The rack layout changed. Reload it and try again.")
    })?;
    Ok(Json(ApiResponse::success(layout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rack_units_include_the_top_slot_and_reject_overlap() {
        let mut layout = RackLayout {
            revision: 0,
            racks: vec![Rack {
                id: Uuid::new_v4(),
                name: "Rack A".into(),
                units: 12,
                devices: vec![RackDevice {
                    host_id: Uuid::new_v4(),
                    unit: 11,
                    units: 2,
                    profile: None,
                    management_host_id: Some(Uuid::new_v4()),
                }],
            }],
        };
        assert_eq!(layout.validate().unwrap().len(), 2);
        layout.racks[0].devices.push(RackDevice {
            host_id: Uuid::new_v4(),
            unit: 12,
            units: 1,
            profile: None,
            management_host_id: None,
        });
        assert!(layout.validate().is_err());
        layout.racks[0].devices[1].unit = 10;
        assert!(layout.validate().is_ok());
    }
}
