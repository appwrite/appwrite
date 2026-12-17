//! `populateDocuments()`: the related documents of read documents, level
//! after level.
//!
//! PHP sets each related document object on every document holding it and
//! keeps changing that object at the levels below. Here every document the
//! population reads goes into an arena ([`Tree`]) that records which
//! document holds which; the levels below change the arena in place, and
//! the holdings are resolved once, deepest first, as PHP's shared objects
//! would have shown them.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use utopia_query::{Method, OrderDirection};

use super::{Relationships, attributes, junction, relationships, unique};
use crate::collection::Collection;
use crate::database::{BoxFuture, Database, RELATION_MAX_DEPTH, Selects};
use crate::document::{self, Document};
use crate::error::{Error, Result};
use crate::permission::PermissionType;
use crate::query::Query;
use crate::relationship::page::Page;
use crate::relationship::{Relationship, RelationshipSide, RelationshipType};
use crate::value::{self, Ext, Value};

/// What a relationship attribute of a document in the [`Tree`] holds.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Link {
    /// One related document.
    One(usize),
    /// A list of related documents.
    Many(Vec<usize>),
}

/// The documents a population reads, and which of them holds which.
#[derive(Debug, Default)]
pub(super) struct Tree {
    /// Every document: the populated ones first, then each batch of related
    /// documents in the order they were read.
    pub(super) docs: Vec<Document>,
    /// `(holder, key, held)`, in the order they were set; `None` for one
    /// set again or removed since.
    links: Vec<Option<(usize, String, Link)>>,
    /// Where the holding each holder's keys hold now is in `links`.
    live: HashMap<usize, Vec<(String, usize)>>,
}

impl Tree {
    /// A tree of the documents to populate.
    pub(super) fn new(documents: Vec<Document>) -> Self {
        Tree { docs: documents, links: Vec::new(), live: HashMap::new() }
    }

    /// Drops what `key` of `node` holds: a key holds one holding at most.
    fn unlink(&mut self, node: usize, key: &str) {
        let Some(slots) = self.live.get_mut(&node) else {
            return;
        };
        if let Some(at) = slots.iter().position(|(k, _)| {
            crate::macros::step!();
            k == key
        }) {
            let (_, slot) = slots.swap_remove(at);
            self.links[slot] = None;
        }
    }

    /// Adds documents; returns their range.
    pub(super) fn add(&mut self, documents: Vec<Document>) -> Range<usize> {
        let start = self.docs.len();
        self.docs.extend(documents);
        start..self.docs.len()
    }

    /// `$document->removeAttribute($key)`.
    pub(super) fn remove(&mut self, node: usize, key: &str) {
        self.unlink(node, key);
        self.docs[node].remove(key);
    }

    /// `$document->setAttribute($key, $value)` with a value that holds no
    /// document of the tree.
    pub(super) fn set(&mut self, node: usize, key: &str, value: Value) {
        self.unlink(node, key);
        self.docs[node].put(key, value);
    }

    /// `$document->setAttribute($key, $related)`: the attribute keeps or
    /// takes its position now, and holds the related documents once
    /// resolved.
    pub(super) fn link(&mut self, node: usize, key: &str, link: Link) {
        self.set(node, key, Value::Null);
        self.live.entry(node).or_default().push((key.to_owned(), self.links.len()));
        self.links.push(Some((node, key.to_owned(), link)));
    }

    /// The first `count` documents with every holding resolved, the latest
    /// set first: a held document is complete when it is copied into its
    /// holder, as the levels below set their holdings after it was set.
    pub(super) fn resolve(mut self, count: usize) -> Vec<Document> {
        while let Some(entry) = self.links.pop() {
            let Some((holder, key, link)) = entry else {
                continue;
            };
            let value = match link {
                Link::One(held) => Value::from(self.docs[held].clone()),
                Link::Many(held) => value::list(held.iter().map(|&h| Value::from(self.docs[h].clone()))),
            };
            self.docs[holder].put(key, value);
        }
        self.docs.truncate(count);
        self.docs
    }
}

/// One entry of the population's breadth-first queue.
struct Level {
    /// The documents to populate.
    docs: Vec<usize>,
    /// Their collection.
    collection: Collection,
    /// The nested selections by relationship key.
    selects: Selects,
    /// The back-reference that led here, skipped (`skipKey`).
    skip_key: Option<String>,
    /// Whether the population was asked for explicit selections
    /// (`hasExplicitSelects`).
    explicit: bool,
}

