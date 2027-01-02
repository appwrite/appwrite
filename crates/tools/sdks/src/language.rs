use indexmap::IndexMap;
use sdk_generator::{
    Generator, Language, Settings,
    language::{
        ClaudePlugin, Cli, CodexPlugin, CursorPlugin, Dart, DotNet, Go, Graphql, Kotlin, Php, Python, Rest, Ruby, Rust,
        Skills, Swift, TypeScript,
    },
};
use time::OffsetDateTime;
use utopia_openapi::Specification;

use crate::{Error, Result, config::Sdk};

const LOGO: &str = r#"
    _                            _ _           ___   __   _____
   /_\  _ __  _ ____      ___ __(_) |_ ___    / __\ / /   \_   \
  //_\\| '_ \| '_ \ \ /\ / / '__| | __/ _ \  / /   / /     / /\/
 /  _  \ |_) | |_) \ V  V /| |  | | ||  __/ / /___/ /___/\/ /_
 \_/ \_/ .__/| .__/ \_/\_/ |_|  |_|\__\___| \____/\____/\____/
       |_|   |_|

"#;

const LOGO_UNESCAPED: &str = r#"
     _                            _ _           ___   __   _____
    /_\  _ __  _ ____      ___ __(_) |_ ___    / __\ / /   \_   \
   //_\\| '_ \| '_ \ \ /\ / / '__| | __/ _ \  / /   / /     / /\/
  /  _  \ |_) | |_) \ V  V /| |  | | ||  __/ / /___/ /___/\/ /_
  \_/ \_/ .__/| .__/ \_/\_/ |_|  |_|\__\___| \____/\____/\____/
        |_|   |_|                                                "#;

/// The licence, after the year.
const LICENSE: &str = r#" Appwrite (https://appwrite.io) and individual contributors.
All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

    1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

    2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

    3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."#;

const SHORT_DESCRIPTION: &str = "Appwrite is an open-source self-hosted backend server that abstracts and simplifies complex and repetitive development tasks behind a very simple REST API";

const COVER: &str = "https://github.com/appwrite/appwrite/raw/main/public/images/github.png";

/// The texts of an SDK that are files of the repository.
pub struct Texts {
    pub readme: String,
    pub getting_started: String,
    pub examples: String,
    pub changelog: String,
}

/// The generator of an SDK, with everything a release decides about it.
pub fn generator(sdk: &Sdk, platform: &str, specification: Specification, texts: &Texts) -> Result<Generator> {
    let (language, package) = language(sdk, platform)?;
    let (cover, license, note) = match sdk.key.as_str() {
        "dotnet" | "unity" => ("", "BSD-3-Clause", ""),
        // The name that the classifiers of PyPI have for it.
        "python" => (COVER, "BSD License", ""),
        "nodejs" => (
            COVER,
            "BSD-3-Clause",
            "\n\n> This is the Node.js SDK for integrating with Appwrite from your Node.js server-side code. If you're looking to integrate from the browser, you should check [appwrite/sdk-for-web](https://github.com/appwrite/sdk-for-web)",
        ),
        "dart" => (
            COVER,
            "BSD-3-Clause",
            "\n\n > This is the Dart SDK for integrating with Appwrite from your Dart server-side code. If you're looking for the Flutter SDK you should check [appwrite/sdk-for-flutter](https://github.com/appwrite/sdk-for-flutter)",
        ),
        "swift" => (
            COVER,
            "BSD-3-Clause",
            "\n\n > This is the Swift SDK for integrating with Appwrite from your Swift server-side code. If you're looking for the Apple SDK you should check [appwrite/sdk-for-apple](https://github.com/appwrite/sdk-for-apple)",
        ),
        "kotlin" => (
            COVER,
            "BSD-3-Clause",
            "\n\n > This is the Kotlin SDK for integrating with Appwrite from your Kotlin server-side code. If you're looking for the Android SDK you should check [appwrite/sdk-for-android](https://github.com/appwrite/sdk-for-android)",
        ),
        _ => (COVER, "BSD-3-Clause", ""),
    };

    let namespace = sdk.namespace.as_deref().unwrap_or("appwrite");
    let description = format!(
        "Appwrite is an open-source backend as a service server that abstracts and simplifies complex and repetitive development tasks behind a very simple to use REST API. Appwrite aims to help you develop your apps faster and in a more secure way. Use the {} SDK to integrate your app with the Appwrite server to easily start interacting with all of Appwrite backend APIs and tools. For full API documentation and tutorials go to [https://appwrite.io/docs](https://appwrite.io/docs)",
        sdk.name
    );
    let server: Vec<&str> = specification.info.version.split('.').take(2).collect();
    let warning = format!(
        "**This SDK targets Appwrite server version {}.x as shipped on Appwrite Cloud.** Self-hosted releases can lag behind Cloud — if you run an older self-hosted build, use a matching older SDK from [previous releases]({}/releases) when APIs differ.{note}",
        server.join("."),
        sdk.url
    );
    let license_content = format!("Copyright (c) {}{LICENSE}", OffsetDateTime::now_utc().year());
    let parameters = [
        ("name", sdk.name.as_str()),
        ("namespace", namespace),
        ("description", sdk.description.as_deref().unwrap_or(&description)),
        ("shortDescription", sdk.short_description.as_deref().unwrap_or(SHORT_DESCRIPTION)),
        ("license", license),
        ("licenseContent", &license_content),
        ("version", &sdk.version),
        ("platform", &sdk.family),
        ("gitURL", &sdk.url),
        ("gitRepo", &sdk.git_url),
        ("gitRepoName", &sdk.git_repo_name),
        ("gitUserName", &sdk.git_user_name),
        ("coverImage", cover),
        ("url", "https://appwrite.io"),
        ("warning", &warning),
        ("readme", &texts.readme),
        ("gettingStarted", &texts.getting_started),
        ("changelog", &texts.changelog),
        ("examples", &texts.examples),
        ("twitterHandle", "appwrite"),
        ("discordChannel", "564160730845151244"),
        ("discordUrl", "https://appwrite.io/discord"),
    ];

    let mut package = owned(&package);
    package.insert("namespace".to_owned(), namespace.to_owned());
    let settings = Settings {
        parameters: owned(&parameters),
        language: package,
        headers: owned(&[("X-Appwrite-Response-Format", "1.8.0")]),
        exclude: sdk.exclude.clone(),
        test: false,
    };
    Ok(Generator::new(specification, language, settings)?)
}

