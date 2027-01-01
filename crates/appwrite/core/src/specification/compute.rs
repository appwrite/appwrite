//! Token, team, compute and VCS response contracts.
use super::{DATETIME, Model, Models};
use serde_json::{Value, json};

fn provider_deployment_settings(model: &mut Model) {
    model.required("providerSilentMode", "boolean", "Is VCS (Version Control System) connection is in silent mode? When in silence mode, no comments will be posted on the repository pull or merge requests", false, false);
    model.required(
        "providerComments",
        "boolean",
        "Whether a build summary is posted on pull requests. Commit statuses are still reported when disabled.",
        true,
        true,
    );
    model.required(
        "providerDeployments",
        "boolean",
        "Whether pushes that match the branch and path rules are deployed automatically.",
        true,
        true,
    );
    model.required("providerStatuses", "boolean", "Whether the build status is reported on each commit.", true, true);
    model.required("providerBranches", "string", "List of branch name patterns that trigger automatic deployments. Supports glob wildcards. Empty list deploys on all branches.", json!([]), json!(["main", "feat/*"]));
    model.rules["providerBranches"]["array"] = json!(true);
    model.required("providerPaths", "string", "List of file path patterns that trigger automatic deployments. Supports glob wildcards. Empty list deploys on all file changes.", json!([]), json!(["src/**", "!docs/**"]));
    model.rules["providerPaths"]["array"] = json!(true);
    model.required(
        "buildSpecification",
        "string",
        "Machine specification for deployment builds.",
        "s-1vcpu-512mb",
        "s-1vcpu-512mb",
    );
}

fn template_repository(model: &mut Model) {
    model.required("vcsProvider", "string", "VCS (Version Control System) Provider.", "", "github");
    model.required("providerRepositoryId", "string", "VCS (Version Control System) Repository ID", "", "templates");
    model.required("providerOwner", "string", "VCS (Version Control System) Owner.", "", "appwrite");
    model.required("providerVersion", "string", "VCS (Version Control System) branch version (tag).", "", "main");
}

fn resource_token() -> Model {
    let mut model = Model::named("ResourceToken");
    model.required("$id", "string", "Token ID.", "", "bb8ea5c16897e");
    model.required("$createdAt", "datetime", "Token creation date in ISO 8601 format.", "", DATETIME);
    model.required("resourceId", "string", "Resource ID.", "", "5e5ea5c168bb8:5e5ea5c168bb8");
    model.required("resourceType", "string", "Resource type.", "", "files");
    model.required("expire", "datetime", "Token expiration date in ISO 8601 format.", "", DATETIME);
    model.required("secret", "string", "JWT encoded string.", "", "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c");
    model.rules["secret"]["format"] = json!("password");
    model.required(
        "accessedAt",
        "datetime",
        "Most recent access date in ISO 8601 format. This attribute is only updated again after 24 hours.",
        "",
        DATETIME,
    );
    model
}

fn team() -> Model {
    let mut model = Model::named("Team");
    model.required("$id", "string", "Team ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Team creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Team update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Team name.", "", "VIP");
    model.required("total", "integer", "Total number of team members.", 0, 7);
    model.required(
        "prefs",
        "preferences",
        "Team preferences as a key-value object",
        json!({}),
        json!({"theme": "pink", "timezone": "UTC"}),
    );
    model
}

fn membership() -> Model {
    let mut model = Model::named("Membership");
    model.required("$id", "string", "Membership ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Membership creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Membership update date in ISO 8601 format.", "", DATETIME);
    model.required("userId", "string", "User ID.", "", "5e5ea5c16897e");
    model.required(
        "userName",
        "string",
        "User name. Hide this attribute by toggling membership privacy in the Console.",
        "",
        "John Doe",
    );
    model.required(
        "userEmail",
        "string",
        "User email address. Hide this attribute by toggling membership privacy in the Console.",
        "",
        "john@appwrite.io",
    );
    model.required(
        "userPhone",
        "string",
        "User phone number. Hide this attribute by toggling membership privacy in the Console.",
        "",
        "+1 555 555 5555",
    );
    model.required("teamId", "string", "Team ID.", "", "5e5ea5c16897e");
    model.required("teamName", "string", "Team name.", "", "VIP");
    model.required(
        "invited",
        "datetime",
        "Date, the user has been invited to join the team in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "joined",
        "datetime",
        "Date, the user has accepted the invitation to join the team in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "confirm",
        "boolean",
        "User confirmation status, true if the user has joined the team or false otherwise.",
        false,
        false,
    );
    model.required("mfa", "boolean", "Multi factor authentication status, true if the user has MFA enabled or false otherwise. Hide this attribute by toggling membership privacy in the Console.", false, false);
    model.required("userAccessedAt", "datetime", "Most recent access date in ISO 8601 format. Show this attribute by toggling membership privacy in the Console.", "", DATETIME);
    model.required("roles", "string", "User list of roles", json!([]), json!(["owner"]));
    model.rules["roles"]["array"] = json!(true);
    model
}