/// The definitions of the related collections a population on a pooled
/// adapter has read, by their ids, `None` for one that does not exist: each
/// is read once per population. A population that reads one call at a time
/// reads each again where PHP does, so its statements stay PHP's.
type Definitions = Vec<(String, Option<Collection>)>;

/// The select queries of `queries`, and the others.
fn split_selects(queries: &[Query]) -> (Vec<Query>, Vec<Query>) {
    queries.iter().cloned().partition(|q| q.method() == Method::Select)
}

/// The id a stored reference holds (`$value instanceof Document ?
/// $value->getId() : (is_string($value) ? $value : null)`).
fn reference(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Ext(Ext::Document(d)) => Some(d.id().to_owned()),
        v @ Value::Str(_) => Some(value::to_text(v)),
        _ => None,
    }
}

/// `(key, nodes)` pairs grouped in first-seen order.
#[derive(Default)]
struct Groups {
    groups: Vec<(String, Vec<usize>)>,
    /// The position of each key in `groups`.
    at: HashMap<String, usize>,
}

impl Groups {
    fn push(&mut self, key: String, node: usize) {
        crate::macros::step!();
        match self.at.get(&key) {
            Some(&at) => self.groups[at].1.push(node),
            None => {
                self.at.insert(key.clone(), self.groups.len());
                self.groups.push((key, vec![node]));
            }
        }
    }
}

/// Sets each document's relationship `key` to its page of the related
/// documents grouped under its id, and returns the related documents some
/// page holds, which are the ones the next level populates
/// (`assignPages()`).
fn assign_pages(
    tree: &mut Tree,
    docs: &[usize],
    key: &str,
    related_by_document: &HashMap<String, Vec<usize>>,
    page: Option<&Page>,
) -> Vec<usize> {
    let mut assigned: Vec<usize> = Vec::new();
    // The position of each id in `assigned`.
    let mut positions: HashMap<String, usize> = HashMap::new();
    for &node in docs {
        crate::macros::step!();
        let mut held = related_by_document.get(tree.docs[node].id()).cloned().unwrap_or_default();
        if let Some(page) = page {
            let ids: Vec<&str> = held.iter().map(|&h| tree.docs[h].id()).collect();
            let window = page.window(&ids);
            held = held[window].to_vec();
        }
        for &h in &held {
            crate::macros::step!();
            let held_id = tree.docs[h].id();
            match positions.get(held_id) {
                Some(&position) => assigned[position] = h,
                None => {
                    positions.insert(held_id.to_owned(), assigned.len());
                    assigned.push(h);
                }
            }
        }
        tree.link(node, key, Link::Many(held));
    }
    assigned
}

/// The orders with the tie break `find()` adds, so documents read in
/// chunks sort as one read would return them (`withTieBreak()`).
fn with_tie_break(
    mut attributes: Vec<String>,
    mut directions: Vec<OrderDirection>,
) -> (Vec<String>, Vec<OrderDirection>) {
    if attributes.iter().any(|a| a == document::ID || a == document::SEQUENCE) {
        return (attributes, directions);
    }
    let leading_on_time = attributes.first().is_some_and(|a| a == document::CREATED_AT || a == document::UPDATED_AT);
    attributes.push(document::SEQUENCE.to_owned());
    directions.push(if leading_on_time { directions[0] } else { OrderDirection::Asc });
    (attributes, directions)
}

/// The nodes sorted by the attributes of their documents, as PHP's
/// `usort()` with `<=>` sorts them (stable) (`sortDocuments()`).
fn sort_documents(docs: &[Document], nodes: &mut [usize], attributes: &[String], directions: &[OrderDirection]) {
    nodes.sort_by(|&left, &right| {
        for (attribute, direction) in attributes.iter().zip(directions) {
            let null = Value::Null;
            let l = docs[left].get(attribute).unwrap_or(&null);
            let r = docs[right].get(attribute).unwrap_or(&null);
            let comparison = l.cmp_php(r);
            if comparison != std::cmp::Ordering::Equal {
                return if *direction == OrderDirection::Desc { comparison.reverse() } else { comparison };
            }
        }
        std::cmp::Ordering::Equal
    });
}

/// One relationship of one level of a population, planned before any of
/// the level's reads run.
struct Step {
    /// The entry of the level's queue whose documents it populates.
    level: usize,
    /// The relationship's key.
    key: String,
    /// What it does to them.
    action: Action,
}

