//! Tells the clients and consoles that listen to a video what changed.
//!
//! Mirrors `Appwrite\Event\Event::generateEvents()`, `Appwrite\Event\Realtime::trigger()` and
//! `Appwrite\Messaging\Adapter\Realtime` for the events of the videos service.

use async_trait::async_trait;
use redis::aio::ConnectionManager;
use serde_json::{Map, Value, json};
use utopia_database::datetime::Timestamp;

/// Where Realtime messages go.
#[async_trait]
pub trait Realtime: Send + Sync {
    async fn publish(&self, message: &Value) -> Result<(), String>;
}

/// The Realtime server's Redis channel; without a connection nothing is sent.
pub struct Redis(Option<ConnectionManager>);

impl Redis {
    pub async fn connect(dsn: Option<&str>) -> Result<Self, String> {
        let Some(dsn) = dsn else {
            return Ok(Self(None));
        };
        let client = redis::Client::open(dsn).map_err(|error| format!("pubsub redis config: {error}"))?;
        let manager =
            client.get_connection_manager().await.map_err(|error| format!("pubsub redis connect: {error}"))?;
        Ok(Self(Some(manager)))
    }
}

#[async_trait]
impl Realtime for Redis {
    async fn publish(&self, message: &Value) -> Result<(), String> {
        let Some(mut connection) = self.0.clone() else {
            return Ok(());
        };
        redis::cmd("PUBLISH")
            .arg("realtime")
            .arg(message.to_string())
            .exec_async(&mut connection)
            .await
            .map_err(|error| error.to_string())
    }
}

/// What changed. `videos.[videoId]…update`, but for a caption found in the source, which is new.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<'a> {
    Video { video: &'a str },
    Timeline { video: &'a str },
    Rendition { video: &'a str, rendition: &'a str },
    Caption { video: &'a str, caption: &'a str },
    NewCaption { video: &'a str, caption: &'a str },
}

impl Change<'_> {
    /// Every name the event is subscribed to by, the concrete one first.
    fn events(self) -> Vec<String> {
        let wildcards = |video: &str| [format!("videos.{video}"), "videos.*".to_owned()];
        match self {
            Self::Video { video } => {
                [[format!("videos.{video}.update"), "videos.*.update".to_owned()], wildcards(video)].concat()
            }
            Self::Timeline { video } => [
                [format!("videos.{video}.timelines.update"), "videos.*.timelines.update".to_owned()],
                [format!("videos.{video}.timelines"), "videos.*.timelines".to_owned()],
                wildcards(video),
            ]
            .concat(),
            Self::Rendition { .. } | Self::Caption { .. } | Self::NewCaption { .. } => {
                let (video, kind, id) = self.nested().unwrap_or_default();
                let named = |suffix: &str| {
                    [(video, id), ("*", "*"), (video, "*"), ("*", id)]
                        .map(|(video, id)| format!("videos.{video}.{kind}.{id}{suffix}"))
                };
                let mut events = named(&format!(".{}", self.action())).to_vec();
                events.extend(named(""));
                events.extend(wildcards(video));
                events
            }
        }
    }

    fn channels(self, project: &str) -> Vec<String> {
        let video = match self {
            Self::Video { video }
            | Self::Timeline { video }
            | Self::Rendition { video, .. }
            | Self::Caption { video, .. }
            | Self::NewCaption { video, .. } => video,
        };
        let mut channels = vec!["videos".to_owned(), format!("videos.{video}")];
        if let Some((_, kind, id)) = self.nested() {
            channels.push(format!("videos.{video}.{kind}"));
            channels.push(format!("videos.{video}.{kind}.{id}"));
        }
        // Consoles listen on `console` and pick a project's events out by its own channel.
        channels.push("console".to_owned());
        channels.push(format!("projects.{project}"));
        channels.push(format!("videos.{}", self.action()));
        channels.push(format!("videos.{video}.{}", self.action()));
        channels
    }

    fn nested(&self) -> Option<(&str, &'static str, &str)> {
        match self {
            Self::Video { .. } | Self::Timeline { .. } => None,
            Self::Rendition { video, rendition } => Some((video, "renditions", rendition)),
            Self::Caption { video, caption } | Self::NewCaption { video, caption } => {
                Some((video, "captions", caption))
            }
        }
    }

    fn action(&self) -> &'static str {
        if matches!(self, Self::NewCaption { .. }) { "create" } else { "update" }
    }
}

/// The messages announcing `change`: one to the consoles that can read the project, one to the
/// clients that can read the video. An audience without a role has nobody in it.
pub fn messages(
    change: Change<'_>,
    project: &str,
    console_roles: &[String],
    video_roles: &[String],
    payload: &Map<String, Value>,
) -> Vec<Value> {
    let events = change.events();
    let channels = change.channels(project);
    let timestamp = Timestamp::now().format_tz();
    [("console", console_roles), (project, video_roles)]
        .into_iter()
        .filter(|(_, roles)| !roles.is_empty())
        .map(|(project, roles)| {
            json!({
                "project": project,
                "roles": roles,
                "permissionsChanged": false,
                "userId": null,
                "data": {
                    "events": events,
                    "channels": channels,
                    "timestamp": timestamp,
                    "payload": payload,
                },
            })
        })
        .collect()
}

