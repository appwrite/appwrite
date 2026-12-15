<?php

/**
 * Project onboarding stages keyed by SDK method (namespace + method name, same as Appwrite\SDK\Method).
 * Values are `true` for O(1) isset() lookup in the API shutdown hook. Each key is persisted under
 * project.onboarding when the matching API call succeeds. CLI and MCP install
 * stages are also completed from x-sdk-name (and x-sdk-language for CLI) on success.
 */
return [
    // Connect — register platform
    'project.createWebPlatform' => true,
    'project.createAndroidPlatform' => true,
    'project.createApplePlatform' => true,
    'project.createWindowsPlatform' => true,
    'project.createLinuxPlatform' => true,
    // Connect — API key
    'project.createKey' => true, // TODO: Remove with the project-scoped keys endpoints
    'organization.createProjectKey' => true,
    // Connect — CLI / MCP (x-sdk-name mcp | cli | Command Line, or x-sdk-language cli).
    'cli.install' => true,
    'mcp.install' => true,
    // Connect — the project's own app or server code made more than 10 successful requests
    // (ONBOARDING_APP_REQUESTS_THRESHOLD). Counted like the project's request usage: any caller
    // except the Console team. Not an SDK method; the row keeps `count` until it completes.
    ONBOARDING_APP_REQUESTS => true,

    // Auth
    'users.create' => true,
    'account.create' => true,
    'account.createAnonymousSession' => true,
    'teams.create' => true,

    // Databases — tablesDB
    'tablesDB.create' => true,
    'tablesDB.createTable' => true,
    'tablesDB.createRow' => true,
    // Databases — documentsDB
    'documentsDB.create' => true,
    'documentsDB.createCollection' => true,
    'documentsDB.createDocument' => true,
    // Databases — vectorsDB
    'vectorsDB.create' => true,
    'vectorsDB.createCollection' => true,
    'vectorsDB.createDocument' => true,
    // Databases — legacy
    'databases.create' => true,
    'databases.createCollection' => true,
    'databases.createDocument' => true,
    // Databases — dedicated
    'mysql.create' => true,
    'postgresql.create' => true,
    'mongo.create' => true,

    // Storage
    'storage.createBucket' => true,
    'storage.createFile' => true,

    // Functions
    'functions.create' => true,
    // Deployment-creation SDK methods; OR them in the UI for a single
    // "created a deployment" milestone.
    'functions.createDeployment' => true,
    'functions.createTemplateDeployment' => true,
    'functions.createVcsDeployment' => true,
    'functions.updateFunctionDeployment' => true,

    // Messaging
    'messaging.createTopic' => true,
    'messaging.createMailgunProvider' => true,
    'messaging.createSendgridProvider' => true,
    'messaging.createSesProvider' => true,
    'messaging.createResendProvider' => true,
    'messaging.createSmtpProvider' => true,
    'messaging.createSMTPProvider' => true,
    'messaging.createBirdEmailProvider' => true,
    'messaging.createMsg91Provider' => true,
    'messaging.createTelesignProvider' => true,
    'messaging.createTextmagicProvider' => true,
    'messaging.createTwilioProvider' => true,
    'messaging.createVonageProvider' => true,
    'messaging.createBirdSMSProvider' => true,
    'messaging.createFcmProvider' => true,
    'messaging.createFCMProvider' => true,
    'messaging.createApnsProvider' => true,
    'messaging.createAPNSProvider' => true,

    // Sites
    'sites.create' => true,
    // Deployment-creation SDK methods; OR them in the UI for a single
    // "created a deployment" milestone.
    'sites.createDeployment' => true,
    'sites.createTemplateDeployment' => true,
    'sites.createVcsDeployment' => true,
    'sites.updateSiteDeployment' => true,

    // Videos
    'videos.create' => true,
    'project.createVideoProfile' => true,
    'videos.createRendition' => true,
    'videos.createCaption' => true,
    'videos.getTimeline' => true,
    // Master-manifest SDK methods; OR them in the UI for a single
    // "played a video" milestone.
    'videos.getHlsManifest' => true,
    'videos.getDashManifest' => true,
    'videos.getCmafHlsManifest' => true,
    'videos.getCmafDashManifest' => true,

    // Analytics (Cloud). An event also completes the property step in the UI,
    // since a site with analytics on gets its property without this call.
    'analytics.createProperty' => true,
    'analytics.createEvent' => true,

    // Monitors — probe monitors are Cloud, usage monitors are in every edition.
    // OR them in the UI for a single "created a monitor" milestone.
    'monitors.createHttpMonitor' => true,
    'monitors.createDnsMonitor' => true,
    'monitors.createTcpMonitor' => true,
    'monitors.createSmtpMonitor' => true,
    'monitors.createUsageMonitor' => true,

    // Reviews — adding a repository or reviewing every new one turns code review on.
    'reviews.createRepository' => true,
    'reviews.updateInstallation' => true,
];
