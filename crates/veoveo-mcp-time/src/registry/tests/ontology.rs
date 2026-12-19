//! The original authorities of an owner's event, through hosted Time routes.
use super::{
    hosted::{Fixture, token, token_granting},
    *,
};
use serde_json::{Value, json};
use veoveo_hub_sdk::ontology::{
    EXTENSION_ID, OntologyDescription, OntologyMarker, OntologyResultLayout, OntologyResultMarker,
};
use veoveo_types::{ResourceAddress, ResourceTemplateUri, ResourceUri};

async fn call(fixture: &Fixture, bearer: &str, tool: &str, arguments: Value) -> Value {
    let (_, response) = fixture
        .hub
        .rpc_with(
            "tools/call",
            json!({"name":tool,"arguments":arguments}),
            Some(bearer),
        )
        .await;
    assert!(
        response["error"].is_null() && response["result"]["isError"] != true,
        "{response}"
    );
    response["result"].clone()
}
async fn read(fixture: &Fixture, bearer: &str, uri: &str) -> Value {
    fixture
        .hub
        .rpc_with("resources/read", json!({"uri":uri}), Some(bearer))
        .await
        .1
}
async fn description(
    fixture: &Fixture,
    bearer: &str,
    marker: &OntologyMarker,
    template: &ResourceTemplateUri,
    record: &ResourceUri,
) -> OntologyDescription {
    let address = marker.description_uri(template, record).unwrap();
    let reply = read(fixture, bearer, address.as_str()).await;
    let response = &reply["result"];
    assert_eq!(response["ttlMs"], 0, "{reply}");
    assert_eq!(response["cacheScope"], "private");
    assert_eq!(response["_meta"][EXTENSION_ID], json!({"revision":1}));
    assert_eq!(response["contents"][0]["mimeType"], "application/ld+json");
    assert_eq!(response["contents"][0]["uri"], address.as_str());
    let result: OntologyDescription =
        serde_json::from_str(response["contents"][0]["text"].as_str().unwrap()).unwrap();
    marker.check_description(&result, record).unwrap();
    result
}