fn site() -> Model {
    let mut model = Model::named("Site");
    model.required("$id", "string", "Site ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Site creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Site update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Site name.", "", "My Site");
    model.required(
        "description",
        "string",
        "Optional description for the site.",
        "",
        "Marketing site for the spring launch.",
    );
    model.required("enabled", "boolean", "Site enabled.", true, false);
    model.required("live", "boolean", "Is the site deployed with the latest configuration? This is set to false if you've changed an environment variables, entrypoint, commands, or other settings that needs redeploy to be applied. When the value is false, redeploy the site to update it with the latest configuration.", true, false);
    model.required(
        "logging",
        "boolean",
        "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, request logs will exclude logs and errors, and site responses will be slightly faster.",
        true,
        false,
    );
    model.required("framework", "string", "Site framework.", "", "react");
    model.required(
        "deploymentRetention",
        "integer",
        "How many days to keep the non-active deployments before they will be automatically deleted.",
        0,
        7,
    );
    model.required("deploymentId", "string", "Site's active deployment ID.", "", "5e5ea5c16897e");
    model.required(
        "deploymentCreatedAt",
        "datetime",
        "Active deployment creation date in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required(
        "deploymentScreenshotLight",
        "string",
        "Screenshot of active deployment with light theme preference file ID.",
        "",
        "5e5ea5c16897e",
    );
    model.required(
        "deploymentScreenshotDark",
        "string",
        "Screenshot of active deployment with dark theme preference file ID.",
        "",
        "5e5ea5c16897e",
    );
    model.required("latestDeploymentId", "string", "Site's latest deployment ID.", "", "5e5ea5c16897e");
    model.required(
        "latestDeploymentCreatedAt",
        "datetime",
        "Latest deployment creation date in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required("latestDeploymentStatus", "string", "Status of latest deployment. Possible values are \"waiting\", \"processing\", \"building\", \"ready\", and \"failed\".", "", "ready");
    model.required("scopes", "string", "Allowed permission scopes.", json!([]), "users.read");
    model.rules["scopes"]["array"] = json!(true);
    model.required("vars", "variable", "Site variables.", json!([]), json!([]));
    model.rules["vars"]["array"] = json!(true);
    model.required("timeout", "integer", "Site request timeout in seconds.", 15, 300);
    model.required(
        "installCommand",
        "string",
        "The install command used to install the site dependencies.",
        "",
        "npm install",
    );
    model.required("buildCommand", "string", "The build command used to build the site.", "", "npm run build");
    model.required(
        "startCommand",
        "string",
        "Custom command to use when starting site runtime.",
        "",
        "node custom-server.mjs",
    );
    model.required("outputDirectory", "string", "The directory where the site build output is located.", "", "build");
    model.required(
        "installationId",
        "string",
        "Site VCS (Version Control System) installation id.",
        "",
        "6m40at4ejk5h2u9s1hboo",
    );
    model.required("providerRepositoryId", "string", "VCS (Version Control System) Repository ID", "", "appwrite");
    model.required("providerBranch", "string", "VCS (Version Control System) branch name", "", "main");
    model.required(
        "providerRootDirectory",
        "string",
        "Path to site in VCS (Version Control System) repository",
        "",
        "sites/helloWorld",
    );
    provider_deployment_settings(&mut model);
    model.required(
        "runtimeSpecification",
        "string",
        "Machine specification for SSR executions.",
        "s-1vcpu-512mb",
        "s-1vcpu-512mb",
    );
    model.required("buildRuntime", "string", "Site build runtime.", "", "node-22");
    model.required("adapter", "string", "Site framework adapter.", Value::Null, "static");
    model.required(
        "fallbackFile",
        "string",
        "Name of fallback file to use instead of 404 page. If null, Appwrite 404 page will be displayed.",
        Value::Null,
        "index.html",
    );
    model
}

