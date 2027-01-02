//! Insight, review and video SDK models.
use super::{DATETIME, Model, Models};
use serde_json::{Value, json};

fn insight() -> Model {
    let mut model = Model::named("Insight");
    model.required("$id", "string", "Insight ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Insight creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Insight update date in ISO 8601 format.", "", DATETIME);
    model.required("reportId", "string", "Parent report ID. Insights always belong to a report.", "", "5e5ea5c16897e");
    model.required("type", "string", "Insight type. One of databaseIndex (legacy), tablesDBIndex, documentsDBIndex, vectorsDBIndex, databasePerformance, sitePerformance, siteAccessibility, siteSeo, functionPerformance. The index types are engine-specific so each CTA can pair the right service+method (databases.createIndex, tablesDB.createIndex, documentsDB.createIndex, or vectorsDB.createIndex).", "", "tablesDBIndex");
    model.required("severity", "string", "Insight severity. One of info, warning, critical.", "info", "warning");
    model.required("status", "string", "Insight status. One of active, dismissed.", "active", "active");
    model.required(
        "resourceType",
        "string",
        "Type of the resource the insight is about. Plural noun, e.g. databases, sites, functions.",
        "",
        "databases",
    );
    model.required("resourceId", "string", "ID of the resource the insight is about.", "", "main");
    model.required("parentResourceType", "string", "Plural noun for the parent resource that contains the insight's resource, e.g. an insight about a column index on a table → resourceType=indexes, parentResourceType=tables. Empty when the resource has no parent.", "", "tables");
    model.required(
        "parentResourceId",
        "string",
        "ID of the parent resource. Empty when the resource has no parent.",
        "",
        "orders",
    );
    model.required("title", "string", "Insight title.", "", "Missing index on collection orders");
    model.required(
        "summary",
        "string",
        "Short markdown summary describing the insight.",
        "",
        "Queries against `orders.status` are scanning the full collection.",
    );
    model.required(
        "ctas",
        "insightCTA",
        "List of call-to-action buttons attached to this insight.",
        json!([]),
        json!([]),
    );
    model.rules["ctas"]["array"] = json!(true);
    model.optional(
        "analyzedAt",
        "datetime",
        "Time the insight was analyzed in ISO 8601 format.",
        Value::Null,
        DATETIME,
    );
    model.optional(
        "dismissedAt",
        "datetime",
        "Time the insight was dismissed in ISO 8601 format. Empty when not dismissed.",
        Value::Null,
        DATETIME,
    );
    model.optional(
        "dismissedBy",
        "string",
        "User ID that dismissed the insight. Empty when not dismissed.",
        "",
        "5e5ea5c16897e",
    );
    model
}

fn insight_c_t_a() -> Model {
    let mut model = Model::named("InsightCTA");
    model.required("label", "string", "Human-readable label for the CTA, used in UI.", "", "Create missing index");
    model.required("service", "string", "Public API service (SDK namespace) the client should invoke. Must match the engine that owns the resource — for index suggestions: databases (legacy), tablesDB, documentsDB, or vectorsDB.", "", "tablesDB");
    model.required(
        "method",
        "string",
        "Public API method on the chosen service the client should invoke when this CTA is triggered.",
        "",
        "createIndex",
    );
    model.required("params", "json", "Parameter map the client should pass to the service method when this CTA is triggered. Keys match the target API's parameter names (e.g. databaseId/tableId/columns for tablesDB, databaseId/collectionId/attributes for the legacy Databases API).", json!({}), json!({"databaseId": "main", "tableId": "orders", "key": "_idx_status", "type": "key", "columns": ["status"]}));
    model
}

