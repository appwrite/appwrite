//! `PATCH /v1/functions/:functionId/deployment`: the domains that follow the active deployment.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::platform::{BoxFuture, Context, Hooks};
use support::{
    Commands, collection, configured_platform, document, fake_redis, filtered, key, pools, remove_databases, seed,
    send_body,
};
use utopia_database::{Attribute, Document, Value};
use utopia_telemetry::NoTelemetry;

/// The rules announced as updated.
#[derive(Clone, Default)]
struct Announced(Arc<Mutex<Vec<Document>>>);

impl Listener for Announced {
    fn name(&self) -> &'static str {
        "announced"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<RuleUpdated>()] }
    }

    fn handle<'a>(&'a self, _: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let event: &dyn std::any::Any = event;
            self.0.lock().unwrap().push(event.downcast_ref::<RuleUpdated>().unwrap().rule.clone());
            Ok(())
        })
    }
}

impl Hooks for Announced {
    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        vec![Box::new(self.clone())]
    }
}

#[utopia_async::test]
async fn each_rule_that_moves_is_announced_once_as_it_is_stored() {
    let pools = pools("activation").await;
    let seeded = seed(&pools).await;
    for attribute in [
        Attribute::datetime("deploymentCreatedAt"),
        Attribute::string("scheduleId", 64),
        Attribute::integer("interval"),
    ] {
        seeded.project.create_attribute("functions", attribute).await.unwrap();
    }
    seeded
        .platform
        .create_collection(collection("ruleRecords", vec![Attribute::string("ruleInternalId", 64)]))
        .await
        .unwrap();
    seeded.platform.create_attribute("rules", filtered("records", "subQueryRuleRecords")).await.unwrap();
    let schedules = vec![
        Attribute::string("schedule", 128),
        Attribute::integer("interval"),
        Attribute::datetime("resourceUpdatedAt"),
        Attribute::boolean("active"),
    ];
    seeded.platform.create_collection(collection("schedules", schedules)).await.unwrap();
    seeded.platform.create_document("schedules", document("sc1", &[], &[("active", true.into())])).await.unwrap();
    seeded
        .project
        .update_document("functions", "fn1", document("fn1", &[], &[("scheduleId", "sc1".into())]))
        .await
        .unwrap();
    let project = seeded.platform.get_document("projects", "p1", vec![], false).await.unwrap();
    let project = utopia_database::value::to_text(project.sequence().unwrap());
    let additional: Vec<_> = (0..24).map(|i| format!("alias-{i}")).collect();
    for (id, trigger, branch, resource) in [
        ("production", "manual", "", &seeded.fn1),
        ("alias", "manual", "", &seeded.fn1),
        ("branch", "manual", "main", &seeded.fn1),
        ("preview", "deployment", "", &seeded.fn1),
        ("other", "manual", "", &seeded.fn2),
    ]
    .into_iter()
    .chain(additional.iter().map(|id| (id.as_str(), "manual", "", &seeded.fn1)))
    {
        let fields = [
            ("domain", Value::from(format!("{id}.example.com").as_str())),
            ("type", "deployment".into()),
            ("trigger", trigger.into()),
            ("projectInternalId", project.as_str().into()),
            ("deploymentId", "old".into()),
            ("deploymentResourceType", "function".into()),
            ("deploymentResourceInternalId", resource.as_str().into()),
            ("deploymentVcsProviderBranch", branch.into()),
        ];
        let rule = seeded.platform.create_document("rules", document(id, &[], &fields)).await.unwrap();
        let sequence = utopia_database::value::to_text(rule.sequence().unwrap());
        seeded
            .platform
            .create_document("ruleRecords", document(id, &[], &[("ruleInternalId", sequence.as_str().into())]))
            .await
            .unwrap();
    }

    let announced = Announced::default();
    let redis = fake_redis(Commands::default());
    let hooks = Arc::new(announced.clone());
    let platform = configured_platform(&pools, None, redis, None, hooks, Arc::new(NoTelemetry), |config| {
        (config.development, config.ready_routes) = (true, true);
    })
    .await;
    let key = key(&["functions.write"]);
    let answer = send_body(
        &platform,
        "PATCH",
        "/v1/functions/fn1/deployment",
        &[("x-appwrite-key", key.as_str()), ("content-type", "application/json")],
        r#"{"deploymentId":"d1"}"#.into(),
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.body);

    let announced = announced.0.lock().unwrap().clone();
    let expected: Vec<_> = ["production", "alias"].into_iter().chain(additional.iter().map(String::as_str)).collect();
    assert_eq!(announced.iter().map(Document::id).collect::<Vec<_>>(), expected);
    for rule in &announced {
        let stored = seeded.platform.get_document("rules", rule.id(), vec![], false).await.unwrap();
        assert_eq!(rule.array_copy(), stored.array_copy());
        assert_eq!(stored.get("deploymentId"), Some(&Value::from("d1")));
        let Some(Value::Array(records)) = rule.get("records") else { panic!("missing records for {}", rule.id()) };
        assert_eq!(records.len(), 1);
        let record = records.values().next().and_then(utopia_database::value::as_document).unwrap();
        assert_eq!(record.id(), rule.id());
    }
    for id in ["branch", "preview", "other"] {
        let rule = seeded.platform.get_document("rules", id, vec![], false).await.unwrap();
        assert_eq!(rule.get("deploymentId"), Some(&Value::from("old")), "{id}");
    }
    seeded.platform.delete_collection("ruleRecords").await.unwrap();
    remove_databases("activation");
}
