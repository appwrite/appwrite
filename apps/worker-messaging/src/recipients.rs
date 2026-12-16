//! Expand a job in publisher order, keeping at most one subscriber page live.
//! A provider ID may refer to a disabled or deleted document; PHP falls back to the default.
use appwrite_core::database::documents::{Attributes, sequence_text};
use indexmap::{IndexMap, IndexSet};
use std::collections::{HashMap, HashSet};
use utopia_database::{Database, Document, PermissionType, Query, Result};

const PAGE: usize = 5_000;
pub type Group = IndexMap<String, String>;
pub type Groups = IndexMap<String, Group>;

pub struct Page {
    pub topic: Option<String>,
    pub groups: Groups,
}

pub struct Targets<'a> {
    db: &'a Database,
    channel: String,
    default: Document,
    providers: HashMap<String, Document>,
    topics: Vec<Document>,
    users: Vec<String>,
    ids: Vec<String>,
    emails: Vec<String>,
    mqtt: Option<String>,
}

impl<'a> Targets<'a> {
    pub async fn load(db: &'a Database, message: &Document) -> Result<Option<Self>> {
        let channel = message.string_or_empty("providerType");
        let default = db
            .find_one("providers", vec![Query::equal("enabled", [true]), Query::equal("type", [channel.clone()])])
            .await?;
        if default.is_empty() {
            return Ok(None);
        }
        let mut providers = HashMap::from([(default.id().to_owned(), default.clone())]);
        let mqtt = if channel == "push" {
            let p = if default.string_or_empty("provider") == "appwrite" {
                default.clone()
            } else {
                db.find_one(
                    "providers",
                    vec![
                        Query::equal("enabled", [true]),
                        Query::equal("type", ["push"]),
                        Query::equal("provider", ["appwrite"]),
                    ],
                )
                .await?
            };
            (!p.is_empty()).then(|| {
                let id = p.id().to_owned();
                providers.insert(id.clone(), p);
                id
            })
        } else {
            None
        };
        let topics = message.strings("topics");
        let topics = if topics.is_empty() {
            vec![]
        } else {
            db.skip_filters(
                Some(&["subQueryTopicTargets"]),
                db.find(
                    "topics",
                    vec![
                        Query::limit(topics.len() as i64),
                        Query::equal("$id", topics),
                        Query::select(["$id", "$sequence"]),
                    ],
                    PermissionType::Read,
                ),
            )
            .await?
        };
        let users = message.strings("users");
        let users = if users.is_empty() {
            vec![]
        } else {
            db.find(
                "users",
                vec![Query::limit(users.len() as i64), Query::equal("$id", users), Query::select(["$id"])],
                PermissionType::Read,
            )
            .await?
            .into_iter()
            .map(|u| u.id().to_owned())
            .collect()
        };
        let emails = message
            .json("data")
            .and_then(|d| d["emails"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect::<IndexSet<_>>()
            .into_iter()
            .collect();
        Ok(Some(Self { db, channel, default, providers, topics, users, ids: message.strings("targets"), emails, mqtt }))
    }

    pub fn provider(&self, id: &str) -> &Document {
        self.providers.get(id).unwrap_or(&self.default)
    }
    pub fn has_mqtt(&self) -> bool {
        self.mqtt.is_some()
    }

    async fn group(&mut self, rows: Vec<Document>) -> Result<Groups> {
        let mut page = Groups::new();
        for row in rows {
            if row.boolean("expired") == Some(true) {
                continue;
            }
            let key =
                row.string("providerId").filter(|v| !v.is_empty()).unwrap_or_else(|| self.default.id().to_owned());
            if !self.providers.contains_key(&key) {
                let provider = self.db.get_document("providers", &key, vec![], false).await?;
                let provider = if provider.boolean("enabled") == Some(true) { provider } else { self.default.clone() };
                self.providers.insert(key.clone(), provider);
            }
            page.entry(key).or_default().insert(row.string_or_empty("identifier"), row.string_or_empty("userId"));
        }
        Ok(page)
    }

    async fn read(&mut self, scope: &Scope, cursor: Option<&Document>) -> Result<(Groups, Option<Document>)> {
        let (table, filter) = match scope {
            Scope::Topic(topic) => ("subscribers", Query::equal("topicInternalId", [sequence_text(topic)])),
            Scope::Users(ids) => ("targets", Query::equal("userId", ids.clone())),
            Scope::Targets => ("targets", Query::equal("$id", self.ids.clone())),
        };
        let mut filters = vec![
            filter,
            Query::equal("providerType", [self.channel.clone()]),
            Query::order_asc("$sequence", None),
            Query::limit(PAGE as i64),
        ];
        if let Some(cursor) = cursor {
            filters.push(Query::cursor_after(cursor));
        }
        let mut rows = self.db.skip_validation(self.db.find(table, filters, PermissionType::Read)).await?;
        let next = if rows.len() == PAGE { rows.last().cloned() } else { None };
        if table == "subscribers" && !rows.is_empty() {
            let ids: Vec<_> = rows.iter().filter_map(|r| r.string("targetInternalId")).collect();
            if ids.is_empty() {
                return Ok((Groups::new(), next));
            }
            rows = self
                .db
                .skip_validation(self.db.find(
                    "targets",
                    vec![Query::limit(ids.len() as i64), Query::equal("$sequence", ids)],
                    PermissionType::Read,
                ))
                .await?;
        }
        Ok((self.group(rows).await?, next))
    }

    pub async fn pages<F>(&mut self, mut visit: F) -> std::result::Result<(), &'static str>
    where
        F: AsyncFnMut(Page, &Self) -> std::result::Result<(), &'static str>,
    {
        let mut scopes: Vec<_> = self.topics.iter().cloned().map(Scope::Topic).collect();
        if !self.users.is_empty() {
            scopes.push(Scope::Users(self.users.clone()));
        }
        if !self.ids.is_empty() {
            scopes.push(Scope::Targets);
        }
        for scope in scopes {
            let mut cursor = None;
            let mut reached = HashSet::new();
            loop {
                let (groups, next) = self.read(&scope, cursor.as_ref()).await.map_err(|_| "Recipient lookup failed")?;
                if matches!(scope, Scope::Users(_)) {
                    reached.extend(groups.values().flat_map(|group| group.values().cloned()));
                }
                let topic = if let Scope::Topic(t) = &scope { Some(t.id().to_owned()) } else { None };
                if !groups.is_empty() {
                    visit(Page { groups, topic }, self).await?;
                }
                cursor = next;
                if cursor.is_none() {
                    break;
                }
            }
            if let Scope::Users(users) = scope
                && let Some(provider) = &self.mqtt
            {
                let targetless: Vec<_> = users.into_iter().filter(|id| !reached.contains(id)).collect();
                for chunk in targetless.chunks(PAGE) {
                    let group = chunk.iter().map(|id| (id.clone(), id.clone())).collect();
                    visit(Page { topic: None, groups: Groups::from([(provider.clone(), group)]) }, self).await?;
                }
            }
        }
        for chunk in self.emails.chunks(PAGE) {
            let group = chunk.iter().map(|id| (id.clone(), String::new())).collect();
            visit(Page { topic: None, groups: Groups::from([(self.default.id().to_owned(), group)]) }, self).await?;
        }
        Ok(())
    }
}

enum Scope {
    Topic(Document),
    Users(Vec<String>),
    Targets,
}

impl Targets<'_> {
    pub async fn addressed(&mut self) -> Result<HashSet<String>> {
        let mut reached = HashSet::new();
        if self.mqtt.is_none() {
            return Ok(reached);
        }
        let mut scopes = vec![];
        if !self.users.is_empty() {
            scopes.push(Scope::Users(self.users.clone()));
        }
        if !self.ids.is_empty() {
            scopes.push(Scope::Targets);
        }
        for scope in scopes {
            let mut cursor = None;
            loop {
                let (groups, next) = self.read(&scope, cursor.as_ref()).await?;
                for (id, group) in groups {
                    if self.provider(&id).string_or_empty("provider") == "appwrite" {
                        reached.extend(group.into_values().filter(|s| !s.is_empty()));
                    }
                }
                cursor = next;
                if cursor.is_none() {
                    break;
                }
            }
        }
        Ok(reached)
    }

    /// Check every addressed topic, including subscriptions on another page.
    pub async fn subscribed(&self, users: Vec<String>) -> Result<HashSet<String>> {
        let mut reached = HashSet::new();
        if users.is_empty() || self.topics.is_empty() || self.mqtt.is_none() {
            return Ok(reached);
        }
        let topics: Vec<_> = self.topics.iter().map(sequence_text).collect();
        let mut cursor = None;
        loop {
            let mut q = vec![
                Query::equal("topicInternalId", topics.clone()),
                Query::equal("userId", users.clone()),
                Query::equal("providerType", ["push"]),
                Query::order_asc("$sequence", None),
                Query::limit(PAGE as i64),
            ];
            if let Some(last) = &cursor {
                q.push(Query::cursor_after(last));
            }
            let rows = self.db.skip_validation(self.db.find("subscribers", q, PermissionType::Read)).await?;
            let ids: Vec<_> = rows.iter().filter_map(|row| row.string("targetInternalId")).collect();
            if !ids.is_empty() {
                let targets = self
                    .db
                    .skip_validation(self.db.find(
                        "targets",
                        vec![Query::limit(ids.len() as i64), Query::equal("$sequence", ids)],
                        PermissionType::Read,
                    ))
                    .await?;
                for target in targets {
                    if target.boolean("expired") == Some(true) {
                        continue;
                    }
                    let id = target.string_or_empty("providerId");
                    let p = if id.is_empty() {
                        self.default.clone()
                    } else if let Some(p) = self.providers.get(&id) {
                        p.clone()
                    } else {
                        let p = self.db.get_document("providers", &id, vec![], false).await?;
                        if p.boolean("enabled") == Some(true) { p } else { self.default.clone() }
                    };
                    if p.string_or_empty("provider") == "appwrite" {
                        reached.insert(target.string_or_empty("userId"));
                    }
                }
            }
            if rows.len() < PAGE {
                break;
            }
            cursor = rows.last().cloned();
        }
        Ok(reached)
    }

    pub async fn wakes(&mut self, users: &HashSet<String>) -> Result<Groups> {
        let mut groups = Groups::new();
        if users.is_empty() {
            return Ok(groups);
        }
        let scope = Scope::Users(users.iter().cloned().collect());
        let mut cursor = None;
        loop {
            let (page, next) = self.read(&scope, cursor.as_ref()).await?;
            for (provider, group) in page {
                if self.provider(&provider).string_or_empty("provider") == "apns" {
                    groups.entry(provider).or_default().extend(group);
                }
            }
            cursor = next;
            if cursor.is_none() {
                break;
            }
        }
        Ok(groups)
    }
}
