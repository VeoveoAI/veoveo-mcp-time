//! Domain-owned resource routes, independent of hosted MCP and persistence.
//!
use std::{borrow::Cow, error::Error, fmt};

use veoveo_types::{ResourceFieldCodec, ResourceRouteError, ResourceTailCodec, ResourceUriError};

use super::{AuthorityReleaseId, CalendarId, EpochId, EventId, TimeVersion};

mod identifiers;
mod release;
pub use identifiers::{TimeDocument, TimeZoneId};
pub use release::TimeAuthorityReleaseUri;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeResourceError {
    Uri(ResourceUriError),
    UnknownResource,
    InvalidId,
    InvalidVersion,
    InvalidZone,
}

impl fmt::Display for TimeResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Uri(error) => error.fmt(f),
            Self::UnknownResource => f.write_str("unknown or noncanonical Time resource address"),
            Self::InvalidId => f.write_str("invalid Time resource identifier"),
            Self::InvalidVersion => f.write_str("Time version must be in 1..=9007199254740991"),
            Self::InvalidZone => {
                f.write_str("expected a relative TZDB zone key with nonempty name components")
            }
        }
    }
}

impl Error for TimeResourceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Uri(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ResourceUriError> for TimeResourceError {
    fn from(error: ResourceUriError) -> Self {
        Self::Uri(error)
    }
}

/// A usable resource carries only the IDs and cursor of its own family.
#[veoveo_types::resource_address(routes(TimeResourceErrorAddresses), schema = derived, wire, parse = borrowed, display)]
pub enum TimeResource {
    #[resource(template = "time://docs")]
    Docs,
    #[resource(template = "time://docs/{doc_id}")]
    Document(#[resource(variable = "doc_id", codec = TimeDocumentCodec)] TimeDocument),
    #[resource(template = "time://contract")]
    Contract,
    #[resource(template = "time://clock/current")]
    ClockCurrent,
    #[resource(template = "time://clock/quality")]
    ClockQuality,
    #[resource(template = "time://authorities/current")]
    AuthoritiesCurrent,
    #[resource(template = "time://authorities/releases/{release_id}")]
    AuthorityRelease(
        #[resource(variable = "release_id", error = |_| TimeResourceError::InvalidId)]
        AuthorityReleaseId,
    ),
    #[resource(template = "time://authorities/releases/{release_id}/description")]
    AuthorityReleaseDescription(
        #[resource(variable="release_id",error=|_|TimeResourceError::InvalidId)] AuthorityReleaseId,
    ),
    #[resource(template = "time://authorities/releases")]
    AuthorityReleases,
    #[resource(template = "time://authorities/bootstrap/{release_id}")]
    BootstrapAuthority(
        #[resource(variable = "release_id", error = |_| TimeResourceError::InvalidId)]
        AuthorityReleaseId,
    ),
    #[resource(template = "time://authorities/bootstrap/{release_id}/description")]
    BootstrapAuthorityDescription(
        #[resource(variable="release_id",error=|_|TimeResourceError::InvalidId)] AuthorityReleaseId,
    ),
    #[resource(template = "time://authorities/bootstrap")]
    BootstrapAuthorities,
    #[resource(template = "time://zones/{+zone_id}")]
    Zone(#[resource(variable = "zone_id", tail, codec = TimeZoneCodec)] TimeZoneId),
    #[resource(template = "time://calendars")]
    Calendars,
    #[resource(template = "time://calendars/{calendar_id}/versions/{version}")]
    Calendar {
        #[resource(variable = "calendar_id", error = |_| TimeResourceError::InvalidId)]
        id: CalendarId,
        #[resource(codec = TimeVersionCodec)]
        version: TimeVersion,
    },
    #[resource(template = "time://epochs")]
    Epochs,
    #[resource(template = "time://epochs/{epoch_id}")]
    Epoch(#[resource(variable = "epoch_id", error = |_| TimeResourceError::InvalidId)] EpochId),
    #[resource(template = "time://epochs/{epoch_id}/versions/{version}")]
    EpochVersion {
        #[resource(variable = "epoch_id", error = |_| TimeResourceError::InvalidId)]
        id: EpochId,
        #[resource(codec = TimeVersionCodec)]
        version: TimeVersion,
    },
    #[resource(template = "time://events")]
    Events,
    #[resource(template = "time://events/{event_id}")]
    Event(#[resource(variable = "event_id", error = |_| TimeResourceError::InvalidId)] EventId),
    #[resource(template = "time://events/{event_id}/description")]
    EventDescription(
        #[resource(variable="event_id",error=|_|TimeResourceError::InvalidId)] EventId,
    ),
}

impl TimeResource {
    /// Cursor pages are invalidated through their collection root.
    pub fn is_subscribable(&self) -> bool {
        matches!(
            self,
            Self::ClockCurrent
                | Self::ClockQuality
                | Self::AuthoritiesCurrent
                | Self::Calendars
                | Self::Epochs
                | Self::Events
                | Self::Calendar { .. }
                | Self::Epoch(_)
                | Self::Event(_)
        )
    }
}

impl From<super::TimeVersionError> for TimeResourceError {
    fn from(_: super::TimeVersionError) -> Self {
        Self::InvalidVersion
    }
}

fn time_route_error(error: ResourceRouteError) -> TimeResourceError {
    match error {
        ResourceRouteError::Uri(error) => TimeResourceError::Uri(error),
        _ => TimeResourceError::UnknownResource,
    }
}

struct TimeDocumentCodec;
impl ResourceFieldCodec<TimeDocument> for TimeDocumentCodec {
    type Error = TimeResourceError;
    fn parse(value: &str) -> Result<TimeDocument, Self::Error> {
        TimeDocument::parse(value)
    }
    fn text(value: &TimeDocument) -> Cow<'_, str> {
        value.as_str().into()
    }
}

struct TimeVersionCodec;
impl ResourceFieldCodec<TimeVersion> for TimeVersionCodec {
    type Error = TimeResourceError;
    fn parse(value: &str) -> Result<TimeVersion, Self::Error> {
        TimeVersion::new(
            value
                .parse()
                .map_err(|_| TimeResourceError::InvalidVersion)?,
        )
        .map_err(Into::into)
    }
    fn text(value: &TimeVersion) -> Cow<'_, str> {
        value.get().to_string().into()
    }
}

struct TimeZoneCodec;
impl ResourceTailCodec<TimeZoneId> for TimeZoneCodec {
    type Error = TimeResourceError;
    fn parse(segments: &[Cow<'_, str>]) -> Result<TimeZoneId, Self::Error> {
        TimeZoneId::parse(
            segments
                .iter()
                .map(|part| part.as_ref())
                .collect::<Vec<_>>()
                .join("/"),
        )
    }
    fn segments(value: &TimeZoneId) -> Vec<Cow<'_, str>> {
        value.components().map(Cow::Borrowed).collect()
    }
}

#[doc(hidden)]
pub struct TimeResourceErrorAddresses;
impl veoveo_types::ResourceProfile for TimeResourceErrorAddresses {
    type Error = TimeResourceError;
    const PROFILE: veoveo_types::ResourceProfileSpec<Self::Error> =
        veoveo_types::ResourceProfileSpec {
            route_error: |_, error| time_route_error(error),
        };
}