fn template_site() -> Model {
    let mut model = Model::named("Template Site");
    model.required("key", "string", "Site Template ID.", "", "starter");
    model.required("name", "string", "Site Template Name.", "", "Starter site");
    model.required(
        "tagline",
        "string",
        "Short description of template",
        "",
        "Minimal web app integrating with Appwrite.",
    );
    model.optional("demoUrl", "string", "URL hosting a template demo.", "", "https://nextjs-starter.appwrite.network/");
    model.required(
        "screenshotDark",
        "string",
        "File URL with preview screenshot in dark theme preference.",
        "",
        "https://cloud.appwrite.io/images/sites/templates/template-for-blog-dark.png",
    );
    model.required(
        "screenshotLight",
        "string",
        "File URL with preview screenshot in light theme preference.",
        "",
        "https://cloud.appwrite.io/images/sites/templates/template-for-blog-light.png",
    );
    model.required("useCases", "string", "Site use cases.", json!([]), "Starter");
    model.rules["useCases"]["array"] = json!(true);
    model.required(
        "frameworks",
        "templateFramework",
        "List of frameworks that can be used with this template.",
        json!([]),
        json!([]),
    );
    model.rules["frameworks"]["array"] = json!(true);
    template_repository(&mut model);
    model.required("variables", "templateVariable", "Site variables.", json!([]), json!([]));
    model.rules["variables"]["array"] = json!(true);
    model.required("scopes", "string", "Site scopes.", json!([]), "users.read");
    model.rules["scopes"]["array"] = json!(true);
    model
}

fn template_framework() -> Model {
    let mut model = Model::named("Template Framework");
    model.required("key", "string", "Parent framework key.", "", "sveltekit");
    model.required("name", "string", "Framework Name.", "", "SvelteKit");
    model.required(
        "installCommand",
        "string",
        "The install command used to install the dependencies.",
        "",
        "npm install",
    );
    model.required("buildCommand", "string", "The build command used to build the deployment.", "", "npm run build");
    model.required("outputDirectory", "string", "The output directory to store the build output.", "", "./build");
    model.required(
        "providerRootDirectory",
        "string",
        "Path to site in VCS (Version Control System) repository",
        "",
        "./svelte-kit/starter",
    );
    model.required("buildRuntime", "string", "Runtime used during build step of template.", "", "node-22");
    model.required("adapter", "string", "Site framework runtime", "", "ssr");
    model.optional(
        "fallbackFile",
        "string",
        "Fallback file for SPA. Only relevant for static serve runtime.",
        Value::Null,
        "index.html",
    );
    model
}