/// The names of a package by parameter.
type Names<'a> = Vec<(&'static str, &'a str)>;

/// The language of an SDK, and how its package is named.
fn language<'a>(sdk: &'a Sdk, platform: &str) -> Result<(Box<dyn Language>, Names<'a>)> {
    Ok(match sdk.key.as_str() {
        "web" if platform == "console" => {
            (Box::new(TypeScript::WEB), vec![("npmPackage", "@appwrite.io/console"), ("cdnPath", "console")])
        }
        "web" => (Box::new(TypeScript::WEB), vec![("npmPackage", "appwrite"), ("cdnPath", "web")]),
        "cli" => (
            Box::new(Cli),
            vec![
                ("npmPackage", "appwrite-cli"),
                ("executableName", "appwrite"),
                ("logo", LOGO),
                ("logoUnescaped", LOGO_UNESCAPED),
            ],
        ),
        "php" => (
            Box::new(Php),
            vec![
                ("composerVendor", sdk.composer_vendor.as_deref().unwrap_or("appwrite")),
                ("composerPackage", sdk.composer_package.as_deref().unwrap_or("appwrite")),
            ],
        ),
        "nodejs" => (Box::new(TypeScript::NODE), vec![("npmPackage", "node-appwrite")]),
        "python" => (Box::new(Python), vec![("pipPackage", sdk.pip_package.as_deref().unwrap_or("appwrite"))]),
        "ruby" => (Box::new(Ruby), vec![("gemPackage", "appwrite")]),
        "flutter" => (Box::new(Dart::FLUTTER), vec![("packageName", "appwrite")]),
        "react-native" => (Box::new(TypeScript::REACT_NATIVE), vec![("npmPackage", "react-native-appwrite")]),
        "dart" => (Box::new(Dart::SERVER), vec![("packageName", "dart_appwrite")]),
        "go" => (Box::new(Go), vec![]),
        "swift" => (Box::new(Swift::SWIFT), vec![]),
        "apple" => (Box::new(Swift::APPLE), vec![]),
        "dotnet" => (Box::new(DotNet::SERVER), vec![]),
        "unity" => (Box::new(DotNet::UNITY), vec![("packageName", "io.appwrite.unity")]),
        "android" => (Box::new(Kotlin::ANDROID), vec![]),
        "kotlin" => (Box::new(Kotlin::SERVER), vec![]),
        "rust" => (Box::new(Rust), vec![]),
        "graphql" => (Box::new(Graphql), vec![]),
        "rest" => (Box::new(Rest), vec![]),
        "agent-skills" => (Box::new(Skills), vec![]),
        "cursor-plugin" => (Box::new(CursorPlugin), vec![]),
        "claude-plugin" => (Box::new(ClaudePlugin), vec![]),
        "codex-plugin" => (Box::new(CodexPlugin), vec![]),
        key => return Err(Error::Message(format!("Language \"{key}\" not supported"))),
    })
}

fn owned(values: &[(&str, &str)]) -> IndexMap<String, String> {
    values.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}
