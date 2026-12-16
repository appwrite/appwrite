//! Each page completes before the next database read. A provider client (including
//! its access token) is shared by the batches of one job only.
use crate::{
    Effects,
    accounting::{self, Outcomes, Totals},
    email::{Copies, Email},
    mqtt,
    providers::{self, SmsRoute},
    recipients::{Page, Targets},
    text,
};
use appwrite_core::database::documents::{Attributes, sequence_text};
use futures_util::{StreamExt, stream};
use indexmap::IndexSet;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use utopia_database::{Database, Document};
use utopia_messaging::{Adapter, Failure, Push, Sms, Status, deliver};
use utopia_smtp::PublicHostname;

enum Route {
    Email(Email),
    Sms(SmsRoute, Option<String>),
    Push(Arc<dyn Adapter<Push>>),
    Mqtt(i64),
}

impl Route {
    async fn new(p: &Document, dns: &PublicHostname, effects: &impl Effects) -> Result<Self, &'static str> {
        let c = p.json("credentials").unwrap_or_default();
        let o = p.json("options").unwrap_or_default();
        let name = p.string_or_empty("provider");
        let bad = "Invalid provider configuration";
        Ok(match p.string_or_empty("type").as_str() {
            "email" => Self::Email(effects.email(&name, &c, &o, dns).await?),
            "sms" => {
                let from = o["from"].as_str().map(str::to_owned);
                Self::Sms(providers::sms(&name, &c, from.clone()).map_err(|_| bad)?, from)
            }
            "push" if name == "appwrite" => Self::Mqtt(o["qos"].as_i64().unwrap_or(1)),
            "push" => Self::Push(effects.push(&name, &c, &o).map_err(|_| bad)?),
            _ => return Err(bad),
        })
    }

    fn limit(&self) -> usize {
        match self {
            Self::Sms(a, _) => a.max_messages_per_request(),
            Self::Push(a) => a.max_messages_per_request(),
            Self::Email(a) => a.limit,
            Self::Mqtt(_) => 5000,
        }
    }
}

struct Batch<'a> {
    provider: &'a Document,
    route: Arc<Route>,
    to: Vec<String>,
    wake: bool,
    include_copies: bool,
}

struct Campaign<'a, E> {
    db: &'a Database,
    message: &'a Document,
    effects: &'a E,
    data: Value,
    copies: Copies,
}

impl<E: Effects> Campaign<'_, E> {
    async fn send(&self, batch: &Batch<'_>) -> Outcomes {
        let to = &batch.to;
        let result = match batch.route.as_ref() {
            Route::Email(mail) => return mail.send(&self.data, to, &self.copies, batch.include_copies).await,
            Route::Sms(adapter, from) => {
                let sms = Sms {
                    content: text(&self.data, "content").into(),
                    from: from.clone(),
                    origin: Some("external".into()),
                    ..Default::default()
                };
                deliver(adapter.as_ref(), &sms, to).await
            }
            Route::Push(adapter) => {
                deliver(adapter.as_ref(), &providers::notification(&self.data, batch.wake), to).await
            }
            Route::Mqtt(qos) => {
                let push = providers::notification(&self.data, false);
                let mut results = Vec::with_capacity(to.len());
                for topic in to {
                    results.push(match mqtt::publish(self.db, self.effects, self.message, topic, &push, *qos).await {
                        Ok(()) => Status::Success,
                        Err(e) => Status::Unconfirmed(e),
                    });
                }
                return results.into();
            }
        };
        match result {
            Ok(response) => response.results.into_iter().map(|r| r.status).collect::<Vec<_>>().into(),
            Err(_) => Outcomes {
                statuses: vec![Status::Failure(Failure::rejected("Could not build provider request", "")); to.len()],
                exception: (0..to.len()).collect(),
            },
        }
    }

    async fn run(&self, batches: Vec<Batch<'_>>, totals: &mut Totals) {
        let results = stream::iter(batches)
            .map(|batch| async move {
                let outcomes = self.send(&batch).await;
                let statuses = &outcomes.statuses;
                for (recipient, status) in batch.to.iter().zip(statuses) {
                    if *status == Status::Expired {
                        let _ = accounting::expire(self.db, recipient).await;
                    }
                }
                let sent = statuses.iter().filter(|s| **s == Status::Success).count();
                let usage = accounting::usage(
                    self.effects.project(),
                    self.message.id(),
                    &sequence_text(self.message),
                    &batch.provider.string_or_empty("type"),
                    &batch.provider.string_or_empty("provider"),
                    batch.to.len(),
                    sent,
                );
                // UsagePublisher::enqueue catches publish failures. They never invalidate a send.
                let _ = self.effects.usage(usage).await;
                (batch, outcomes)
            })
            .buffered(10);
        futures_util::pin_mut!(results);
        // Drain every started send even if one usage publish fails.
        while let Some((batch, outcomes)) = results.next().await {
            totals.provider(batch.provider);
            totals.apply(&outcomes, batch.wake);
        }
    }
}

#[derive(Default)]
struct Plan {
    clients: HashMap<String, Arc<Route>>,
    copies_pending: bool,
    seen: HashSet<(bool, bool, String)>,
    addressed: HashSet<String>,
    totals: Totals,
}

