//! Typed resource construction; caller scope is evaluated for every read.
use super::{TimeMcp, default_clock_policy, internal, invalid_params, not_found};
use crate::{catalog::TimeAccessContext, contract::*};
use rmcp::{ErrorData as McpError, RoleServer, service::RequestContext};
use veoveo_hub_sdk::{
    definition::{List, ReadCollection},
    hosting::{ReadCache, ResourceBuilder, RoutePolicy, RoutesBuilder, hub_identity},
    hub::HubCallSelection,
    ontology::{
        Direction, OntologyDescription, OntologyRelationships, RelatedNode, RelationshipPage,
        ShapePath, ShapeProperty, Statement, ontology_shape,
    },
};
use veoveo_types::{Collection as _, LiveKeyset, Page, Pager, ResourceAddress as _};

type Context = RequestContext<RoleServer>;

pub(super) fn register(routes: RoutesBuilder<TimeMcp>) -> RoutesBuilder<TimeMcp> {
    let policy =
        || RoutePolicy::permission(TimePermission::AuthoritiesRead).expect("Time read permission");
    routes
        .singleton(
            ReadClockCurrent,
            ResourceBuilder::new("Current authoritative time")
                .reader(clock_current)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .singleton(
            ReadClockQuality,
            ResourceBuilder::new("Clock quality")
                .reader(clock_quality)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .singleton(
            ReadAuthoritiesCurrent,
            ResourceBuilder::new("Active time authorities")
                .reader(authorities_current)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .template::<ReadCalendar, _, _>(
            ResourceBuilder::new("Operational calendar")
                .reader(calendar)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .template::<ReadEpoch, _, _>(
            ResourceBuilder::new("Epoch")
                .reader(epoch)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .template::<ReadEpochVersion, _, _>(
            ResourceBuilder::new("Epoch version")
                .reader(epoch_version)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .template::<ReadEvent, _, _>(
            ResourceBuilder::new("Event")
                .knowledge(super::knowledge::collection())
                .reader(event)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .ontology_shaped::<ReadEvent, ReadEventDescription, _, _>(
            ontology_shape(
                time_event_type(),
                vec![ShapeProperty::new(
                    ShapePath::direct(authority_reference_predicate()),
                    authority_dataset_type(),
                )],
            )
            .expect("TimeEvent shape"),
            ResourceBuilder::new("Event description")
                .reader(event_description)
                .policy(policy())
                .cache(ReadCache::NoStore),
        )
        .collection::<EventRelationships, _, _>(
            "Read the event's original authority references",
            policy(),
            event_relationships,
        )
        .ontology_relationships::<EventRelationships>()
        .template::<ReadZone, _, _>(
            ResourceBuilder::new("IANA time zone")
                .reader(zone)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .template::<ReadAuthorityRelease, _, _>(
            ResourceBuilder::new("Time authority release")
                .reader(authority_release)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .ontology_shaped::<ReadAuthorityRelease, ReadAuthorityReleaseDescription, _, _>(
            ontology_shape(authority_dataset_type(), vec![]).expect("Time authority Dataset shape"),
            ResourceBuilder::new("Time authority release description")
                .reader(authority_release_description)
                .policy(policy())
                .cache(ReadCache::NoStore),
        )
        .template::<ReadBootstrapAuthority, _, _>(
            ResourceBuilder::new("Packaged authority")
                .reader(bootstrap_authority)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .ontology_shaped::<ReadBootstrapAuthority, ReadBootstrapAuthorityDescription, _, _>(
            ontology_shape(authority_dataset_type(), vec![])
                .expect("Packaged authority Dataset shape"),
            ResourceBuilder::new("Packaged authority description")
                .reader(bootstrap_authority_description)
                .policy(policy())
                .cache(ReadCache::NoStore),
        )
        .collection_resource::<ReadCalendars, _, _>(
            Some(ReadCalendars),
            ResourceBuilder::new("Operational calendars")
                .reader(calendars)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .collection_resource::<ReadEpochs, _, _>(
            Some(ReadEpochs),
            ResourceBuilder::new("Epochs")
                .reader(epochs)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .collection_resource::<ReadEvents, _, _>(
            Some(ReadEvents),
            ResourceBuilder::new("Events")
                .reader(events)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .collection_resource::<ReadReleases, _, _>(
            Some(ReadReleases),
            ResourceBuilder::new("Acquired time authorities")
                .reader(releases)
                .policy(policy())
                .cache(ReadCache::Private),
        )
        .collection_resource::<ReadBootstrapAuthorities, _, _>(
            Some(ReadBootstrapAuthorities),
            ResourceBuilder::new("Packaged time authorities")
                .reader(bootstrap_authorities)
                .policy(policy())
                .cache(ReadCache::Private),
        )
}

async fn calendar(
    domain: TimeMcp,
    read: ReadCalendar,
    context: Context,
) -> Result<OperationalCalendar, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .calendar(&scope, &read.id, read.version)
        .await
        .map_err(internal)?
        .ok_or_else(|| not_found("calendar version"))
}

async fn epoch(domain: TimeMcp, read: ReadEpoch, context: Context) -> Result<Epoch, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .epoch(&scope, &read.id)
        .await
        .map_err(internal)?
        .ok_or_else(|| not_found("epoch"))
}

async fn epoch_version(
    domain: TimeMcp,
    read: ReadEpochVersion,
    context: Context,
) -> Result<Epoch, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .epoch_version(&scope, &read.id, read.version)
        .await
        .map_err(internal)?
        .ok_or_else(|| not_found("epoch version"))
}

async fn event(domain: TimeMcp, read: ReadEvent, context: Context) -> Result<Event, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    event_for_scope(&domain, &scope, &read.id).await
}

async fn event_for_scope(
    domain: &TimeMcp,
    scope: &TimeAccessContext,
    id: &EventId,
) -> Result<Event, McpError> {
    domain
        .state
        .catalog
        .event(scope, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| not_found("event"))
}

async fn original_release(
    domain: &TimeMcp,
    scope: &TimeAccessContext,
    id: &AuthorityReleaseId,
    kind: AuthorityDatasetKind,
) -> Option<TimeAuthorityReference> {
    let reference = match domain.state.authorities.bootstrap_reference(id) {
        Some(reference) => Some(reference),
        None => acquired_reference(domain, scope, id).await.ok(),
    }?;
    (reference.release_id() == id && reference.dataset_kind() == kind).then_some(reference)
}

// Both readers use precisely the same optional readable authority statements.
async fn event_statements(
    domain: &TimeMcp,
    scope: &TimeAccessContext,
    event: &Event,
) -> Result<Vec<Statement>, McpError> {
    let subject = RelatedNode {
        id: TimeResource::Event(event.event_id.clone())
            .to_uri()
            .map_err(internal)?,
        types: time_event_types(),
        referenced_by: vec![],
    };
    let mut statements = Vec::new();
    for (id, kind) in [
        (
            event.due.authority.tzdb_release_id(),
            AuthorityDatasetKind::Tzdb,
        ),
        (
            event.due.authority.leap_seconds_release_id(),
            AuthorityDatasetKind::LeapSeconds,
        ),
    ] {
        if let Some(reference) = original_release(domain, scope, id, kind).await {
            statements.push(Statement {
                subject: subject.clone(),
                predicate: authority_reference_predicate(),
                object: RelatedNode {
                    id: reference.release_uri().to_uri().map_err(internal)?,
                    types: vec![authority_dataset_type()],
                    referenced_by: vec![],
                },
                citations: vec![],
            });
        }
    }
    statements.sort_by_key(OntologyRelationships::key);
    Ok(statements)
}

async fn event_description(
    domain: TimeMcp,
    read: ReadEventDescription,
    context: Context,
) -> Result<OntologyDescription, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    let event = event_for_scope(&domain, &scope, &read.id).await?;
    let statements = event_statements(&domain, &scope, &event).await?;
    let mut direct = std::collections::BTreeMap::new();
    if !statements.is_empty() {
        direct.insert(
            authority_reference_predicate(),
            statements
                .into_iter()
                .map(|statement| statement.object)
                .collect(),
        );
    }
    Ok(OntologyDescription {
        id: TimeResource::Event(event.event_id)
            .to_uri()
            .map_err(internal)?,
        types: time_event_types(),
        direct,
        reverse: Default::default(),
    })
}

async fn event_relationships(
    domain: TimeMcp,
    read: List<EventRelationships>,
    context: Context,
) -> Result<RelationshipPage, McpError> {
    let identity = hub_identity(&context)?;
    let scope = domain.state.scope(&identity).await.map_err(internal)?;
    let selection = read.selection();
    let filters = selection.filters();
    let TimeResource::Event(id) =
        TimeResource::parse(filters.subject.as_str()).map_err(invalid_params)?
    else {
        return Err(invalid_params("expected an event subject"));
    };
    let event = event_for_scope(&domain, &scope, &id).await?;
    let link = context
        .extensions
        .get::<HubCallSelection>()
        .map(|selection| selection.link.as_str())
        .unwrap_or("direct");
    let cursor_scope = format!(
        "{}/{}/{}/{link}",
        scope.identity.tenant_id, scope.identity.principal_id, identity.deployment
    );
    let pager = Pager::<OntologyRelationships>::new(
        cursor_scope,
        filters.clone(),
        selection.limit(),
        LiveKeyset,
        selection.cursor(),
    )
    .map_err(invalid_params)?;
    let statements = if filters.direction == Direction::Incoming
        || filters
            .predicate
            .as_ref()
            .is_some_and(|predicate| predicate != &authority_reference_predicate())
    {
        vec![]
    } else {
        event_statements(&domain, &scope, &event).await?
    };
    pager.select(statements).map_err(invalid_params)
}

async fn calendars(
    domain: TimeMcp,
    read: ReadCollection<ReadCalendars>,
    context: Context,
) -> Result<Page<Calendars>, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .calendars_page(&scope, read.selection())
        .await
        .map_err(crate::index::query_error)
}

async fn epochs(
    domain: TimeMcp,
    read: ReadCollection<ReadEpochs>,
    context: Context,
) -> Result<Page<Epochs>, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .epochs_page(&scope, read.selection())
        .await
        .map_err(crate::index::query_error)
}

async fn events(
    domain: TimeMcp,
    read: ReadCollection<ReadEvents>,
    context: Context,
) -> Result<Page<Events>, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .events_page(&scope, read.selection())
        .await
        .map_err(crate::index::query_error)
}

async fn releases(
    domain: TimeMcp,
    read: ReadCollection<ReadReleases>,
    context: Context,
) -> Result<Page<Releases>, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .catalog
        .releases_page(&scope, read.selection())
        .await
        .map_err(crate::index::query_error)
}

async fn bootstrap_authorities(
    domain: TimeMcp,
    read: ReadCollection<ReadBootstrapAuthorities>,
    context: Context,
) -> Result<Page<BootstrapAuthorities>, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    let selection = read.selection();
    let pager = Pager::<BootstrapAuthorities>::new(
        scope.identity.tenant_id,
        *selection.filters(),
        selection.limit(),
        LiveKeyset,
        selection.cursor(),
    )
    .map_err(invalid_params)?;
    pager
        .select(domain.state.authorities.bootstrap_references())
        .map_err(invalid_params)
}
async fn authority_release(
    domain: TimeMcp,
    read: ReadAuthorityRelease,
    context: Context,
) -> Result<TimeAuthorityReference, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    acquired_reference(&domain, &scope, &read.id).await
}

async fn acquired_reference(
    domain: &TimeMcp,
    scope: &TimeAccessContext,
    id: &AuthorityReleaseId,
) -> Result<TimeAuthorityReference, McpError> {
    let release = domain
        .state
        .catalog
        .release(scope, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| not_found("authority release"))?;
    domain
        .state
        .catalog
        .authority_reference(scope, &release)
        .await
        .map_err(internal)
}

fn dataset_description(reference: TimeAuthorityReference) -> Result<OntologyDescription, McpError> {
    Ok(OntologyDescription {
        id: reference.release_uri().to_uri().map_err(internal)?,
        types: vec![authority_dataset_type()],
        direct: Default::default(),
        reverse: Default::default(),
    })
}
async fn authority_release_description(
    domain: TimeMcp,
    read: ReadAuthorityReleaseDescription,
    context: Context,
) -> Result<OntologyDescription, McpError> {
    dataset_description(
        authority_release(domain, ReadAuthorityRelease { id: read.id }, context).await?,
    )
}
async fn bootstrap_authority_description(
    domain: TimeMcp,
    read: ReadBootstrapAuthorityDescription,
    context: Context,
) -> Result<OntologyDescription, McpError> {
    dataset_description(
        bootstrap_authority(domain, ReadBootstrapAuthority { id: read.id }, context).await?,
    )
}

async fn bootstrap_authority(
    domain: TimeMcp,
    read: ReadBootstrapAuthority,
    context: Context,
) -> Result<TimeAuthorityReference, McpError> {
    domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain
        .state
        .authorities
        .bootstrap_reference(&read.id)
        .ok_or_else(|| not_found("bootstrap authority"))
}
async fn clock_quality(
    domain: TimeMcp,
    _: ReadClockQuality,
    context: Context,
) -> Result<ClockQuality, McpError> {
    domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    domain.state.clock.quality().await.map_err(internal)
}
async fn authorities_current(
    domain: TimeMcp,
    _: ReadAuthoritiesCurrent,
    context: Context,
) -> Result<EffectiveTimeAuthority, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    let engine = domain.state.engine(&scope).await.map_err(internal)?;
    Ok(engine.authority().effective().clone())
}
async fn clock_current(
    domain: TimeMcp,
    _: ReadClockCurrent,
    context: Context,
) -> Result<ClockCurrent, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    let engine = domain.state.engine(&scope).await.map_err(internal)?;
    let quality = domain.state.clock.quality().await.map_err(internal)?;
    let policy = domain
        .state
        .catalog
        .clock_policy(&scope)
        .await
        .map_err(internal)?
        .map(|value| value.0)
        .unwrap_or_else(default_clock_policy);
    let time = engine
        .resolve(&ResolveTimeRequest {
            expression: TimeExpressionValue::Rfc3339 {
                value: chrono::Utc::now().to_rfc3339(),
            }
            .build()
            .map_err(invalid_params)?,
            additional_uncertainty: quality.error_bound,
        })
        .map_err(invalid_params)?;
    let utc_offset_holds_until = engine.utc_offset_holds_until(&time).map_err(internal)?;
    Ok(ClockCurrent {
        time,
        utc_offset_holds_until,
        effective_policy: policy,
        clock_quality: quality,
    })
}
async fn zone(domain: TimeMcp, read: ReadZone, context: Context) -> Result<ZoneView, McpError> {
    let scope = domain
        .state
        .scope(&hub_identity(&context)?)
        .await
        .map_err(internal)?;
    let engine = domain.state.engine(&scope).await.map_err(internal)?;
    let now = engine
        .resolve(&ResolveTimeRequest {
            expression: TimeExpressionValue::Rfc3339 {
                value: chrono::Utc::now().to_rfc3339(),
            }
            .build()
            .map_err(invalid_params)?,
            additional_uncertainty: NanosecondBound::ZERO,
        })
        .map_err(invalid_params)?;
    let leap = engine.utc_offset_holds_until(&now).map_err(internal)?;
    let instant = now.into_instant();
    let offset_holds_until = engine
        .zone_offset_holds_until(&instant, read.zone.as_str(), leap)
        .map_err(invalid_params)?;
    let projection = engine
        .convert(&ConvertTimeRequest {
            instant,
            zone_ids: vec![read.zone.as_str().to_owned()],
            scales: Vec::new(),
        })
        .map_err(invalid_params)?;
    Ok(ZoneView {
        zone_id: read.zone.as_str().to_owned(),
        tzdb_release_id: engine.authority().binding().tzdb_release_id().clone(),
        current: projection.zoned.into_iter().next(),
        offset_holds_until,
    })
}