fn report() -> Model {
    let mut model = Model::named("Report");
    model.required("$id", "string", "Report ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Report creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Report update date in ISO 8601 format.", "", DATETIME);
    model.required("appId", "string", "ID of the third-party app that submitted the report.", "", "5e5ea5c16897e");
    model.required(
        "type",
        "string",
        "Analyzer that produced this report. e.g. lighthouse, audit, databaseAnalyzer.",
        "",
        "lighthouse",
    );
    model.required(
        "title",
        "string",
        "Short, human-readable title for the report.",
        "",
        "Lighthouse audit for https://appwrite.io/",
    );
    model.required(
        "summary",
        "string",
        "Markdown summary describing the report.",
        "",
        "Performance score 78. 4 opportunities found.",
    );
    model.required(
        "targetType",
        "string",
        "Plural noun describing what the report analyzes, e.g. databases, sites, urls.",
        "",
        "urls",
    );
    model.required(
        "target",
        "string",
        "Free-form target identifier (URL for lighthouse, resource ID for db).",
        "",
        "https://appwrite.io/",
    );
    model.required(
        "categories",
        "string",
        "Categories covered by the report, e.g. performance, accessibility.",
        json!([]),
        json!(["performance", "accessibility"]),
    );
    model.rules["categories"]["array"] = json!(true);
    model.required("insights", "insight", "Insights nested under this report.", json!([]), json!([]));
    model.rules["insights"]["array"] = json!(true);
    model.optional("analyzedAt", "datetime", "Time the report was analyzed in ISO 8601 format.", Value::Null, DATETIME);
    model
}

fn review() -> Model {
    let mut model = Model::named("Review");
    model.required("$id", "string", "Review ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Date the review was queued, in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Review update date in ISO 8601 format.", "", DATETIME);
    model.required("repositoryId", "string", "ID of the repository the review belongs to.", "", "5e5ea5c16897e");
    model.required("providerRepositoryId", "string", "VCS (Version Control System) repository ID.", "", "583127841");
    model.required(
        "providerRepositoryOwner",
        "string",
        "VCS (Version Control System) repository owner.",
        "",
        "appwrite",
    );
    model.required("providerRepositoryName", "string", "VCS (Version Control System) repository name.", "", "appwrite");
    model.required("providerPullRequestId", "string", "Pull request number.", "", "42");
    model.required(
        "providerPullRequestAuthor",
        "string",
        "VCS login of who opened the pull request. Empty for reviews queued before it was recorded.",
        "",
        "octocat",
    );
    model.required(
        "providerCommitHash",
        "string",
        "Head commit of the pull request: the one the review was queued for, then the one it reviews.",
        "",
        "7c3f25d",
    );
    model.required(
        "providerBaseCommitHash",
        "string",
        "Base commit the head is compared with, once the review has started.",
        "",
        "b1e7d2a",
    );
    model.required(
        "trigger",
        "string",
        "What queued the review. Possible values: opened, synchronize, retry, mention.",
        "",
        "opened",
    );
    model.required(
        "status",
        "string",
        "Review status. Possible values: queued, processing, completed, skipped, failed, superseded.",
        "",
        "completed",
    );
    model.required("strength", "enum", "Strength the review runs and is billed at: the repository's when it was queued. Possible values: basic, normal, expert.", "normal", "normal");
    model.rules["strength"]["enumSDKName"] = json!("ReviewStrength");
    model.rules["strength"]["enum"] = json!(super::request::REVIEW_STRENGTH);
    model.required(
        "verdict",
        "string",
        "Review verdict once completed. Possible values: approve, request_changes, comment.",
        "",
        "comment",
    );
    model.required("tier", "string", "Merge confidence once completed, from S (best) to F.", "", "A");
    model.required("tierReason", "string", "Why the review has its tier.", "", "One minor finding is still open.");
    model.required(
        "summary",
        "string",
        "Review summary in Markdown.",
        "",
        "Looks good overall; one missing null check.",
    );
    model.required(
        "walkthrough",
        "json",
        "What each changed file does, as a list of path and change.",
        json!([]),
        json!([{"path": "src/index.ts", "change": "Adds a null check."}]),
    );
    model.rules["walkthrough"]["array"] = json!(true);
    model.required("reason", "string", "Why the review was skipped or failed.", "", "");
    model.required(
        "providerReviewId",
        "string",
        "VCS (Version Control System) review ID, once posted.",
        "",
        "1834620151",
    );
    model.required("startedAt", "datetime", "Date the review started, in ISO 8601 format.", "", DATETIME);
    model.required("completedAt", "datetime", "Date the review ended, in ISO 8601 format.", "", DATETIME);
    model.required(
        "findingsTotal",
        "integer",
        "Findings the review posted. Findings dropped before posting are not counted.",
        0,
        5,
    );
    model.required(
        "severity",
        "string",
        "Severity of the worst finding the review posted: critical, major, minor or info. Empty when it posted none.",
        "",
        "major",
    );
    model.required("findings", "reviewFinding", "Findings of the review, posted or not.", json!([]), json!([]));
    model.rules["findings"]["array"] = json!(true);
    model
}