impl Plan {
    async fn page<'a>(
        &mut self,
        page: Page,
        targets: &'a Targets<'_>,
        dns: &PublicHostname,
        effects: &impl Effects,
        waking: bool,
    ) -> Result<Vec<Batch<'a>>, &'static str> {
        let subscribed = if page.topic.is_some() && targets.has_mqtt() {
            let users = page
                .groups
                .iter()
                .filter(|(id, _)| targets.provider(id).string_or_empty("provider") == "apns")
                .flat_map(|(_, g)| g.values())
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<IndexSet<_>>();
            targets.subscribed(users.into_iter().collect()).await.map_err(|_| "Subscription lookup failed")?
        } else {
            HashSet::new()
        };
        let mut batches = vec![];
        for (id, group) in page.groups {
            let provider = targets.provider(&id);
            let route = if let Some(route) = self.clients.get(provider.id()) {
                route.clone()
            } else {
                match Route::new(provider, dns, effects).await {
                    Ok(route) => {
                        let route = Arc::new(route);
                        self.clients.insert(provider.id().into(), route.clone());
                        route
                    }
                    Err(e) => {
                        self.totals.provider(provider);
                        self.totals.fail(group.len(), e);
                        continue;
                    }
                }
            };
            let mut wakes = Vec::new();
            let to: Vec<_> = match route.as_ref() {
                Route::Mqtt(_) => {
                    if let Some(topic) = &page.topic {
                        vec![topic.clone()]
                    } else {
                        group
                            .into_values()
                            .filter(|s| !s.is_empty())
                            .map(|id| format!("users/{id}"))
                            .collect::<IndexSet<_>>()
                            .into_iter()
                            .collect()
                    }
                }
                Route::Push(_) if !waking && provider.string_or_empty("provider") == "apns" => {
                    let mut full = vec![];
                    for (token, user) in group {
                        if self.addressed.contains(&user) {
                            continue;
                        }
                        if subscribed.contains(&user) {
                            wakes.push(token);
                        } else {
                            full.push(token);
                        }
                    }
                    full
                }
                _ => group.into_keys().collect(),
            };
            for (mut recipients, wake) in [(wakes, true), (to, waking)] {
                // A direct push, a broker topic and a wake are distinct effects.
                // Keep the first route for each address across every audience page.
                let broker = matches!(route.as_ref(), Route::Mqtt(_));
                recipients.retain(|address| self.seen.insert((broker, wake, address.clone())));
                for chunk in recipients.chunks(route.limit()) {
                    let include_copies =
                        matches!(route.as_ref(), Route::Email(_)) && std::mem::take(&mut self.copies_pending);
                    batches.push(Batch { provider, route: route.clone(), to: chunk.to_vec(), wake, include_copies });
                }
            }
        }
        Ok(batches)
    }
}

pub async fn external(
    db: &Database,
    message: &Document,
    effects: &impl Effects,
    dns: &PublicHostname,
    key: &str,
) -> Result<Value, &'static str> {
    let Some(mut targets) = Targets::load(db, message).await.map_err(|_| "Provider lookup failed")? else {
        return Ok(accounting::failure("No enabled provider found."));
    };
    let data = message.json("data").unwrap_or_default();
    let mut copies = if message.string_or_empty("providerType") == "email" {
        Copies::load(db, text(effects.project(), "$id"), key, &data).await?
    } else {
        Copies::default()
    };
    let mut plan =
        Plan { addressed: targets.addressed().await.map_err(|_| "Recipient lookup failed")?, ..Default::default() };
    if !copies.cc.is_empty() || !copies.bcc.is_empty() {
        // A primary on a later page still takes precedence over a copy.
        // Scan only jobs with copies and retain just the copy candidates.
        targets
            .pages(async |page, _| {
                for group in page.groups.values() {
                    copies.cc.retain(|r| !group.contains_key(&r.email));
                    copies.bcc.retain(|r| !group.contains_key(&r.email));
                }
                Ok(())
            })
            .await?;
        // Never promote a blind copy to a visible copy. Reserve each address
        // before any sends, including against a concurrent audience change.
        for list in [&mut copies.bcc, &mut copies.cc] {
            list.retain(|r| plan.seen.insert((false, false, r.email.clone())));
        }
        plan.copies_pending = !copies.cc.is_empty() || !copies.bcc.is_empty();
    }
    let campaign = Campaign { db, message, effects, data, copies };
    targets
        .pages(async |page, resolver| {
            let batches = plan.page(page, resolver, dns, effects, false).await?;
            campaign.run(batches, &mut plan.totals).await;
            Ok(())
        })
        .await?;
    if !plan.totals.providers.is_empty() && !plan.addressed.is_empty() {
        let groups = targets.wakes(&plan.addressed).await.map_err(|_| "Wake lookup failed")?;
        let batches = plan.page(Page { topic: None, groups }, &targets, dns, effects, true).await?;
        campaign.run(batches, &mut plan.totals).await;
    }
    effects.report(&plan.totals);
    Ok(plan.totals.finish(message))
}