fn function() -> Model {
    let mut model = Model::named("Function");
    model.required("$id", "string", "Function ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Function creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Function update date in ISO 8601 format.", "", DATETIME);
    model.required("execute", "string", "Execution permissions.", json!([]), "users");
    model.rules["execute"]["array"] = json!(true);
    model.required("name", "string", "Function name.", "", "My Function");
    model.required(
        "description",
        "string",
        "Optional description for the function.",
        "",
        "Sends a welcome email to newly registered users.",
    );
    model.required("enabled", "boolean", "Function enabled.", true, false);
    model.required("live", "boolean", "Is the function deployed with the latest configuration? This is set to false if you've changed an environment variables, entrypoint, commands, or other settings that needs redeploy to be applied. When the value is false, redeploy the function to update it with the latest configuration.", true, false);
    model.required(
        "logging",
        "boolean",
        "Deprecated: on Appwrite Cloud, read code output in runtime logs instead. When disabled, executions will exclude logs and errors, and will be slightly faster.",
        true,
        false,
    );
    model.required("runtime", "string", "Function execution and build runtime.", "", "python-3.8");
    model.required(
        "deploymentRetention",
        "integer",
        "How many days to keep the non-active deployments before they will be automatically deleted.",
        0,
        7,
    );
    model.required("deploymentId", "string", "Function's active deployment ID.", "", "5e5ea5c16897e");
    model.required(
        "deploymentCreatedAt",
        "datetime",
        "Active deployment creation date in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required("latestDeploymentId", "string", "Function's latest deployment ID.", "", "5e5ea5c16897e");
    model.required(
        "latestDeploymentCreatedAt",
        "datetime",
        "Latest deployment creation date in ISO 8601 format.",
        "",
        DATETIME,
    );
    model.required("latestDeploymentStatus", "string", "Status of latest deployment. Possible values are \"waiting\", \"processing\", \"building\", \"ready\", and \"failed\".", "", "ready");
    model.required("scopes", "string", "Allowed permission scopes.", json!([]), "users.read");
    model.rules["scopes"]["array"] = json!(true);
    model.required("vars", "variable", "Function variables.", json!([]), json!([]));
    model.rules["vars"]["array"] = json!(true);
    model.required("events", "string", "Function trigger events.", json!([]), "account.create");
    model.rules["events"]["array"] = json!(true);
    model.required("schedule", "string", "Function execution schedule in CRON format.", "", "5 4 * * *");
    model.optional(
        "interval",
        "integer",
        "Minutes between scheduled executions. 0 when the function has no interval.",
        0,
        60,
    );
    model.required("timeout", "integer", "Function execution timeout in seconds.", 15, 300);
    model.required("entrypoint", "string", "The entrypoint file used to execute the deployment.", "", "index.js");
    model.required("commands", "string", "The build command used to build the deployment.", "", "npm install");
    model.required(
        "framework",
        "string",
        "Web framework the function runs, such as `express`. Empty for a function written for the Appwrite runtime.",
        "",
        "express",
    );
    model.required("version", "string", "Version of Open Runtimes used for the function.", "v5", "v2");
    model.required(
        "installationId",
        "string",
        "Function VCS (Version Control System) installation id.",
        "",
        "6m40at4ejk5h2u9s1hboo",
    );
    model.required("providerRepositoryId", "string", "VCS (Version Control System) Repository ID", "", "appwrite");
    model.required("providerBranch", "string", "VCS (Version Control System) branch name", "", "main");
    model.required(
        "providerRootDirectory",
        "string",
        "Path to function in VCS (Version Control System) repository",
        "",
        "functions/helloWorld",
    );
    provider_deployment_settings(&mut model);
    model.required(
        "runtimeSpecification",
        "string",
        "Machine specification for executions.",
        "s-1vcpu-512mb",
        "s-1vcpu-512mb",
    );
    model
}

fn template_function() -> Model {
    let mut model = Model::named("Template Function");
    model.required("icon", "string", "Function Template Icon.", "", "icon-lightning-bolt");
    model.required("id", "string", "Function Template ID.", "", "starter");
    model.required("name", "string", "Function Template Name.", "", "Starter function");
    model.required("tagline", "string", "Function Template Tagline.", "", "A simple function to get started.");
    model.required("permissions", "string", "Execution permissions.", json!([]), "any");
    model.rules["permissions"]["array"] = json!(true);
    model.required("events", "string", "Function trigger events.", json!([]), "account.create");
    model.rules["events"]["array"] = json!(true);
    model.required("cron", "string", "Function execution schedult in CRON format.", "", "0 0 * * *");
    model.required("timeout", "integer", "Function execution timeout in seconds.", 15, 300);
    model.required("useCases", "string", "Function use cases.", json!([]), "Starter");
    model.rules["useCases"]["array"] = json!(true);
    model.required(
        "runtimes",
        "templateRuntime",
        "List of runtimes that can be used with this template.",
        json!([]),
        json!([]),
    );
    model.rules["runtimes"]["array"] = json!(true);
    model.required(
        "instructions",
        "string",
        "Function Template Instructions.",
        "",
        "For documentation and instructions check out <link>.",
    );
    template_repository(&mut model);
    model.required("variables", "templateVariable", "Function variables.", json!([]), json!([]));
    model.rules["variables"]["array"] = json!(true);
    model.required("scopes", "string", "Function scopes.", json!([]), "users.read");
    model.rules["scopes"]["array"] = json!(true);
    model
}

fn template_runtime() -> Model {
    let mut model = Model::named("Template Runtime");
    model.required("name", "string", "Runtime Name.", "", "node-19.0");
    model.required("commands", "string", "The build command used to build the deployment.", "", "npm install");
    model.required("entrypoint", "string", "The entrypoint file used to execute the deployment.", "", "index.js");
    model.required(
        "providerRootDirectory",
        "string",
        "Path to function in VCS (Version Control System) repository",
        "",
        "node/starter",
    );
    model
}

fn template_variable() -> Model {
    let mut model = Model::named("Template Variable");
    model.required("name", "string", "Variable Name.", "", "APPWRITE_DATABASE_ID");
    model.required(
        "description",
        "string",
        "Variable Description.",
        "",
        "The ID of the Appwrite database that contains the collection to sync.",
    );
    model.required("value", "string", "Variable Value.", "", "512");
    model.required(
        "secret",
        "boolean",
        "Variable secret flag. Secret variables can only be updated or deleted, but never read.",
        false,
        false,
    );
    model.required("placeholder", "string", "Variable Placeholder.", "", "64a55...7b912");
    model.required("required", "boolean", "Is the variable required?", false, false);
    model.required("type", "string", "Variable Type.", "", "password");
    model
}

fn installation() -> Model {
    let mut model = Model::named("Installation");
    model.required("$id", "string", "Function ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Function creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Function update date in ISO 8601 format.", "", DATETIME);
    model.required("provider", "string", "VCS (Version Control System) provider name.", json!([]), "github");
    model.required("organization", "string", "VCS (Version Control System) organization name.", json!([]), "appwrite");
    model.required("providerInstallationId", "string", "VCS (Version Control System) installation ID.", "", "5322");
    model.required("organizationUrl", "string", "VCS (Version Control System) organization URL. Points at the configured instance, which is not the provider's own host for a self-hosted install.", "", "https://github.com/appwrite");
    model.required(
        "personal",
        "boolean",
        "Whether the installation belongs to a personal account rather than an organization.",
        false,
        false,
    );
    model.required(
        "reviewNewRepositories",
        "boolean",
        "Whether code review is turned on for repositories added to the installation later.",
        false,
        false,
    );
    model
}

fn provider_repository() -> Model {
    let mut model = Model::named("ProviderRepository");
    model.required("id", "string", "VCS (Version Control System) repository ID.", "", "5e5ea5c16897e");
    model.required("name", "string", "VCS (Version Control System) repository name.", "", "appwrite");
    model.required("organization", "string", "VCS (Version Control System) organization name", json!([]), "appwrite");
    model.required("provider", "string", "VCS (Version Control System) provider name.", "", "github");
    model.required("private", "boolean", "Is VCS (Version Control System) repository private?", false, true);
    model.required(
        "defaultBranch",
        "string",
        "VCS (Version Control System) repository's default branch name.",
        "",
        "main",
    );
    model.required(
        "providerInstallationId",
        "string",
        "VCS (Version Control System) installation ID.",
        "",
        "108104697",
    );
    model.required(
        "authorized",
        "boolean",
        "Is VCS (Version Control System) repository authorized for the installation?",
        false,
        true,
    );
    model.required("pushedAt", "datetime", "Last commit date in ISO 8601 format.", "datetime", "datetime");
    model.required(
        "variables",
        "string",
        "Environment variables found in .env files",
        json!([]),
        json!(["PORT", "NODE_ENV"]),
    );
    model.rules["variables"]["array"] = json!(true);
    model
}

fn provider_repository_framework() -> Model {
    let mut model = provider_repository();
    model.name = "ProviderRepositoryFramework".into();
    model.required("framework", "string", "Auto-detected framework. Empty if type is not \"framework\".", "", "nextjs");
    model
}

fn provider_repository_runtime() -> Model {
    let mut model = provider_repository();
    model.name = "ProviderRepositoryRuntime".into();
    model.required("runtime", "string", "Auto-detected runtime. Empty if type is not \"runtime\".", "", "node-22");
    model
}

fn detection_framework() -> Model {
    let mut model = Model::named("DetectionFramework");
    model.conditions.insert("type".into(), json!("framework"));
    model.required("type", "enum", "Repository detection type.", "framework", "framework");
    model.rules["type"]["enum"] = json!(["framework"]);
    model.optional("variables", "detectionVariable", "Environment variables found in .env files", json!([]), json!({}));
    model.rules["variables"]["array"] = json!(true);
    model.required("framework", "string", "Framework", "", "nuxt");
    model.required("installCommand", "string", "Site Install Command", "", "npm install");
    model.required("buildCommand", "string", "Site Build Command", "", "npm run build");
    model.required("outputDirectory", "string", "Site Output Directory", "", "dist");
    model
}

fn detection_runtime() -> Model {
    let mut model = Model::named("DetectionRuntime");
    model.conditions.insert("type".into(), json!("runtime"));
    model.required("type", "enum", "Repository detection type.", "runtime", "runtime");
    model.rules["type"]["enum"] = json!(["runtime"]);
    model.optional("variables", "detectionVariable", "Environment variables found in .env files", json!([]), json!({}));
    model.rules["variables"]["array"] = json!(true);
    model.required("runtime", "string", "Runtime", "", "node");
    model.required("entrypoint", "string", "Function Entrypoint", "", "index.js");
    model.required("commands", "string", "Function install and build commands", "", "npm install && npm run build");
    model.required(
        "framework",
        "string",
        "Web framework the function code is an app of, such as `express`. Empty when none is detected.",
        "",
        "express",
    );
    model
}

fn detection_variable() -> Model {
    let mut model = Model::named("DetectionVariable");
    model.required("name", "string", "Name of environment variable", "", "NODE_ENV");
    model.required("value", "string", "Value of environment variable", "", "production");
    model
}

fn vcs_content() -> Model {
    let mut model = Model::named("VcsContents");
    model.optional(
        "size",
        "integer",
        "Content size in bytes. Only files have size, and for directories, 0 is returned.",
        0,
        1523,
    );
    model.optional(
        "isDirectory",
        "boolean",
        "If a content is a directory. Directories can be used to check nested contents.",
        false,
        true,
    );
    model.required("name", "string", "Name of directory or file.", "", "Main.java");
    model
}

fn branch() -> Model {
    let mut model = Model::named("Branch");
    model.required("name", "string", "Branch Name.", "", "main");
    model
}

fn runtime() -> Model {
    let mut model = Model::named("Runtime");
    model.required("$id", "string", "Runtime ID.", "", "python-3.8");
    model.required("key", "string", "Parent runtime key.", "", "python");
    model.required("name", "string", "Runtime Name.", "", "Python");
    model.required("version", "string", "Runtime version.", "", "3.8");
    model.required("base", "string", "Base Docker image used to build the runtime.", "", "python:3.8-alpine");
    model.required("image", "string", "Image name of Docker Hub.", "", "appwrite\\/runtime-for-python:3.8");
    model.required("logo", "string", "Name of the logo image.", "", "python.png");
    model.required("supports", "string", "List of supported architectures.", "", "amd64");
    model.rules["supports"]["array"] = json!(true);
    model.required("stage", "string", "Lifecycle stage of the runtime version: supported, deprecated, frozen, migrated or removed. More stages may be added.", "supported", "supported");
    model.optional("deprecatedAt", "datetime", "Date the runtime version is deprecated: it can no longer be picked for new functions and sites, or switched to, in ISO 8601 format. Null when not scheduled.", Value::Null, DATETIME);
    model.optional("frozenAt", "datetime", "Date the runtime version is frozen: new builds on it are refused, in ISO 8601 format. Null when not scheduled.", Value::Null, DATETIME);
    model.optional("migratedAt", "datetime", "Date the runtime version is migrated: Appwrite moves the functions and sites still on it to its replacement, in ISO 8601 format. Null when not scheduled.", Value::Null, DATETIME);
    model.optional(
        "removedAt",
        "datetime",
        "Date the runtime version is removed from this server, in ISO 8601 format. Null when not scheduled.",
        Value::Null,
        DATETIME,
    );
    model.optional(
        "replacement",
        "string",
        "Runtime version that functions and sites on this version are migrated to. Null when not scheduled.",
        Value::Null,
        "node-26",
    );
    model
}

fn framework() -> Model {
    let mut model = Model::named("Framework");
    model.required("key", "string", "Framework key.", "", "sveltekit");
    model.required("name", "string", "Framework Name.", "", "SvelteKit");
    model.required("buildRuntime", "string", "Default runtime version.", "", "node-22");
    model.required("runtimes", "string", "List of supported runtime versions.", "", json!(["static-1", "node-22"]));
    model.rules["runtimes"]["array"] = json!(true);
    model.required("adapters", "frameworkAdapter", "List of supported adapters.", "", json!([{"key": "static", "buildRuntime": "node-22", "buildCommand": "npm run build", "installCommand": "npm install", "outputDirectory": "./dist"}]));
    model.rules["adapters"]["array"] = json!(true);
    model
}

fn framework_adapter() -> Model {
    let mut model = Model::named("Framework Adapter");
    model.required("key", "string", "Adapter key.", "", "static");
    model.required("installCommand", "string", "Default command to download dependencies.", "", "npm install");
    model.required(
        "buildCommand",
        "string",
        "Default command to build site into output directory.",
        "",
        "npm run build",
    );
    model.required("outputDirectory", "string", "Default output directory of build.", "", "./dist");
    model.optional(
        "fallbackFile",
        "string",
        "Name of fallback file to use instead of 404 page. If null, Appwrite 404 page will be displayed.",
        Value::Null,
        "index.html",
    );
    model
}

fn function_framework() -> Model {
    let mut model = Model::named("Function Framework");
    model.required("key", "string", "Framework key.", "", "express");
    model.required("name", "string", "Framework name.", "", "Express");
    model.required("runtimes", "string", "Runtimes the framework can run on.", json!([]), "node-22");
    model.rules["runtimes"]["array"] = json!(true);
    model.required("entrypoint", "string", "Default entrypoint: the file that starts the app.", "", "server.js");
    model.required("installCommand", "string", "Default build command.", "", "npm install");
    model
}

fn deployment() -> Model {
    let mut model = Model::named("Deployment");
    model.required("$id", "string", "Deployment ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Deployment creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Deployment update date in ISO 8601 format.", "", DATETIME);
    model.required("type", "string", "Type of deployment.", "", "vcs");
    model.required("resourceId", "string", "Resource ID.", "", "5e5ea6g16897e");
    model.required("resourceType", "string", "Resource type.", "", "functions");
    model.required(
        "entrypoint",
        "string",
        "The entrypoint file to use to execute the deployment code.",
        "",
        "index.js",
    );
    model.required("sourceSize", "integer", "The code size in bytes.", 0, 128);
    model.required("buildSize", "integer", "The build output size in bytes.", 0, 128);
    model.required("totalSize", "integer", "The total size in bytes (source and build output).", 0, 128);
    model.required("buildId", "string", "The current build ID.", "", "5e5ea5c16897e");
    model.required("activate", "boolean", "Whether the deployment should be automatically activated.", false, true);
    model.required("screenshotLight", "string", "Screenshot with light theme preference file ID.", "", "5e5ea5c16897e");
    model.required("screenshotDark", "string", "Screenshot with dark theme preference file ID.", "", "5e5ea5c16897e");
    model.required("status", "enum", "The deployment status. Possible values are \"waiting\", \"processing\", \"building\", \"ready\", \"canceled\" and \"failed\".", "", "ready");
    model.rules["status"]["enum"] = json!(["waiting", "processing", "building", "ready", "canceled", "failed"]);
    model.required("buildLogs", "string", "The build logs.", "", "Compiling source files...");
    model.required("buildDuration", "integer", "The current build time in seconds.", 0, 128);
    model.optional("buildStartedAt", "datetime", "Date the build was submitted in ISO 8601 format. Build time counts from here. Null while the deployment waits to be built.", Value::Null, DATETIME);
    model.required("providerRepositoryName", "string", "The name of the vcs provider repository", "", "database");
    model.required("providerRepositoryOwner", "string", "The name of the vcs provider repository owner", "", "utopia");
    model.required(
        "providerRepositoryUrl",
        "string",
        "The url of the vcs provider repository",
        "",
        "https://github.com/vermakhushboo/g4-node-function",
    );
    model.required("providerCommitHash", "string", "The commit hash of the vcs commit", "", "7c3f25d");
    model.required(
        "providerCommitAuthorUrl",
        "string",
        "The url of vcs commit author",
        "",
        "https://github.com/vermakhushboo",
    );
    model.required("providerCommitAuthor", "string", "The name of vcs commit author", "", "Khushboo Verma");
    model.required("providerCommitMessage", "string", "The commit message", "", "Update index.js");
    model.required(
        "providerCommitUrl",
        "string",
        "The url of the vcs commit",
        "",
        "https://github.com/vermakhushboo/g4-node-function/commit/60c0416257a9cbcdd96b2d370c38d8f8d150ccfb",
    );
    model.required("providerBranch", "string", "The branch of the vcs repository", "", "0.7.x");
    model.required(
        "providerBranchUrl",
        "string",
        "The branch of the vcs repository",
        "",
        "https://github.com/vermakhushboo/appwrite/tree/0.7.x",
    );
    model
}

fn execution() -> Model {
    let mut model = Model::named("Execution");
    model.required("$id", "string", "Execution ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Execution creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Execution update date in ISO 8601 format.", "", DATETIME);
    model.required("$permissions", "string", "Execution roles.", "", json!(["any"]));
    model.rules["$permissions"]["array"] = json!(true);
    model.required("resourceId", "string", "Function or site ID.", "", "5e5ea6g16897e");
    model.required("resourceType", "enum", "Execution resource type.", "functions", "functions");
    model.rules["resourceType"]["enum"] = json!(["functions", "sites"]);
    model.required("deploymentId", "string", "Deployment ID used to create the execution.", "", "5e5ea5c16897e");
    model.required(
        "trigger",
        "enum",
        "The trigger that caused the resource to execute. Possible values can be: `http`, `schedule`, or `event`.",
        "",
        "http",
    );
    model.rules["trigger"]["enum"] = json!(["http", "schedule", "event"]);
    model.required("status", "enum", "The status of the resource execution. Possible values can be: `waiting`, `processing`, `completed`, `failed`, or `scheduled`.", "", "processing");
    model.rules["status"]["enum"] = json!(["waiting", "processing", "completed", "failed", "scheduled"]);
    model.required("requestMethod", "string", "HTTP request method type.", "", "GET");
    model.required("requestPath", "string", "HTTP request path and query.", "", "/articles?id=5");
    model.required("requestHeaders", "headers", "HTTP request headers as a key-value object. This will return only whitelisted headers. All headers are returned if execution is created as synchronous.", json!([]), json!([{"Content-Type": "application/json"}]));
    model.rules["requestHeaders"]["array"] = json!(true);
    model.required("responseStatusCode", "integer", "HTTP response status code.", 0, 200);
    model.required(
        "responseBody",
        "string",
        "HTTP response body. This will return empty unless execution is created as synchronous.",
        "",
        "",
    );
    model.required("responseHeaders", "headers", "HTTP response headers as a key-value object. This will return only whitelisted headers. All headers are returned if execution is created as synchronous.", json!([]), json!([{"Content-Type": "application/json"}]));
    model.rules["responseHeaders"]["array"] = json!(true);
    model.required("logs", "string", "Deprecated: Appwrite Cloud no longer stores code output here, read it in runtime logs instead. Resource logs. Includes the last 4,000 characters. This will return an empty string unless the response is returned using an API key or as part of a webhook payload.", "", "");
    model.rules["logs"]["sensitive"] = json!(true);
    model.required("errors", "string", "Deprecated: Appwrite Cloud only stores platform errors here, read code output in runtime logs instead. Resource errors. Includes the last 4,000 characters. This will return an empty string unless the response is returned using an API key or as part of a webhook payload.", "", "");
    model.rules["errors"]["sensitive"] = json!(true);
    model.required(
        "duration",
        "double",
        "Total time the resource(function/site) took to respond, in seconds.",
        0,
        1.23,
    );
    // The runtime clock default is not an SDK default.
    model.optional(
        "scheduledAt",
        "datetime",
        "The scheduled time for execution. If left empty, execution will be queued immediately.",
        Value::Null,
        DATETIME,
    );
    model
}

pub fn register_compute_models(models: &mut Models) {
    models.insert("resourceToken".into(), resource_token());
    models.insert("team".into(), team());
    models.insert("membership".into(), membership());
    models.insert("site".into(), site());
    models.insert("templateSite".into(), template_site());
    models.insert("templateFramework".into(), template_framework());
    models.insert("function".into(), function());
    models.insert("templateFunction".into(), template_function());
    models.insert("templateRuntime".into(), template_runtime());
    models.insert("templateVariable".into(), template_variable());
    models.insert("installation".into(), installation());
    models.insert("providerRepository".into(), provider_repository());
    models.insert("providerRepositoryFramework".into(), provider_repository_framework());
    models.insert("providerRepositoryRuntime".into(), provider_repository_runtime());
    models.insert("detectionFramework".into(), detection_framework());
    models.insert("detectionRuntime".into(), detection_runtime());
    models.insert("detectionVariable".into(), detection_variable());
    models.insert("vcsContent".into(), vcs_content());
    models.insert("branch".into(), branch());
    models.insert("runtime".into(), runtime());
    models.insert("framework".into(), framework());
    models.insert("frameworkAdapter".into(), framework_adapter());
    models.insert("functionFramework".into(), function_framework());
    models.insert("deployment".into(), deployment());
    models.insert("execution".into(), execution());
}