fn review_author() -> Model {
    let mut model = Model::named("Review Author");
    model.required(
        "author",
        "string",
        "VCS login of the pull requests' author. Empty for pull requests reviewed before authors were recorded.",
        "",
        "octocat",
    );
    model.required("pulls", "integer", "Pull requests reviewed.", 0, 12);
    model.required("reviews", "integer", "Completed reviews of the pull requests.", 0, 20);
    model.required("approved", "integer", "Pull requests whose latest review approved.", 0, 9);
    model.required("approvedFirst", "integer", "Pull requests approved by their first review.", 0, 5);
    model.required("findings", "integer", "Findings posted on the pull requests.", 0, 31);
    model.required("critical", "integer", "Critical findings posted.", 0, 1);
    model.required("major", "integer", "Major findings posted.", 0, 6);
    model.required("resolved", "integer", "Findings fixed by a later commit.", 0, 22);
    model.required("dismissed", "integer", "Findings settled in their thread or dismissed by a maintainer.", 0, 4);
    model.required("tier", "string", "Average merge confidence tier of the pull requests' latest reviews: S, A, B, C, D or F. Empty when none has one.", "", "A");
    model.required("lastReviewAt", "datetime", "Date of the latest review in ISO 8601 format.", "", DATETIME);
    model
}

fn review_category() -> Model {
    let mut model = Model::named("Review Category");
    model.required("category", "string", "Finding category, such as bug, security or performance.", "", "bug");
    model.required("findings", "integer", "Findings of the category posted on pull requests.", 0, 31);
    model.required("resolved", "integer", "Findings fixed by a later commit.", 0, 18);
    model.required(
        "dismissed",
        "integer",
        "Findings settled without a change: declined in their thread, or whose thread a maintainer resolved.",
        0,
        3,
    );
    model
}

fn review_day() -> Model {
    let mut model = Model::named("Review Day");
    model.required("date", "datetime", "Start of the day, in UTC, in ISO 8601 format.", "", DATETIME);
    model.required("reviews", "integer", "Reviews completed that day.", 0, 6);
    model.required("approved", "integer", "Reviews that approved.", 0, 4);
    model.required("changesRequested", "integer", "Reviews that requested changes.", 0, 1);
    model.required("commented", "integer", "Reviews that only commented.", 0, 1);
    model.required("findings", "integer", "Findings the reviews posted.", 0, 9);
    model.required("critical", "integer", "Critical findings posted.", 0, 0);
    model.required("major", "integer", "Major findings posted.", 0, 2);
    model.required("minor", "integer", "Minor findings posted.", 0, 5);
    model.required("info", "integer", "Informational findings posted.", 0, 2);
    model.required("resolved", "integer", "Findings since fixed by a later commit.", 0, 6);
    model.required(
        "dismissed",
        "integer",
        "Findings since settled in their thread or dismissed by a maintainer.",
        0,
        1,
    );
    model
}

fn review_period() -> Model {
    let mut model = Model::named("Review Period");
    model.required("start", "datetime", "Start of the period in ISO 8601 format.", "", DATETIME);
    model.required("end", "datetime", "End of the period in ISO 8601 format.", "", DATETIME);
    model.required("pulls", "integer", "Pull requests reviewed.", 0, 42);
    model.required("reviews", "integer", "Completed reviews of the pull requests.", 0, 61);
    model.required("approved", "integer", "Pull requests whose latest review of the period approved.", 0, 35);
    model.required("approvedFirst", "integer", "Pull requests approved by their first review of the period.", 0, 24);
    model.required("findings", "integer", "Findings posted on the pull requests.", 0, 58);
    model.required("critical", "integer", "Critical findings posted.", 0, 1);
    model.required("major", "integer", "Major findings posted.", 0, 7);
    model.required("minor", "integer", "Minor findings posted.", 0, 32);
    model.required("info", "integer", "Informational findings posted.", 0, 18);
    model.required("resolved", "integer", "Findings fixed by a later commit.", 0, 41);
    model.required("dismissed", "integer", "Findings settled in their thread or dismissed by a maintainer.", 0, 6);
    model.required(
        "duration",
        "integer",
        "Median time from a review being queued to it completing, in milliseconds. 0 when no review completed.",
        0,
        134000,
    );
    model
}