enum Action {
    /// At the deepest level: the relationship is removed.
    Remove,
    /// The relationship is populated.
    Populate(Box<Populate>),
}

struct Populate {
    related_collection: Collection,
    relationship: Relationship,
    /// The queries for the related documents.
    queries: Vec<Query>,
    /// Whether the level selected the relationship (`$hasNestedSelects`).
    nested: bool,
    plan: Plan,
    /// Whether the related documents are found under `related_collection`
    /// as the plan read it, rather than reading the definition again.
    reuse_definition: bool,
}

/// What populating one relationship of a level reads, taken from the
/// level's documents before any relationship of the level is populated:
/// each relationship reads and sets only its own key of them, so the
/// relationships before it would have left what it reads as it is.
enum Plan {
    /// Nothing is read or set.
    Nothing,
    /// Nothing is read; the relationship is removed (a one-way
    /// relationship's child side).
    Unset,
    /// The related documents by id, and the documents holding each id
    /// (`populateOneToOneRelationshipsBatch()`).
    ById { ids: Vec<String>, holders: Vec<(String, Vec<usize>)> },
    /// The related documents whose two-way key holds the documents' ids
    /// (`populateOneToManyRelationshipsBatch()`,
    /// `populateManyToOneRelationshipsBatch()`).
    BackReferenced { ids: Vec<String> },
    /// The related documents through `junction`
    /// (`populateManyToManyRelationshipsBatch()`).
    Junction { junction: String, ids: Vec<String> },
}

impl Plan {
    /// Whether the plan reads anything.
    fn reads(&self) -> bool {
        !matches!(self, Plan::Nothing | Plan::Unset)
    }
}

/// What a [`Plan`] read.
enum Fetched {
    /// The related documents.
    Documents(Vec<Document>),
    /// The related ids of each document, from the junction, and the related
    /// documents (none read when no junction row named one).
    Junction { by_document: Vec<(String, Vec<String>)>, found: Option<Vec<Document>> },
}

/// The plan of populating `key` of `docs` by the relationship's type
/// (`populateSingleRelationshipBatch()`).
fn plan(
    tree: &Tree,
    docs: &[usize],
    collection: &Collection,
    related_collection: &Collection,
    key: &str,
    relationship: &Relationship,
    side: RelationshipSide,
) -> Plan {
    match relationship.kind {
        RelationshipType::OneToOne => by_id(tree, docs, key),
        RelationshipType::OneToMany if side == RelationshipSide::Child => {
            if relationship.two_way {
                by_id(tree, docs, key)
            } else {
                Plan::Unset
            }
        }
        RelationshipType::OneToMany => back_referenced(tree, docs),
        RelationshipType::ManyToOne if side == RelationshipSide::Parent => by_id(tree, docs, key),
        RelationshipType::ManyToOne => {
            if relationship.two_way {
                back_referenced(tree, docs)
            } else {
                Plan::Unset
            }
        }
        RelationshipType::ManyToMany => {
            if !relationship.two_way && side == RelationshipSide::Child {
                return Plan::Nothing;
            }
            let ids = unique(docs.iter().map(|&node| tree.docs[node].id().to_owned()).collect());
            if ids.is_empty() {
                return Plan::Nothing;
            }
            Plan::Junction { junction: junction(collection, related_collection, side), ids }
        }
    }
}

/// The relationship of `attribute` when a level populates or removes it:
/// not one the level skips (`skipKey`), nor one its explicit selections
/// leave out.
fn planned<'a>(level: &Level, attribute: &'a crate::attribute::Attribute) -> Option<&'a Relationship> {
    let (Some(relationship), Some(_)) = (&attribute.relationship, attribute.side) else {
        return None;
    };
    let key = attribute.key.as_str();
    let selected = level.selects.iter().any(|(k, _)| k == key);
    if level.skip_key.as_deref() == Some(key) || (level.explicit && !selected) {
        return None;
    }
    Some(relationship)
}

/// The ids `key` of `docs` holds, and which documents hold each.
fn by_id(tree: &Tree, docs: &[usize], key: &str) -> Plan {
    let mut related_ids = Vec::new();
    let mut holders = Groups::default();
    for &node in docs {
        match tree.docs[node].get(key) {
            None | Some(Value::Ext(Ext::Document(_))) => continue,
            Some(v) => {
                let id = value::to_text(v);
                related_ids.push(id.clone());
                holders.push(id, node);
            }
        }
    }
    if related_ids.is_empty() {
        return Plan::Nothing;
    }
    Plan::ById { ids: unique(related_ids), holders: holders.groups }
}

