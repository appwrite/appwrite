//! General and list response contracts, in CE registration order.
use super::{Model, Models};
use serde_json::{Value, json};

fn named(name: &str) -> Model {
    Model { name: name.into(), ..Model::default() }
}

fn string(description: &str, example: &str) -> Value {
    json!({"required":true,"type":"string","description":description,"example":example,"default":""})
}

fn error(development: bool) -> Model {
    let mut model = named("Error");
    let fields = &mut model.rules;
    fields.insert("message".into(), string("Error message.", "Not found"));
    fields.insert("code".into(), string("Error code.", "404"));
    let mut kind = string(
        "Error type. You can learn more about all the error types at https://appwrite.io/docs/error-codes#errorTypes",
        "not_found",
    );
    kind["default"] = "unknown".into();
    fields.insert("type".into(), kind);
    fields.insert("version".into(), string("Server version number.", "1.0"));
    if development {
        fields.insert("file".into(), string("File path.", "/usr/code/vendor/utopia-php/framework/src/App.php"));
        fields.insert(
            "line".into(),
            json!({"required":true,"type":"integer","description":"Line number.","example":209,"default":0}),
        );
        fields.insert("trace".into(),json!({"required":true,"type":"string","description":"Error trace.","example":"","array":true,"default":[]}));
    }
    model
}

fn list(title: &str, key: &str, item: &str) -> Model {
    let mut model = named(title);
    model.rules.insert(
        "total".into(),
        json!({
            "type":"integer","required":true,"default":0,"example":5,
            "description":format!("Total number of {key} that matched your query.")
        }),
    );
    model.rules.insert(
        key.into(),
        json!({
            "type":item,"required":true,"array":true,"default":[],"example":"",
            "description":format!("List of {key}.")
        }),
    );
    model
}

fn repository_list(title: &str, key: &str, item: &str, kind: &str) -> Model {
    let mut model = list(title, key, item);
    let mut field = string("Provider repository list type.", kind);
    field["default"] = kind.into();
    model.rules.insert("type".into(), field);
    model.conditions.insert("type".into(), kind.into());
    model
}

fn vcs_namespace() -> Model {
    let mut model = named("VcsNamespace");
    let fields = &mut model.rules;
    fields.insert("$id".into(), string("VCS (Version Control System) namespace ID.", "5e5ea5c16897e"));
    fields.insert("name".into(), string("VCS (Version Control System) namespace display name.", "Appwrite"));
    fields.insert(
        "path".into(),
        string("VCS (Version Control System) namespace path, used to filter repositories by namespace.", "appwrite"),
    );
    fields.insert(
        "type".into(),
        string("Namespace type. Either the user's personal namespace or a group/organization.", "user"),
    );
    fields.insert("avatarUrl".into(), string("Namespace avatar URL.", "https://example.com/avatar.png"));
    model
}

fn policies() -> Model {
    let mut model = named("Policies List");
    model.rules.insert("total".into(),json!({"type":"integer","required":true,"description":"Total number of policies in the given project.","default":0,"example":10}));
    model.rules.insert(
        "policies".into(),
        json!({"type":[
        "policyPasswordDictionary",
        "policyPasswordHistory",
        "policyPasswordStrength",
        "policyPasswordPersonalData",
        "policyPasswordPwned",
        "policyPasswordRotation",
        "policySessionAlert",
        "policySessionDuration",
        "policySessionInvalidation",
        "policySessionLimit",
        "policyUserLimit",
        "policyMembershipPrivacy",
        "policyMfaFactors",
        "policyDenyAliasedEmail",
        "policyDenyDisposableEmail",
        "policyDenyFreeEmail",
        "policyDenyCorporateEmail",
        "policyDenyRealtimeGuests",
        "policyPasskey",
        "policyAccountDevices",
    ],"required":true,"description":"List of policies.","default":[],"example":"","array":true}),
    );
    model
}