fn review_repository_summary() -> Model {
    let mut model = Model::named("Review Repository Summary");
    model.required("repositoryId", "string", "ID of the repository the reviews belong to.", "", "5e5ea5c16897e");
    model.required(
        "providerRepositoryOwner",
        "string",
        "VCS repository owner, as of the latest review.",
        "",
        "appwrite",
    );
    model.required("providerRepositoryName", "string", "VCS repository name, as of the latest review.", "", "appwrite");
    model.required("pulls", "integer", "Pull requests reviewed.", 0, 42);
    model.required("reviews", "integer", "Completed reviews of the pull requests.", 0, 61);
    model.required("approved", "integer", "Pull requests whose latest review approved.", 0, 35);
    model.required("approvedFirst", "integer", "Pull requests approved by their first review.", 0, 24);
    model.required("findings", "integer", "Findings posted on the pull requests.", 0, 58);
    model.required("critical", "integer", "Critical findings posted.", 0, 1);
    model.required("major", "integer", "Major findings posted.", 0, 7);
    model.required("resolved", "integer", "Findings fixed by a later commit.", 0, 41);
    model.required("dismissed", "integer", "Findings settled in their thread or dismissed by a maintainer.", 0, 6);
    model.required("lastReviewAt", "datetime", "Date of the latest review in ISO 8601 format.", "", DATETIME);
    model
}

fn review_summary() -> Model {
    let mut model = Model::named("Review Summary");
    model.required(
        "periods",
        "reviewPeriod",
        "The range, then the same length of time before it.",
        json!([]),
        json!([]),
    );
    model.rules["periods"]["array"] = json!(true);
    model.required("days", "reviewDay", "Each day of the range, oldest first.", json!([]), json!([]));
    model.rules["days"]["array"] = json!(true);
    model.required(
        "repositories",
        "reviewRepositorySummary",
        "Each repository with a review in the range, the most reviewed pull requests first.",
        json!([]),
        json!([]),
    );
    model.rules["repositories"]["array"] = json!(true);
    model
}

fn review_event() -> Model {
    let mut model = Model::named("Review Event");
    model.required("$id", "string", "Event ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Event creation date in ISO 8601 format.", "", DATETIME);
    model.required("type", "string", "Step of the review agent, such as tool_call or sandbox.failed.", "", "tool_call");
    model.required("time", "datetime", "When the step happened, in ISO 8601 format.", "", DATETIME);
    model.required("data", "json", "Details of the step.", json!({}), "{\"tool\": \"read_file\"}");
    model
}

fn review_finding() -> Model {
    let mut model = Model::named("Review Finding");
    model.required("$id", "string", "Finding ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Finding creation date in ISO 8601 format.", "", DATETIME);
    model.required("path", "string", "Path of the file the finding is about.", "", "src/index.ts");
    model.required("startLine", "integer", "First line of the finding.", 0, 12);
    model.required("endLine", "integer", "Last line of the finding.", 0, 14);
    model.required(
        "severity",
        "string",
        "Finding severity. Possible values: info, minor, major, critical.",
        "",
        "major",
    );
    model.required("category", "string", "Finding category, such as bug, security or performance.", "", "bug");
    model.required("title", "string", "Finding title.", "", "Missing null check");
    model.required("body", "string", "Finding explanation in Markdown.", "", "`user` can be null here.");
    model.required("suggestion", "string", "Replacement for the lines, offered as a suggestion.", "", "");
    model.required("status", "string", "Finding status. Possible values: posted (open on the pull request), dropped (not posted), resolved (fixed by a later commit), dismissed (settled in its thread).", "posted", "posted");
    model.required("dropReason", "string", "Why the finding was dropped, resolved or dismissed.", "", "");
    model.required(
        "providerCommentId",
        "string",
        "VCS (Version Control System) comment the finding was posted as.",
        "",
        "",
    );
    model
}