/// The ids of `docs`, for the related documents referencing them.
fn back_referenced(tree: &Tree, docs: &[usize]) -> Plan {
    let ids = unique(docs.iter().map(|&node| tree.docs[node].id().to_owned()).collect());
    if ids.is_empty() {
        return Plan::Nothing;
    }
    Plan::BackReferenced { ids }
}

/// The node of each id among `range`, the last read winning.
fn nodes_by_id(tree: &Tree, range: Range<usize>) -> HashMap<String, usize> {
    let mut by_id = HashMap::with_capacity(range.len());
    for node in range {
        crate::macros::step!();
        by_id.insert(tree.docs[node].id().to_owned(), node);
    }
    by_id
}

impl Relationships {
    /// The documents with their related documents populated, from
    /// `fetch_depth` down to [`RELATION_MAX_DEPTH`], as `selects` select
    /// them (`populateDocuments()`).
    pub(crate) fn populate_documents<'a>(
        &'a self,
        documents: Vec<Document>,
        collection: &'a Collection,
        fetch_depth: i64,
        selects: Selects,
    ) -> BoxFuture<'a, Result<Vec<Document>>> {
        self.populate_selected(documents, collection, fetch_depth, selects, None)
    }

    /// [`Relationships::populate_documents`] with the queries for each
    /// relationship's related documents (`selects`), and whether the read
    /// selects attributes (`explicit`), so a relationship it does not
    /// select is left unpopulated; `None` when `selects` holds only
    /// selects (`populateDocuments()`'s `$hasExplicitSelects`).
    ///
    /// PHP populates the relationships of a level one after the other, and
    /// so does an adapter that reads one call at a time. On a pooled one a
    /// level's relationships are planned first, their reads run at the same
    /// time ([`Relationships::fetch_level`]), and what they read is set in
    /// PHP's order, so the documents come out as PHP's do.
    pub(crate) fn populate_selected<'a>(
        &'a self,
        documents: Vec<Document>,
        collection: &'a Collection,
        fetch_depth: i64,
        selects: Selects,
        explicit: Option<bool>,
    ) -> BoxFuture<'a, Result<Vec<Document>>> {
        Box::pin(self.in_batch_population.with(true, async move {
            let db = self.database()?;
            let count = documents.len();
            let mut tree = Tree::new(documents);
            let explicit = explicit.unwrap_or(!selects.is_empty());
            let mut queue = vec![Level {
                docs: (0..count).collect(),
                collection: collection.clone(),
                selects,
                skip_key: None,
                explicit,
            }];
            let mut current = fetch_depth;
            let mut definitions = Definitions::new();

            // An adapter that reads one call at a time (one connection, or a
            // transaction's) populates as PHP does, each relationship's
            // collection and reads in turn, so its statements run in PHP's order.
            let one_at_a_time = db.adapter().read_concurrency() <= 1;

            while !queue.is_empty() && current < RELATION_MAX_DEPTH {
                let mut next = Vec::new();

                if one_at_a_time {
                    for (index, level) in queue.iter().enumerate() {
                        if level.docs.is_empty() {
                            continue;
                        }
                        for attribute in attributes(&level.collection)? {
                            let Some(step) =
                                self.plan_step(&db, &tree, index, level, &attribute, current, None).await?
                            else {
                                continue;
                            };
                            let fetched = match &step.action {
                                Action::Populate(populate) if populate.plan.reads() => {
                                    Some(self.fetch(&db, &step.key, populate, usize::MAX).await)
                                }
                                _ => None,
                            };
                            self.finish(&db, &mut tree, &queue, step, fetched, &mut next)?;
                        }
                    }
                } else {
                    let (steps, failed) = self.plan_level(&db, &tree, &queue, current, &mut definitions).await;
                    let fetched = self.fetch_level(&db, &steps).await;
                    for (step, fetched) in steps.into_iter().zip(fetched) {
                        self.finish(&db, &mut tree, &queue, step, fetched, &mut next)?;
                    }
                    if let Some(error) = failed {
                        return Err(error);
                    }
                }

                queue = next;
                current += 1;
            }

            Ok(tree.resolve(count))
        }))
    }

    /// Sets what one step read and queues the level below it: the body of
    /// `populateDocuments()`'s loop over a level's relationships.
    fn finish(
        &self,
        db: &Database,
        tree: &mut Tree,
        queue: &[Level],
        step: Step,
        fetched: Option<Result<Fetched>>,
        next: &mut Vec<Level>,
    ) -> Result<()> {
        let level = &queue[step.level];
        let key = step.key.as_str();
        let populate = match step.action {
            Action::Remove => {
                for &node in &level.docs {
                    tree.remove(node, key);
                }
                return Ok(());
            }
            Action::Populate(populate) => populate,
        };

        let related = self.apply(db, tree, &level.docs, key, &populate, fetched.transpose()?)?;

        let Populate { related_collection, relationship, queries, nested, .. } = *populate;
        let two_way = relationship.two_way;
        let two_way_key = relationship.two_way_key.unwrap_or_default();

        if !related.is_empty() && (nested || !level.explicit) {
            let mut relationship_queries = if nested { queries } else { Vec::new() };
            let next_selects = self.process_queries(&relationships(&related_collection)?, &mut relationship_queries)?;
            let selects = relationship_queries.iter().any(|q| q.method() == Method::Select);
            next.push(Level {
                docs: related.clone(),
                collection: related_collection,
                selects: next_selects,
                skip_key: two_way.then(|| two_way_key.clone()),
                explicit: level.explicit || selects,
            });
        }

        if two_way {
            for &node in &related {
                tree.remove(node, &two_way_key);
            }
        }
        Ok(())
    }

    /// The steps of one level, in PHP's order: each entry of the queue,
    /// each of its relationships. A failure ends the plan; it is returned
    /// beside the steps before it, which run first, as in PHP.
    ///
    /// The related collections the level has not read yet are read first,
    /// at the same time ([`Relationships::read_definitions`]).
    async fn plan_level(
        &self,
        db: &Database,
        tree: &Tree,
        queue: &[Level],
        current: i64,
        definitions: &mut Definitions,
    ) -> (Vec<Step>, Option<Error>) {
        self.read_definitions(db, queue, current, definitions).await;
        let mut steps = Vec::new();
        for (index, level) in queue.iter().enumerate() {
            if level.docs.is_empty() {
                continue;
            }
            let attributes = match attributes(&level.collection) {
                Ok(attributes) => attributes,
                Err(error) => return (steps, Some(error)),
            };
            for attribute in attributes {
                match self.plan_step(db, tree, index, level, &attribute, current, Some(&mut *definitions)).await {
                    Ok(Some(step)) => steps.push(step),
                    Ok(None) => {}
                    Err(error) => return (steps, Some(error)),
                }
            }
        }
        (steps, None)
    }

    /// Reads, at the same time, the definitions of the collections the
    /// steps of a level relate to that `definitions` does not hold yet, as
    /// many at once as the database's fan-out allows ([`Database::fan_out`]:
    /// a definition read from the database holds one connection). Without a
    /// free branch, or with one collection to read, [`Relationships::plan_step`]
    /// reads them one by one. A read that fails is left out: `plan_step`
    /// reads it again, in PHP's order, and fails there.
    async fn read_definitions(&self, db: &Database, queue: &[Level], current: i64, definitions: &mut Definitions) {
        if current + 1 >= RELATION_MAX_DEPTH {
            return;
        }
        let mut wanted: Vec<String> = Vec::new();
        for level in queue.iter().filter(|level| !level.docs.is_empty()) {
            let Ok(attributes) = attributes(&level.collection) else {
                continue;
            };
            for attribute in &attributes {
                let Some(relationship) = planned(level, attribute) else {
                    continue;
                };
                let id = &relationship.related_collection;
                if !wanted.contains(id) && !definitions.iter().any(|(known, _)| known == id) {
                    wanted.push(id.clone());
                }
            }
        }
        let Some(branches) = db.fan_out(wanted.len().saturating_sub(1)) else {
            return;
        };
        let width = 1 + branches.num_permits();
        let mut reads: Vec<BoxFuture<'_, Result<Option<Collection>>>> = Vec::with_capacity(wanted.len());
        for id in &wanted {
            reads.push(Box::pin(db.find_collection(id)));
        }
        let read: Vec<Result<Option<Collection>>> = futures_util::stream::iter(reads).buffered(width).collect().await;
        drop(branches);
        for (id, found) in wanted.into_iter().zip(read) {
            if let Ok(found) = found {
                definitions.push((id, found));
            }
        }
    }

    /// The step of `attribute` of the queue's entry `index`, `level`; `None`
    /// for an attribute that is not a relationship, one the level skips, or
    /// one whose related collection was deleted. With `definitions`, the
    /// related collection's definition is read once per population.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    async fn plan_step(
        &self,
        db: &Database,
        tree: &Tree,
        index: usize,
        level: &Level,
        attribute: &crate::attribute::Attribute,
        current: i64,
        definitions: Option<&mut Definitions>,
    ) -> Result<Option<Step>> {
        let Some(relationship) = planned(level, attribute) else {
            return Ok(None);
        };
        let Some(side) = attribute.side else {
            return Ok(None);
        };
        let key = attribute.key.as_str();
        let selected = level.selects.iter().find(|(k, _)| k == key).map(|(_, q)| q);

        if current + 1 >= RELATION_MAX_DEPTH {
            return Ok(Some(Step { level: index, key: key.to_owned(), action: Action::Remove }));
        }

        let id = relationship.related_collection.as_str();
        let reuse_definition = definitions.is_some();
        let related_collection = match definitions {
            None => db.find_collection(id).await?,
            Some(definitions) => match definitions.iter().find(|(known, _)| known == id) {
                Some((_, found)) => found.clone(),
                None => {
                    let found = db.find_collection(id).await?;
                    definitions.push((id.to_owned(), found.clone()));
                    found
                }
            },
        };
        // A relationship whose related collection was deleted
        // keeps its stored value (`relatedCollection()`, 8.3.6).
        let Some(related_collection) = related_collection else {
            return Ok(None);
        };

        let plan = plan(tree, &level.docs, &level.collection, &related_collection, key, relationship, side);
        Ok(Some(Step {
            level: index,
            key: key.to_owned(),
            action: Action::Populate(Box::new(Populate {
                related_collection,
                relationship: relationship.clone(),
                queries: selected.cloned().unwrap_or_default(),
                nested: selected.is_some(),
                plan,
                reuse_definition,
            })),
        }))
    }

    /// Runs the reads of a level's steps; what each read, by step, `None`
    /// for one that reads nothing. On a pooled adapter, outside a
    /// transaction, the relationships read at the same time, at most
    /// [`Relationships::RELATIONSHIPS_AT_ONCE`] of them and as many as the pool
    /// and the request's fan-out ([`Database::fan_out`]) allow; each then
    /// reads its chunks one after the other, so a population holds at most
    /// that many connections. One relationship alone reads its chunks as
    /// [`Relationships::read_chunks`] does. A failure stops the reads not
    /// started yet; a step after it is not set, as the failure ends the
    /// population first.
    ///
    /// The cap is [`Relationships::RELATIONSHIPS_AT_ONCE`], not
    /// [`Relationships::READ_CONCURRENCY`]: it shortens the request without
    /// running more of its finds on the server at once than two.
    async fn fetch_level<'s>(&'s self, db: &'s Database, steps: &'s [Step]) -> Vec<Option<Result<Fetched>>> {
        let reads: Vec<(usize, &'s str, &'s Populate)> = steps
            .iter()
            .enumerate()
            .filter_map(|(at, step)| match &step.action {
                Action::Populate(populate) if populate.plan.reads() => Some((at, step.key.as_str(), &**populate)),
                _ => None,
            })
            .collect();
        let mut fetched: Vec<Option<Result<Fetched>>> = steps.iter().map(|_| None).collect();

        let wanted = self.read_concurrency(db, reads.len()).min(Self::RELATIONSHIPS_AT_ONCE);
        let branches = if wanted > 1 { db.fan_out(wanted - 1) } else { None };
        let width = 1 + branches.as_ref().map_or(0, |branches| branches.num_permits());

        if width == 1 {
            for (at, key, populate) in reads {
                let result = self.fetch(db, key, populate, usize::MAX).await;
                let failed = result.is_err();
                fetched[at] = Some(result);
                if failed {
                    break;
                }
            }
            return fetched;
        }

        let snapshot = db.snapshot();
        let snapshot = &snapshot;
        let start = |(at, key, populate): (usize, &'s str, &'s Populate)| -> BoxFuture<'_, (usize, Result<Fetched>)> {
            Box::pin(async move { (at, db.with_snapshot(snapshot, self.fetch(db, key, populate, 1)).await) })
        };
        let mut pending = reads.into_iter();
        let mut running = FuturesUnordered::new();
        for read in pending.by_ref().take(width) {
            running.push(start(read));
        }
        let mut failed = false;
        while let Some((at, result)) = running.next().await {
            failed |= result.is_err();
            fetched[at] = Some(result);
            if !failed && let Some(read) = pending.next() {
                running.push(start(read));
            }
        }
        fetched
    }

    /// The reads of one relationship's plan, each chunk of ids read with at
    /// most `width` others at the same time.
    async fn fetch(&self, db: &Database, key: &str, populate: &Populate, width: usize) -> Result<Fetched> {
        let (_, other_queries) = split_selects(&populate.queries);
        match &populate.plan {
            Plan::Nothing | Plan::Unset => Ok(Fetched::Documents(Vec::new())),
            Plan::ById { ids, .. } => {
                Ok(Fetched::Documents(self.read_related(db, populate, document::ID, ids, &other_queries, width).await?))
            }
            Plan::BackReferenced { ids } => {
                let two_way_key = populate.relationship.two_way_key.clone().unwrap_or_default();
                let (_, other_queries) = Page::from(other_queries);
                Ok(Fetched::Documents(self.read_related(db, populate, &two_way_key, ids, &other_queries, width).await?))
            }
            Plan::Junction { junction, ids } => {
                let two_way_key = populate.relationship.two_way_key.clone().unwrap_or_default();
                let reads: Vec<BoxFuture<'_, Result<Vec<Document>>>> = ids
                    .chunks(self.relation_query_chunk_size(db))
                    .map(|chunk| -> BoxFuture<'_, Result<Vec<Document>>> {
                        let queries = vec![Query::equal(two_way_key.as_str(), chunk.to_vec()), Query::limit(i64::MAX)];
                        Box::pin(db.skip_relationships(db.find(junction, queries, PermissionType::Read)))
                    })
                    .collect();
                let junctions = self.read_chunks(db, reads, width).await?;

                let mut related_ids = Vec::new();
                let mut by_document: Vec<(String, Vec<String>)> = Vec::new();
                let mut at: HashMap<String, usize> = HashMap::new();
                for junction in &junctions {
                    let (Some(document_id), Some(related_id)) = (junction.get(&two_way_key), junction.get(key)) else {
                        continue;
                    };
                    let (Some(document_id), Some(related_id)) =
                        (reference(Some(document_id)), reference(Some(related_id)))
                    else {
                        continue;
                    };
                    crate::macros::step!();
                    match at.get(&document_id) {
                        Some(&at) => by_document[at].1.push(related_id.clone()),
                        None => {
                            at.insert(document_id.clone(), by_document.len());
                            by_document.push((document_id, vec![related_id.clone()]));
                        }
                    }
                    related_ids.push(related_id);
                }

                let found = if related_ids.is_empty() {
                    None
                } else {
                    let (_, other_queries) = Page::from(other_queries);
                    Some(
                        self.read_related(db, populate, document::ID, &unique(related_ids), &other_queries, width)
                            .await?,
                    )
                };
                Ok(Fetched::Junction { by_document, found })
            }
        }
    }

    /// The related documents of `ids` (`$attribute` among them), read chunk
    /// by chunk with `queries` appended, at most `width` chunks at a time,
    /// from the collection `populate` relates to.
    async fn read_related(
        &self,
        db: &Database,
        populate: &Populate,
        attribute: &str,
        ids: &[String],
        queries: &[Query],
        width: usize,
    ) -> Result<Vec<Document>> {
        let reads: Vec<BoxFuture<'_, Result<Vec<Document>>>> = ids
            .chunks(self.relation_query_chunk_size(db))
            .map(|chunk| {
                let mut all = vec![Query::equal(attribute, chunk.to_vec()), Query::limit(i64::MAX)];
                all.extend(queries.iter().cloned());
                let collection = &populate.related_collection;
                if populate.reuse_definition {
                    let read: BoxFuture<'_, Result<Vec<Document>>> =
                        Box::pin(db.find_in(collection, all, PermissionType::Read));
                    read
                } else {
                    db.find(collection.id(), all, PermissionType::Read)
                }
            })
            .collect();
        self.read_chunks(db, reads, width).await
    }

    /// The attributes a related document keeps for the selects passed down
    /// to it, as 7.x read them (`selectsOfRelated()`): the selects as
    /// [`Relationships::process_queries`] leaves them.
    fn selects_of_related(&self, related_collection: &Collection, select_queries: &[Query]) -> Result<Vec<Query>> {
        let mut selects = select_queries.to_vec();
        self.process_queries(&relationships(related_collection)?, &mut selects)?;
        Ok(selects)
    }

    /// Sets what one relationship's plan read on `docs`; returns the related
    /// documents read, for the next level.
    fn apply(
        &self,
        db: &Database,
        tree: &mut Tree,
        docs: &[usize],
        key: &str,
        populate: &Populate,
        fetched: Option<Fetched>,
    ) -> Result<Vec<usize>> {
        let related_collection = &populate.related_collection;
        let (select_queries, other_queries) = split_selects(&populate.queries);
        let (by_document, found) = match fetched {
            Some(Fetched::Documents(found)) => (Vec::new(), Some(found)),
            Some(Fetched::Junction { by_document, found }) => (by_document, found),
            None => (Vec::new(), None),
        };

        match &populate.plan {
            Plan::Nothing => Ok(Vec::new()),
            Plan::Unset => {
                for &node in docs {
                    tree.remove(node, key);
                }
                Ok(Vec::new())
            }
            Plan::ById { holders, .. } => {
                let range = tree.add(found.unwrap_or_default());
                let by_id = nodes_by_id(tree, range.clone());

                let selects = self.selects_of_related(related_collection, &select_queries)?;
                db.apply_select_filters_to_documents(&mut tree.docs[range.clone()], &selects);

                for (related_id, holders) in holders {
                    match by_id.get(related_id.as_str()) {
                        Some(&held) => {
                            for &node in holders {
                                tree.link(node, key, Link::One(held));
                            }
                        }
                        None => {
                            for &node in holders {
                                tree.set(node, key, Value::from(Document::empty()));
                            }
                        }
                    }
                }

                Ok(range.collect())
            }
            Plan::BackReferenced { .. } => {
                let two_way_key = populate.relationship.two_way_key.clone().unwrap_or_default();
                let (page, _) = Page::from(other_queries);
                let range = tree.add(found.unwrap_or_default());

                let mut by_holder: HashMap<String, Vec<usize>> = HashMap::new();
                for node in range.clone() {
                    if let Some(holder) = reference(tree.docs[node].get(&two_way_key)) {
                        by_holder.entry(holder).or_default().push(node);
                    }
                }

                let selects = self.selects_of_related(related_collection, &select_queries)?;
                db.apply_select_filters_to_documents(&mut tree.docs[range.clone()], &selects);

                Ok(assign_pages(tree, docs, key, &by_holder, page.as_ref()))
            }
            Plan::Junction { .. } => {
                let (page, other_queries) = Page::from(other_queries);

                let mut related: HashMap<String, Vec<usize>> = HashMap::new();
                if let Some(found) = found {
                    let range = tree.add(found);
                    let by_id = nodes_by_id(tree, range.clone());

                    let selects = self.selects_of_related(related_collection, &select_queries)?;
                    db.apply_select_filters_to_documents(&mut tree.docs[range.clone()], &selects);

                    // Chunks are read and ordered one by one, so an order the queries
                    // ask for is applied again over all of them, with find()'s tie
                    // break; without one, each document keeps its junction order.
                    let orders = Query::group_by_type(&other_queries)?;
                    let ordered = !orders.order_types.is_empty();
                    let mut found: Vec<usize> = range.collect();
                    if ordered && !orders.order_types.contains(&OrderDirection::Random) {
                        let (attributes, directions) = with_tie_break(orders.order_attributes, orders.order_types);
                        sort_documents(&tree.docs, &mut found, &attributes, &directions);
                    }

                    // The positions in `found` of each id, when ordered.
                    let mut ranks: HashMap<&str, Vec<usize>> = HashMap::new();
                    if ordered {
                        for (rank, &node) in found.iter().enumerate() {
                            ranks.entry(tree.docs[node].id()).or_default().push(rank);
                        }
                    }
                    for (document_id, ids) in by_document {
                        let held: Vec<usize> = if ordered {
                            // `found` filtered by `ids`: each found document once, in its order.
                            let mut wanted: Vec<usize> = Vec::new();
                            let mut seen: HashSet<&str> = HashSet::new();
                            for id in &ids {
                                if seen.insert(id.as_str())
                                    && let Some(ranks) = ranks.get(id.as_str())
                                {
                                    wanted.extend_from_slice(ranks);
                                }
                            }
                            wanted.sort_unstable();
                            wanted.into_iter().map(|rank| found[rank]).collect()
                        } else {
                            ids.iter().filter_map(|id| by_id.get(id.as_str()).copied()).collect()
                        };
                        related.insert(document_id, held);
                    }
                }

                Ok(assign_pages(tree, docs, key, &related, page.as_ref()))
            }
        }
    }
}