/// `fields` of a row of `collection` as the API responds with it: Realtime sends the stored row, so
/// the response model's units and types are applied here.
pub fn respond(collection: &str, mut fields: Map<String, Value>) -> Map<String, Value> {
    let number = |fields: &Map<String, Value>, key: &str| match fields.get(key) {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => numeric(text),
        _ => None,
    };
    match collection {
        "videos" => {
            let rate = |key: &str| fields.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
            let fps = frames(&rate("videoFrameRate"));
            let hertz = hertz(&rate("audioSampleRate"));
            fields.insert("videoFrameRate".into(), json!((fps * 1000.0).round() / 1000.0));
            fields.insert("audioSampleRate".into(), json!(hertz));
        }
        "videosRenditions" => {
            for key in ["videoBitRate", "audioBitRate"] {
                if let Some(kilobits) = fields.get(key).and_then(Value::as_i64) {
                    fields.insert(key.into(), json!(kilobits * 1000));
                }
            }
            #[expect(clippy::cast_possible_truncation, reason = "a percentage")]
            let progress = number(&fields, "progress").unwrap_or_default() as i64;
            fields.insert("progress".into(), json!(progress));
            let target = number(&fields, "targetDuration").unwrap_or_default();
            fields.insert("targetDuration".into(), json!(target));
        }
        "videosCaptions" => {
            let uploaded = fields.get("fileId").and_then(Value::as_str).is_some_and(|id| !id.is_empty());
            fields.insert("embedded".into(), json!(!uploaded));
            let language = fields.get("code").cloned().unwrap_or_else(|| json!(""));
            fields.insert("language".into(), language);
            let target = number(&fields, "targetDuration").unwrap_or_default();
            fields.insert("targetDuration".into(), json!(target));
        }
        _ => {}
    }
    fields
}

fn numeric(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|number| number.is_finite())
}

/// `30`, or a ratio such as `30000/1001`.
fn frames(rate: &str) -> f64 {
    let ratio = || {
        let (numerator, denominator) = rate.split_once('/')?;
        let denominator = numeric(denominator).filter(|denominator| *denominator > 0.0)?;
        Some(numeric(numerator)? / denominator)
    };
    numeric(rate).or_else(ratio).unwrap_or_default()
}

/// `48000`, or `48 kHz` as older rows have it.
fn hertz(rate: &str) -> i64 {
    let rate = rate.to_ascii_lowercase();
    let hertz = numeric(&rate).or_else(|| Some(numeric(rate.strip_suffix("khz")?)? * 1000.0)).unwrap_or_default();
    #[expect(clippy::cast_possible_truncation, reason = "an audio sample rate")]
    let whole = hertz.round() as i64;
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As PHP's `Event::generateEvents()` lists them.
    #[test]
    fn an_event_is_named_as_php_names_it() {
        assert_eq!(
            Change::NewCaption { video: "v1", caption: "c1" }.events(),
            [
                "videos.v1.captions.c1.create",
                "videos.*.captions.*.create",
                "videos.v1.captions.*.create",
                "videos.*.captions.c1.create",
                "videos.v1.captions.c1",
                "videos.*.captions.*",
                "videos.v1.captions.*",
                "videos.*.captions.c1",
                "videos.v1",
                "videos.*",
            ]
        );
        assert_eq!(
            Change::Timeline { video: "v1" }.events(),
            [
                "videos.v1.timelines.update",
                "videos.*.timelines.update",
                "videos.v1.timelines",
                "videos.*.timelines",
                "videos.v1",
                "videos.*",
            ]
        );
        assert_eq!(
            Change::Video { video: "v1" }.events(),
            ["videos.v1.update", "videos.*.update", "videos.v1", "videos.*"]
        );
    }

    #[test]
    fn a_change_reaches_the_consoles_of_the_project_and_the_readers_of_the_video() {
        let change = Change::Rendition { video: "v1", rendition: "r1" };
        let roles = ["team:t1".to_owned()];
        let any = ["any".to_owned()];
        let payload = Map::from_iter([("$id".to_owned(), json!("r1"))]);
        let sent = messages(change, "p1", &roles, &any, &payload);

        assert_eq!(sent.len(), 2);
        assert_eq!((&sent[0]["project"], &sent[0]["roles"]), (&json!("console"), &json!(["team:t1"])));
        assert_eq!((&sent[1]["project"], &sent[1]["roles"]), (&json!("p1"), &json!(["any"])));
        assert_eq!(
            sent[1]["data"]["channels"],
            json!([
                "videos",
                "videos.v1",
                "videos.v1.renditions",
                "videos.v1.renditions.r1",
                "console",
                "projects.p1",
                "videos.update",
                "videos.v1.update",
            ])
        );
        assert_eq!(sent[1]["data"]["payload"]["$id"], "r1");

        let private = messages(change, "p1", &roles, &[], &payload);
        assert_eq!(private.len(), 1, "a video nobody can read is announced to the console alone");
        assert_eq!(private[0]["project"], "console");
    }

    #[test]
    fn a_row_is_sent_in_the_units_the_api_responds_with() {
        let row = |value: Value| value.as_object().unwrap().clone();

        let video = respond("videos", row(json!({"videoFrameRate": "30000/1001", "audioSampleRate": "44.1 kHz"})));
        assert_eq!((&video["videoFrameRate"], &video["audioSampleRate"]), (&json!(29.97), &json!(44100)));

        let rendition = json!({"videoBitRate": 2500, "audioBitRate": null, "progress": "42", "targetDuration": "4"});
        let rendition = respond("videosRenditions", row(rendition));
        assert_eq!(rendition["videoBitRate"], 2_500_000);
        assert_eq!(rendition["audioBitRate"], Value::Null);
        assert_eq!((&rendition["progress"], &rendition["targetDuration"]), (&json!(42), &json!(4.0)));

        let caption = respond("videosCaptions", row(json!({"code": "eng", "fileId": null, "targetDuration": null})));
        assert_eq!((&caption["embedded"], &caption["language"]), (&json!(true), &json!("eng")));
        assert_eq!(caption["targetDuration"], 0.0);
    }
}