fn review_learning() -> Model {
    let mut model = Model::named("Review Learning");
    model.required("$id", "string", "Learning ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Learning creation date in ISO 8601 format.", "", DATETIME);
    model.required(
        "repositoryId",
        "string",
        "ID of the repository whose reviews follow the learning.",
        "",
        "5e5ea5c16897e",
    );
    model.required(
        "body",
        "string",
        "What the reviewer was asked to remember.",
        "",
        "Don't flag missing error handling in scripts/.",
    );
    model.required("author", "string", "GitHub login of who asked for it.", "", "octocat");
    model.required(
        "sourceUrl",
        "string",
        "The comment it was asked in, if known.",
        "",
        "https://github.com/octocat/hello-world/pull/1#issuecomment-1",
    );
    model
}

fn review_repository() -> Model {
    let mut model = Model::named("Review Repository");
    model.required("$id", "string", "Repository ID.", "", "5e5ea5c16897e");
    model.required(
        "$createdAt",
        "datetime",
        "Date code review was turned on for the repository, in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required("$updatedAt", "datetime", "Repository update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "installationId",
        "string",
        "VCS (Version Control System) installation ID the repository is connected through.",
        "",
        "5e5ea5c16897e",
    );
    model.required("providerRepositoryId", "string", "VCS (Version Control System) repository ID.", "", "583127841");
    model.required(
        "strength",
        "enum",
        "How hard pull requests are reviewed. Possible values: basic, normal, expert.",
        "normal",
        "normal",
    );
    model.rules["strength"]["enumSDKName"] = json!("ReviewStrength");
    model.rules["strength"]["enum"] = json!(super::request::REVIEW_STRENGTH);
    model
}

fn video() -> Model {
    let mut model = Model::named("Video");
    model.required("$id", "string", "Video ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Video creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Video update date in ISO 8601 format.", "", DATETIME);
    model.required(
        "$permissions",
        "string",
        "Video permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).",
        json!([]),
        json!(["read(\"any\")"]),
    );
    model.rules["$permissions"]["array"] = json!(true);
    model.required("bucketId", "string", "Storage bucket ID holding the source file.", "", "5e5ea5c16897e");
    model.required("fileId", "string", "Source file ID.", "", "d5fg5ehg1c168g7c");
    model.required("name", "string", "Video name.", "", "Product demo");
    model.required("size", "integer", "Source file size in bytes.", 0, 23647142);
    model.required("format", "string", "Container format.", "", "MPEG-4");
    model.required("duration", "integer", "Video duration in milliseconds.", 0, 92810);
    model.required("width", "integer", "Video width in pixels.", 0, 960);
    model.required("height", "integer", "Video height in pixels.", 0, 544);
    model.required("aspectRatio", "string", "Video aspect ratio.", "", "16:9");
    model.required("videoCodec", "string", "Video codec.", "", "h264");
    model.required("videoFormat", "string", "Video format.", "", "AVC");
    model.required("videoFormatProfile", "string", "Video format profile.", "", "Baseline@L3.1");
    model.required("videoBitRate", "integer", "Video bitrate in bits per second.", 0, 564790);
    model.required("videoFrameRate", "double", "Video frame rate in frames per second.", 0, 29.97);
    model.required("videoFrameRateMode", "string", "Video frame rate mode.", "", "CFR");
    model.required("audioCodec", "string", "Audio codec.", "", "aac");
    model.required("audioFormat", "string", "Audio format.", "", "AAC");
    model.required("audioBitRate", "integer", "Audio bitrate in bits per second.", 0, 127999);
    model.required("audioSampleRate", "integer", "Audio sample rate in hertz.", 0, 48000);
    model.required("timelineStatus", "enum", "Thumbnail timeline job status: one of `pending`, `started`, `ready`, `skipped` (source has no video track) or `error`.", "pending", "ready");
    model.rules["timelineStatus"]["enum"] = json!(["pending", "started", "ready", "skipped", "error"]);
    model.rules["timelineStatus"]["enumSDKName"] = json!("VideoTimelineStatus");
    model.required(
        "timelineError",
        "string",
        "Why the timeline job failed. Empty unless `timelineStatus` is `error`.",
        "",
        "The requested file is not a valid video or audio file (ffprobe: Invalid data found when processing input)",
    );
    model.required(
        "renditions",
        "videoRendition",
        "Ready renditions of the video, lowest resolution first.",
        json!([]),
        json!([]),
    );
    model.rules["renditions"]["array"] = json!(true);
    model.required(
        "protection",
        "enum",
        "How the video is protected: `none`, or `drm` when its renditions are encrypted and play only with a licence from one of the project's video DRM providers.",
        "none",
        "none",
    );
    model.rules["protection"]["enum"] = json!(["none", "drm"]);
    model.rules["protection"]["enumSDKName"] = json!("VideoProtection");
    model
}

