//! The statements SQLite runs for grouped, distinct and joined reads of an encrypted attribute,
//! as utopia-php/database#1129 (d52671275) runs them: each reads a hidden `$id` of the rows a
//! value comes from (appwrite-labs/cloud#9211).

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::event::Event;
use utopia_database::hook::Transform;
use utopia_database::permission::Permission;
use utopia_database::role::Role;
use utopia_database::{
    Adapter, Attribute, Authorization, Collection, Database, Document, PermissionType, Query, Value,
};

/// `encrypt` as the PHP capture declares it: `<$id>|<value>` stored, the value read back.
struct Prefixed;

#[async_trait]
impl Filter for Prefixed {
    async fn encode(&self, value: Value, document: &Document, _: &Database) -> utopia_database::Result<Value> {
        Ok(Value::from(format!("{}|{}", document.id(), utopia_database::value::to_text(&value)).as_str()))
    }

    async fn decode(&self, value: Value, _: &Document, _: &Database, _: &str) -> utopia_database::Result<Value> {
        let stored = utopia_database::value::to_text(&value);
        Ok(Value::from(stored.split_once('|').map_or(stored.as_str(), |(_, v)| v)))
    }

    fn signature(&self) -> String {
        "prefixed:prefixed".to_owned()
    }
}

struct Recorder(Arc<Mutex<Vec<String>>>);

impl Transform for Recorder {
    fn transform(&self, event: Event, query: String) -> utopia_database::Result<String> {
        if event == Event::DocumentFind {
            self.0.lock().unwrap().push(query.clone());
        }
        Ok(query)
    }
}

fn join(method: fn(String, String, Vec<Query>) -> utopia_database::Result<Query>) -> Query {
    method("items".to_owned(), "j".to_owned(), vec![Query::on("owner", "$id", "=")]).unwrap()
}

fn inner(collection: String, alias: String, on: Vec<Query>) -> utopia_database::Result<Query> {
    Query::join(collection, alias, on)
}

fn full(collection: String, alias: String, on: Vec<Query>) -> utopia_database::Result<Query> {
    Query::full_outer_join(collection, alias, on)
}

#[utopia_async::test]
async fn reads_of_an_encrypted_attribute_run_the_statements_php_runs() {
    Database::add_filter("encrypt", Arc::new(Prefixed));
    let sql = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    sql.add_transform("rec", Arc::new(Recorder(seen.clone())));
    let adapter: Arc<dyn Adapter> = Arc::new(sql);
    let database = Database::new(adapter, Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    let authorization = Authorization::new(true);
    authorization.add_role(&Role::any().to_string());
    database.set_authorization(Arc::new(authorization));
    database.set_database("cap").set_namespace("cap_ns");
    database.create(None).await.unwrap();

    let mut secret = Attribute::string("secret", 255);
    secret.filters.push("encrypt".to_owned());
    let attributes = vec![secret, Attribute::string("label", 64), Attribute::string("owner", 64)];
    let permissions = vec![Permission::read(&Role::any()), Permission::create(&Role::any())];
    let items = Collection::create("items", "items", attributes, vec![], Some(permissions), false, Default::default());
    database.create_collection(items.unwrap()).await.unwrap();
    for id in ["a", "b"] {
        let mut document = Document::default();
        for (key, value) in
            [("$id", id.to_owned()), ("secret", format!("s{id}")), ("label", "l".to_owned()), ("owner", id.to_owned())]
        {
            document.put(key, Value::from(value.as_str()));
        }
        database.create_document("items", document).await.unwrap();
    }

    let mut statements = Vec::new();
    let mut run = async |aggregate: bool, queries: Vec<Query>| {
        seen.lock().unwrap().clear();
        if aggregate {
            database.aggregate("items", queries).await.unwrap();
        } else {
            database.find("items", queries, PermissionType::Read).await.unwrap();
        }
        statements.push(seen.lock().unwrap().join("\n"));
    };
    run(true, vec![Query::count("*", "total"), Query::group_by(["secret"])]).await;
    run(true, vec![join(inner), Query::count("*", "total"), Query::group_by(["label", "j.secret"])]).await;
    run(true, vec![join(full), Query::count("*", "total"), Query::group_by(["j.secret"])]).await;
    run(false, vec![Query::distinct(), Query::select(["label", "secret"]), Query::order_asc("label", None)]).await;
    run(false, vec![Query::distinct(), Query::select(["$id", "secret"])]).await;
    run(false, vec![join(inner), Query::distinct(), Query::select(["label", "j.secret"])]).await;
    run(false, vec![join(inner), Query::select(["label", "j.secret"])]).await;

    let table = "`cap_ns_items`";
    let on = "ON `table_main`.`owner` COLLATE NOCASE = `j`.`_uid`";
    let expected = [
        format!(
            "SELECT COUNT(*) AS `total`, MIN(`_uid`) AS `__id`, `secret` FROM {table} AS `table_main` GROUP BY `secret` LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT COUNT(*) AS `total`, MIN(`j`.`_uid`) AS `__id_0`, `table_main`.`label`, `j`.`secret` FROM {table} AS `table_main` JOIN {table} AS `j` {on} GROUP BY `table_main`.`label`, `j`.`secret` LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT COUNT(*) AS `total`, MIN(`foj_rows`.`$foj_col_1`) AS `__id_0`, `foj_rows`.`$foj_col_0` FROM (SELECT `j`.`secret` AS `$foj_col_0`, `j`.`_uid` AS `$foj_col_1` FROM {table} AS `table_main` LEFT JOIN {table} AS `j` {on} UNION ALL SELECT `j`.`secret` AS `$foj_col_0`, `j`.`_uid` AS `$foj_col_1` FROM {table} AS `table_main` RIGHT JOIN {table} AS `j` {on} WHERE `table_main`.`_uid` IS NULL AND `j`.`_uid` IS NOT NULL) AS `foj_rows` GROUP BY `foj_rows`.`$foj_col_0` LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT MIN(`_uid`) AS `__id`, `label`, `secret` FROM {table} AS `table_main` GROUP BY `label`, `secret` ORDER BY `label` ASC LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT MIN(`_uid`) AS `__id`, `_uid`, `secret` FROM {table} AS `table_main` GROUP BY `_uid`, `secret` LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT MIN(`j`.`_uid`) AS `__id_0`, `table_main`.`label`, `j`.`secret` FROM {table} AS `table_main` JOIN {table} AS `j` {on} GROUP BY `table_main`.`label`, `j`.`secret` LIMIT ? OFFSET ?"
        ),
        format!(
            "SELECT `table_main`.`label`, `table_main`.`_uid`, `table_main`.`_id`, `table_main`.`_permissions`, `table_main`.`_createdAt`, `table_main`.`_updatedAt`, `j`.`secret` AS `j.secret`, `j`.`_uid` AS `j._uid` FROM {table} AS `table_main` JOIN {table} AS `j` {on} ORDER BY `table_main`.`_id` ASC LIMIT ? OFFSET ?"
        ),
    ];
    for (got, want) in statements.iter().zip(expected.iter()) {
        assert_eq!(got, want);
    }
    assert_eq!(statements.len(), expected.len());
}
