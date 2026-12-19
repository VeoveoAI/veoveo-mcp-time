//! Vocabulary asserted by Time's native owners.
use veoveo_hub_sdk::ontology::VocabularyIri;

pub fn time_event_type() -> VocabularyIri {
    VocabularyIri::new("https://veoveo.ai/vocab/TimeEvent").expect("TimeEvent IRI")
}
pub fn time_event_types() -> Vec<VocabularyIri> {
    vec![
        VocabularyIri::new("http://www.w3.org/ns/prov#Entity").expect("PROV Entity IRI"),
        time_event_type(),
    ]
}
pub fn authority_dataset_type() -> VocabularyIri {
    VocabularyIri::new("https://schema.org/Dataset").expect("Dataset IRI")
}
pub fn authority_reference_predicate() -> VocabularyIri {
    VocabularyIri::new("http://purl.org/dc/terms/references").expect("DCMI references IRI")
}