fn video_codec() -> Model {
    let mut model = Model::named("Video codec");
    model.required("$id", "string", "Codec ID.", "", "h264");
    model.required("name", "string", "Codec display name.", "", "H.264");
    model.required(
        "outputs",
        "enum",
        "Streaming output formats this codec may be packaged into.",
        json!([]),
        json!(["hls", "dash", "cmaf"]),
    );
    model.rules["outputs"]["array"] = json!(true);
    model.rules["outputs"]["enum"] = json!(["hls", "dash", "cmaf"]);
    model.rules["outputs"]["enumSDKName"] = json!("VideoOutput");
    model
}

fn video_profile() -> Model {
    let mut model = Model::named("Video profile");
    model.required("$id", "string", "Video profile ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Video profile creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Video profile update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Video profile name.", "", "360p");
    model.required("codec", "enum", "Video encode codec: one of `h264`, `hevc`, or `vp9`.", "h264", "h264");
    model.rules["codec"]["enum"] = json!(["h264", "hevc", "vp9"]);
    model.rules["codec"]["enumSDKName"] = json!("VideoCodecId");
    model.required("videoBitRate", "integer", "Target video bitrate in bits per second.", 0, 890000);
    model.required("audioBitRate", "integer", "Target audio bitrate in bits per second.", 0, 64000);
    model.required("width", "integer", "Target video width in pixels.", 0, 640);
    model.required("height", "integer", "Target video height in pixels.", 0, 360);
    model
}

fn video_drm_provider() -> Model {
    let mut model = Model::named("Video DRM provider");
    model.required("$id", "string", "Video DRM provider ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Video DRM provider creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Video DRM provider update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Video DRM provider name.", "", "Axinom");
    model.required("provider", "string", "DRM provider type, such as `axinom`.", "", "axinom");
    model.required("enabled", "boolean", "Whether the provider licenses protected videos.", false, true);
    model.optional(
        "options",
        "json",
        "Provider settings that are safe to read back, such as the address of a licence service. Credentials are write-only and never returned.",
        json!({}),
        json!({
            "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2",
            "widevineEndpoint": "https://tenant.drm-widevine-licensing.axprod.net/AcquireLicense",
        }),
    );
    model
}

fn video_rendition() -> Model {
    let mut model = Model::named("Video rendition");
    model.required("$id", "string", "Rendition ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Rendition creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Rendition update date in ISO 8601 format.", "", DATETIME);
    model.required("videoId", "string", "Video ID.", "", "5e5ea5c16897e");
    model.required(
        "profileId",
        "string",
        "Video profile ID this rendition was encoded against.",
        "",
        "d5fg5ehg1c168g7c",
    );
    model.required("name", "string", "Rendition name, derived from its dimensions and bitrate.", "", "1280X720@3679");
    model.required("startedAt", "datetime", "Transcoding start time in ISO 8601 format.", "", DATETIME);
    model.required("endedAt", "datetime", "Transcoding end time in ISO 8601 format.", "", DATETIME);
    model.required("width", "integer", "Rendition width in pixels.", 0, 1280);
    model.required("height", "integer", "Rendition height in pixels.", 0, 720);
    model.required("videoBitRate", "integer", "Video bitrate in bits per second.", 0, 3551000);
    model.required("audioBitRate", "integer", "Audio bitrate in bits per second.", 0, 128000);
    model.required("targetDuration", "double", "Longest segment duration in seconds.", 0, 6.006);
    model.required(
        "status",
        "enum",
        "Transcoding status: one of `pending`, `started`, `ended`, `ready`, `error` or `aborted`.",
        "pending",
        "ready",
    );
    model.rules["status"]["enum"] = json!(["pending", "started", "ended", "ready", "error", "aborted"]);
    model.rules["status"]["enumSDKName"] = json!("VideoRenditionStatus");
    model.required(
        "error",
        "string",
        "Why the rendition failed or was aborted. Empty unless `status` is `error` or `aborted`.",
        "",
        "The requested file is not a valid video or audio file (ffprobe: Invalid data found when processing input)",
    );
    model.required("progress", "integer", "Transcoding progress as a percentage, from 0 to 100.", 0, 88);
    model.required("output", "enum", "Streaming output format: `hls`, `dash`, or `cmaf`.", "hls", "hls");
    model.rules["output"]["enum"] = json!(["hls", "dash", "cmaf"]);
    model.rules["output"]["enumSDKName"] = json!("VideoOutput");
    model.required(
        "codec",
        "enum",
        "Video encode codec snapshotted from the profile at create time: one of `h264`, `hevc`, or `vp9`.",
        "h264",
        "h264",
    );
    model.rules["codec"]["enum"] = json!(["h264", "hevc", "vp9"]);
    model.rules["codec"]["enumSDKName"] = json!("VideoCodecId");
    model.required("size", "integer", "Stored rendition size in bytes.", 0, 18350080);
    model.required(
        "encryption",
        "string",
        "Encryption scheme the rendition is packaged with: `cenc` for DASH or `cbcs` for CMAF. Empty when the rendition is in the clear.",
        "",
        "cbcs",
    );
    model
}