#[tokio::test]
async fn event_describes_original_release_datasets_and_pages_only_its_readable_statements() {
    tokio::time::timeout(Duration::from_secs(90),async{
        let fixture=Fixture::new().await;
        let tenant="ontology-a";let owner=token(tenant);let outsider=token("ontology-b");
        let operator=scope(&fixture.db.a,tenant).await;
        let (first,_)=stage(&fixture.state.catalog,&operator,AuthorityDatasetKind::Tzdb,&fixture.files.tzdb).await;
        let activate=|release:&AuthorityRelease,guard|json!(ActivateReleaseRequest{release_id:release.release_id.clone(),expected_release_record_version:release.record_version,expected_active_pointer_version:guard});
        call(&fixture,&owner,"activate_release",activate(&first,TimeWriteGuard::Absent)).await;
        let now=call(&fixture,&owner,"resolve_time",json!({"expression":{"format":"rfc3339","value":"2030-01-01T00:00:00Z"}})).await;
        let due=now["structuredContent"]["instant"].clone();
        let created=call(&fixture,&owner,"create_event",json!({"name":"Ontology fixture","due":due,"idempotencyKey":"ontology-fixture"})).await;
        let event:Event=serde_json::from_value(created["structuredContent"]["metadata"].clone()).unwrap();
        assert_eq!(event.due.authority.tzdb_release_id(),&first.release_id);
        let original=fixture.state.authorities.bootstrap_reference(event.due.authority.leap_seconds_release_id()).unwrap();
        // Activate a different version after the event was created. Its native
        // retained due instant still names the first source release.
        let (second,_)=stage(&fixture.state.catalog,&operator,AuthorityDatasetKind::Tzdb,&fixture.files.tzdb).await;
        call(&fixture,&owner,"activate_release",activate(&second,TimeWriteGuard::new(1).unwrap())).await;
        let (_,listed)=fixture.hub.rpc_with("resources/templates/list",json!({}),Some(&owner)).await;
        let templates=listed["result"]["resourceTemplates"].as_array().unwrap();
        let pair=|address:&str|{
            let row=templates.iter().find(|row|row["uriTemplate"]==address).unwrap();
            let marker:OntologyMarker=serde_json::from_value(row["_meta"][EXTENSION_ID].clone()).unwrap();
            let template=ResourceTemplateUri::new(address).unwrap();marker.validate(&template).unwrap();(template,marker)
        };
        let (event_template,event_marker)=pair("time://events/{event_id}");
        assert_eq!(event_marker.shape.as_ref().unwrap().target_class(),&time_event_type());
        let (acquired_template,acquired_marker)=pair("time://authorities/releases/{release_id}");
        let (bootstrap_template,bootstrap_marker)=pair("time://authorities/bootstrap/{release_id}");
        let subject=TimeResource::Event(event.event_id.clone()).to_uri().unwrap();
        let document=description(&fixture,&owner,&event_marker,&event_template,&subject).await;
        let statement_nodes=&document.direct[&authority_reference_predicate()];
        let first_uri=TimeAuthorityReleaseUri::new(&first.release_id).to_uri().unwrap();
        let bootstrap_uri=original.release_uri().to_uri().unwrap();
        assert_eq!(statement_nodes.iter().map(|node|node.id.clone()).collect::<std::collections::BTreeSet<_>>(),std::collections::BTreeSet::from([first_uri.clone(),bootstrap_uri.clone()]));
        for (marker,template,uri) in [(&acquired_marker,&acquired_template,&first_uri),(&bootstrap_marker,&bootstrap_template,&bootstrap_uri)]{
            let dataset=description(&fixture,&owner,marker,template,uri).await;
            assert_eq!(dataset.types,[authority_dataset_type()]);assert!(dataset.direct.is_empty());
            let native=read(&fixture,&owner,uri.as_str()).await;
            let reference:TimeAuthorityReference=serde_json::from_str(native["result"]["contents"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(reference.release_uri().as_str(),uri.as_str());
            if uri==&first_uri{assert_eq!(reference.source_digest(),&first.source_digest);}else{assert_eq!(reference.source_digest(),original.source_digest());}
        }
        let filters=json!({"subject":subject,"direction":"outgoing","predicate":authority_reference_predicate()});
        let page=call(&fixture,&owner,"event_relationships",json!({"filters":filters,"limit":1})).await;
        let marker:OntologyResultMarker=serde_json::from_value(page["_meta"][EXTENSION_ID].clone()).unwrap();assert_eq!(marker.layout,OntologyResultLayout::Relationships);
        let cursor=page["structuredContent"]["nextCursor"].clone();assert!(cursor.is_string(),"{page}");
        let next=call(&fixture,&owner,"event_relationships",json!({"filters":filters,"limit":1,"cursor":cursor})).await;
        let statements=[page["structuredContent"]["items"][0].clone(),next["structuredContent"]["items"][0].clone()];
        assert_eq!(statements.iter().map(|statement|statement["object"]["@id"].as_str().unwrap()).collect::<std::collections::BTreeSet<_>>(),std::collections::BTreeSet::from([first_uri.as_str(),bootstrap_uri.as_str()]));
        assert!(next["structuredContent"]["nextCursor"].is_null());
        let (_,wrong_cursor)=fixture.hub.rpc_with("tools/call",json!({"name":"event_relationships","arguments":{"filters":{"subject":subject,"direction":"both"},"limit":1,"cursor":cursor}}),Some(&owner)).await;
        assert!(wrong_cursor["error"].is_object(),"{wrong_cursor}");
        for filters in [json!({"subject":subject,"direction":"incoming"}),json!({"subject":subject,"direction":"both","predicate":"https://schema.org/author"})]{
            let empty=call(&fixture,&owner,"event_relationships",json!({"filters":filters})).await;assert_eq!(empty["structuredContent"]["items"],json!([]));
        }
        let event_uri=event_marker.description_uri(&event_template,&subject).unwrap();
        // Another principal owns a separate event in this same tenant.
        let mut other_event=event.clone();other_event.event_id=EventId::parse(format!("event-{}",Uuid::now_v7())).unwrap();
        let utc=chrono::DateTime::parse_from_rfc3339("2030-01-01T00:00:00Z").unwrap().with_timezone(&Utc);
        let other_event=fixture.state.catalog.create_event(&operator,other_event,utc,"other-owner-event".into()).await.unwrap();
        let other_uri=TimeResource::Event(other_event.event_id).to_uri().unwrap();
        let other_description=event_marker.description_uri(&event_template,&other_uri).unwrap();
        assert!(read(&fixture,&owner,other_description.as_str()).await["error"].is_object());
        let (_,other_relationships)=fixture.hub.rpc_with("tools/call",json!({"name":"event_relationships","arguments":{"filters":{"subject":other_uri,"direction":"outgoing"}}}),Some(&owner)).await;
        assert!(other_relationships["error"].is_object());
        assert!(read(&fixture,&outsider,event_uri.as_str()).await["error"].is_object());
        let release_uri=acquired_marker.description_uri(&acquired_template,&first_uri).unwrap();
        assert!(read(&fixture,&outsider,release_uri.as_str()).await["error"].is_object());
        description(&fixture,&outsider,&bootstrap_marker,&bootstrap_template,&bootstrap_uri).await;
        let denied=token_granting(tenant,[TimePermission::EventsWrite]);
        assert!(read(&fixture,&denied,event_uri.as_str()).await["error"].is_object());
        for bearer in [&outsider,&denied]{
            let (_,reply)=fixture.hub.rpc_with("tools/call",json!({"name":"event_relationships","arguments":{"filters":filters}}),Some(bearer)).await;
            assert!(reply["error"].is_object(),"{reply}");
        }
        // Synthetic retained-event fault: one original reference is unavailable,
        // but the admitted event and the other original source remain readable.
        let mut retained=body(&fixture.db.a,operator.identity.tenant_id,Row::Event(&event.event_id)).await;
        retained["due"]["authority"]["tzdbReleaseId"]=json!(format!("time-release-{}",Uuid::now_v7()));
        set_body(&fixture.db.a,operator.identity.tenant_id,Row::Event(&event.event_id),&retained).await;
        let partial=description(&fixture,&owner,&event_marker,&event_template,&subject).await;
        assert_eq!(partial.direct[&authority_reference_predicate()].iter().map(|node|node.id.clone()).collect::<Vec<_>>(),[bootstrap_uri]);
    }).await.expect("Time ontology fixture exceeded its deadline");
}