/// The general models precede lists, then each service registers its entity models.
pub fn general_and_list_models() -> Models {
    let mut models = Models::new();
    models.insert("none".into(), named("None"));
    models.insert("any".into(), Model { additional_properties: true, ..named("Any") });
    models.insert("error".into(), error(false));
    models.insert("errorDev".into(), error(true));
    models.insert("rowList".into(), list("Rows List", "rows", "row"));
    models.insert("documentList".into(), list("Documents List", "documents", "document"));
    models.insert("presenceList".into(), list("Presences List", "presences", "presence"));
    models.insert("errorIssueList".into(), list("Error Issues List", "issues", "errorIssue"));
    models.insert("errorEventList".into(), list("Error Events List", "events", "errorEvent"));
    models.insert("errorTagList".into(), list("Error Tags List", "tags", "errorTag"));
    models.insert("errorTagValueList".into(), list("Error Tag Values List", "values", "errorTagValue"));
    models.insert("errorReleaseList".into(), list("Error Releases List", "releases", "errorRelease"));
    models.insert("errorArtifactList".into(), list("Error Artifacts List", "artifacts", "errorArtifact"));
    models.insert("tableList".into(), list("Tables List", "tables", "table"));
    models.insert("collectionList".into(), list("Collections List", "collections", "collection"));
    models.insert("databaseList".into(), list("Databases List", "databases", "database"));
    models.insert("indexList".into(), list("Indexes List", "indexes", "index"));
    models.insert("columnIndexList".into(), list("Column Indexes List", "indexes", "columnIndex"));
    models.insert("userList".into(), list("Users List", "users", "user"));
    models.insert("sessionList".into(), list("Sessions List", "sessions", "session"));
    models.insert("identityList".into(), list("Identities List", "identities", "identity"));
    models.insert("notificationList".into(), list("Notifications List", "notifications", "notification"));
    models.insert("logList".into(), list("Logs List", "logs", "log"));
    models.insert("fileList".into(), list("Files List", "files", "file"));
    models.insert("bucketList".into(), list("Buckets List", "buckets", "bucket"));
    models.insert("resourceTokenList".into(), list("Resource Tokens List", "tokens", "resourceToken"));
    models.insert("videoList".into(), list("Videos List", "videos", "video"));
    models.insert("videoCodecList".into(), list("Video Codecs List", "codecs", "videoCodec"));
    models.insert("videoProfileList".into(), list("Video Profiles List", "profiles", "videoProfile"));
    models.insert("videoRenditionList".into(), list("Video Renditions List", "renditions", "videoRendition"));
    models.insert("videoCaptionList".into(), list("Video Captions List", "captions", "videoCaption"));
    models.insert("teamList".into(), list("Teams List", "teams", "team"));
    models.insert("membershipList".into(), list("Memberships List", "memberships", "membership"));
    models.insert("siteList".into(), list("Sites List", "sites", "site"));
    models.insert("templateSiteList".into(), list("Site Templates List", "templates", "templateSite"));
    models.insert("functionList".into(), list("Functions List", "functions", "function"));
    models.insert("templateFunctionList".into(), list("Function Templates List", "templates", "templateFunction"));
    models.insert("installationList".into(), list("Installations List", "installations", "installation"));
    models.insert(
        "providerRepositoryFrameworkList".into(),
        repository_list(
            "Framework Provider Repositories List",
            "frameworkProviderRepositories",
            "providerRepositoryFramework",
            "framework",
        ),
    );
    models.insert(
        "providerRepositoryRuntimeList".into(),
        repository_list(
            "Runtime Provider Repositories List",
            "runtimeProviderRepositories",
            "providerRepositoryRuntime",
            "runtime",
        ),
    );
    models.insert("vcsNamespace".into(), vcs_namespace());
    models.insert("vcsNamespaceList".into(), list("VCS Namespaces List", "namespaces", "vcsNamespace"));
    models.insert("branchList".into(), list("Branches List", "branches", "branch"));
    models.insert("frameworkList".into(), list("Frameworks List", "frameworks", "framework"));
    models.insert("functionFrameworkList".into(), list("Function Frameworks List", "frameworks", "functionFramework"));
    models.insert("runtimeList".into(), list("Runtimes List", "runtimes", "runtime"));
    models.insert("deploymentList".into(), list("Deployments List", "deployments", "deployment"));
    models.insert("executionList".into(), list("Executions List", "executions", "execution"));
    models.insert("projectList".into(), list("Projects List", "projects", "project"));
    models.insert("webhookList".into(), list("Webhooks List", "webhooks", "webhook"));
    models.insert("monitorList".into(), list("Monitors List", "monitors", "monitor"));
    models.insert("alertList".into(), list("Alerts List", "alerts", "alert"));
    models.insert("escalationList".into(), list("Escalations List", "escalations", "escalation"));
    models.insert("keyList".into(), list("API Keys List", "keys", "key"));
    models.insert("transferList".into(), list("Transfers List", "transfers", "transfer"));
    models.insert("authProviderList".into(), list("Auth Providers List", "platforms", "authProvider"));
    models.insert("countryList".into(), list("Countries List", "countries", "country"));
    models.insert("continentList".into(), list("Continents List", "continents", "continent"));
    models.insert("languageList".into(), list("Languages List", "languages", "language"));
    models.insert("currencyList".into(), list("Currencies List", "currencies", "currency"));
    models.insert("phoneList".into(), list("Phones List", "phones", "phone"));
    models.insert("metricList".into(), list("Metric List", "metrics", "metric"));
    models.insert("variableList".into(), list("Variables List", "variables", "variable"));
    models.insert("mockNumberList".into(), list("Mock Numbers List", "mockNumbers", "mockNumber"));
    models.insert("policyList".into(), policies());
    models.insert("emailTemplateList".into(), list("Email Templates List", "templates", "emailTemplate"));
    models.insert("healthStatusList".into(), list("Status List", "statuses", "healthStatus"));
    models.insert("proxyRuleList".into(), list("Rule List", "rules", "proxyRule"));
    models.insert("scheduleList".into(), list("Schedules List", "schedules", "schedule"));
    let mut stages = list("Stages List", "stages", "stage");
    stages.rules.shift_remove("total");
    models.insert("stageList".into(), stages);
    models.insert("localeCodeList".into(), list("Locale codes list", "localeCodes", "localeCode"));
    models.insert("providerList".into(), list("Provider list", "providers", "provider"));
    models.insert("messageList".into(), list("Message list", "messages", "message"));
    models.insert("topicList".into(), list("Topic list", "topics", "topic"));
    models.insert("subscriberList".into(), list("Subscriber list", "subscribers", "subscriber"));
    models.insert("targetList".into(), list("Target list", "targets", "target"));
    models.insert("transactionList".into(), list("Transaction List", "transactions", "transaction"));
    models.insert("migrationList".into(), list("Migrations List", "migrations", "migration"));
    models
        .insert("firebaseProjectList".into(), list("Migrations Firebase Projects List", "projects", "firebaseProject"));
    models.insert("specificationList".into(), list("Specifications List", "specifications", "specification"));
    models.insert("vcsContentList".into(), list("VCS Content List", "contents", "vcsContent"));
    models.insert(
        "vectorsdbCollectionList".into(),
        list("VectorsDB Collections List", "collections", "vectorsdbCollection"),
    );
    models.insert("embeddingList".into(), list("Embedding list", "embeddings", "embedding"));
    models.insert("insightList".into(), list("Insights List", "insights", "insight"));
    models.insert("reportList".into(), list("Reports List", "reports", "report"));
    models.insert("reviewList".into(), list("Reviews List", "reviews", "review"));
    models.insert("reviewEventList".into(), list("Review Events List", "events", "reviewEvent"));
    models.insert("reviewRepositoryList".into(), list("Review Repositories List", "repositories", "reviewRepository"));
    models.insert("reviewAuthorList".into(), list("Review Authors List", "authors", "reviewAuthor"));
    models.insert("reviewCategoryList".into(), list("Review Categories List", "categories", "reviewCategory"));
    models.insert("reviewLearningList".into(), list("Review Learnings List", "learnings", "reviewLearning"));
    models
}

#[test]
fn repository_lists_share_a_required_discriminator_in_registration_order() {
    let models = general_and_list_models();
    let members: Vec<_> = models
        .iter()
        .filter(|(_, model)| model.conditions.contains_key("type"))
        .map(|(name, model)| (name.as_str(), model))
        .collect();
    let response = super::response::union(&members, false);
    assert_eq!(
        response["discriminator"],
        json!({
            "propertyName": "type",
            "mapping": {
                "framework": "#/components/schemas/providerRepositoryFrameworkList",
                "runtime": "#/components/schemas/providerRepositoryRuntimeList"
            }
        })
    );
    assert_eq!(response["oneOf"][0]["$ref"], "#/components/schemas/providerRepositoryFrameworkList");
    assert_eq!(response["oneOf"][1]["$ref"], "#/components/schemas/providerRepositoryRuntimeList");
}