fn video_caption() -> Model {
    let mut model = Model::named("Video caption");
    model.required("$id", "string", "Caption ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Caption creation time in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Caption update date in ISO 8601 format.", "", DATETIME);
    model.required("videoId", "string", "Video ID.", "", "5e5ea5c16897e");
    model.required("bucketId", "string", "Storage bucket ID holding the caption file.", "", "d5fg5ehg1c168g7c");
    model.required("fileId", "string", "Caption file ID.", "", "c5fg5emg1c168grr");
    model.required("name", "string", "Caption display name.", "", "English");
    model.required("language", "string", "Caption ISO 639-2 language code.", "", "eng");
    model.required("default", "boolean", "Is this the default caption track?", false, false);
    model.required("embedded", "boolean", "Was this track auto-extracted from the source container? Extracted tracks have no backing file; extraction runs once per video, so a deleted extracted track is not re-created.", false, false);
    model.required("targetDuration", "double", "Longest segment duration in seconds.", 0, 93);
    model.required(
        "status",
        "enum",
        "Packaging status: one of `pending`, `started`, `ready`, `error` or `aborted`.",
        "pending",
        "ready",
    );
    model.rules["status"]["enum"] = json!(["pending", "started", "ready", "error", "aborted"]);
    model.rules["status"]["enumSDKName"] = json!("VideoCaptionStatus");
    model.required(
        "error",
        "string",
        "Why the caption failed or was aborted. Empty unless `status` is `error` or `aborted`.",
        "",
        "Caption is not a proper .srt file (Invalid timestamp delimiter at line 2)",
    );
    model.required("size", "integer", "Stored caption size in bytes.", 0, 4096);
    model
}

fn mock() -> Model {
    let mut model = Model::named("Mock");
    model.required("result", "string", "Result message.", "", "Success");
    model
}

pub fn register_reviews_models(models: &mut Models) {
    models.insert("insight".into(), insight());
    models.insert("insightCTA".into(), insight_c_t_a());
    models.insert("report".into(), report());
    models.insert("review".into(), review());
    models.insert("reviewAuthor".into(), review_author());
    models.insert("reviewCategory".into(), review_category());
    models.insert("reviewDay".into(), review_day());
    models.insert("reviewPeriod".into(), review_period());
    models.insert("reviewRepositorySummary".into(), review_repository_summary());
    models.insert("reviewSummary".into(), review_summary());
    models.insert("reviewEvent".into(), review_event());
    models.insert("reviewFinding".into(), review_finding());
    models.insert("reviewLearning".into(), review_learning());
    models.insert("reviewRepository".into(), review_repository());
    models.insert("video".into(), video());
    models.insert("videoCodec".into(), video_codec());
    models.insert("videoProfile".into(), video_profile());
    models.insert("videoDrmProvider".into(), video_drm_provider());
    models.insert("videoRendition".into(), video_rendition());
    models.insert("videoCaption".into(), video_caption());
    models.insert("mock".into(), mock());
}
