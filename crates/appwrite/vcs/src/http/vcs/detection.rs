use crate::provider::failure;
use appwrite_core::Result;
use utopia_detector::{self as detector, FrameworkDetector, PackagerDetector, RuntimeDetector, Strategy};
use utopia_vcs::Git;

pub(super) struct Runtime {
    pub name: String,
    pub commands: String,
    pub entrypoint: String,
}

fn packager(files: &[String]) -> String {
    let mut detector = PackagerDetector::new();
    for file in files {
        detector.add_input(file);
    }
    detector.add_option(detector::Yarn).add_option(detector::Pnpm).add_option(detector::Npm);
    detector.detect().map_or("npm", |option| option.name()).to_owned()
}

fn runtime(files: &[String], languages: &[String], packager: &str) -> Option<Runtime> {
    for strategy in [Strategy::FileMatch, Strategy::Languages, Strategy::Extension] {
        let mut detector = RuntimeDetector::new(strategy, packager);
        for input in if strategy == Strategy::Languages { languages } else { files } {
            detector.add_input(input);
        }
        detector
            .add_option(detector::Node)
            .add_option(detector::Bun)
            .add_option(detector::Deno)
            .add_option(detector::Php)
            .add_option(detector::Python)
            .add_option(detector::Dart)
            .add_option(detector::Swift)
            .add_option(detector::Ruby)
            .add_option(detector::Java)
            .add_option(detector::Cpp)
            .add_option(detector::Dotnet);
        if let Some(found) = detector.detect() {
            return Some(Runtime {
                name: found.name().to_owned(),
                commands: found.commands().to_owned(),
                entrypoint: found.entrypoint().to_owned(),
            });
        }
    }
    None
}

pub(super) async fn function_framework(
    git: &dyn Git,
    owner: &str,
    repository: &str,
    directory: &str,
    files: &[String],
    packager: &str,
) -> Result<String> {
    let mut detector = FrameworkDetector::new(packager);
    for manifest in ["package.json", "requirements.txt"] {
        if files.iter().any(|file| file == manifest) {
            let path = format!("{}/{manifest}", directory.trim_end_matches('/'));
            match git.repository_content(owner, repository, &path, "").await {
                Ok(data) => {
                    let content = data.to_json();
                    detector.add_manifest(content["content"].as_str().unwrap_or_default().as_bytes());
                }
                Err(utopia_vcs::Error::FileNotFound { .. }) => {}
                Err(error) => return Err(failure(error)),
            }
        }
    }
    for file in files {
        detector.add_file(file);
    }
    detector
        .add_option(detector::Express)
        .add_option(detector::NestJs)
        .add_option(detector::Flask)
        .add_option(detector::Django);
    Ok(detector.detect().map(|found| found.name().to_owned()).unwrap_or_default())
}

pub(super) struct Scan {
    pub files: Vec<String>,
    pub packager: String,
}

pub(super) async fn scan(
    ctx: &mut appwrite_core::platform::ActionContext<'_>,
    git: &dyn Git,
    owner: &str,
    name: &str,
    directory: &str,
) -> Result<Scan> {
    let files = git
        .list_repository_contents(owner, name, directory, "")
        .await
        .map_err(failure)?
        .iter()
        .filter_map(|row| row.to_json()["name"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    if files.iter().any(|file| file.starts_with(".env")) {
        return Err(ctx.refuse(crate::unported::Unported::Provider));
    }
    let packager = packager(&files);
    Ok(Scan { files, packager })
}

impl Scan {
    pub async fn runtime(&self, git: &dyn Git, owner: &str, name: &str) -> Result<Option<Runtime>> {
        let languages = git
            .list_repository_languages(owner, name)
            .await
            .map_err(failure)?
            .iter()
            .filter_map(|row| row.to_json().as_str().map(str::to_owned))
            .collect::<Vec<_>>();
        Ok(runtime(&self.files, &languages, &self.packager))
    }

    /// Deployment\Detection::framework uses the Sites options, in tie-breaking order.
    pub async fn framework(
        &self,
        catalog: &[appwrite_core::sites::Framework],
        git: &dyn Git,
        owner: &str,
        name: &str,
        path: &str,
    ) -> Result<SiteFramework> {
        let mut detector = FrameworkDetector::new(&self.packager);
        match git.repository_content(owner, name, path, "").await {
            Ok(data) => {
                let content = data.to_json();
                detector.add_manifest(content["content"].as_str().unwrap_or_default().as_bytes());
            }
            Err(utopia_vcs::Error::FileNotFound { .. }) => {}
            Err(error) => return Err(failure(error)),
        }
        for file in &self.files {
            detector.add_file(file);
        }
        detector
            .add_option(detector::Analog)
            .add_option(detector::Angular)
            .add_option(detector::Astro)
            .add_option(detector::Flutter)
            .add_option(detector::Lynx)
            .add_option(detector::NextJs)
            .add_option(detector::Nuxt)
            .add_option(detector::React)
            .add_option(detector::ReactNative)
            .add_option(detector::Remix)
            .add_option(detector::Svelte)
            .add_option(detector::SvelteKit)
            .add_option(detector::TanStackStart)
            .add_option(detector::Vue);
        let mut result = SiteFramework { name: "other".into(), ..Default::default() };
        if let Some(found) = detector.detect() {
            if catalog.iter().any(|entry| entry.key == found.name()) {
                result.name = found.name().into();
            }
            result.install = found.install_command().into();
            result.build = found.build_command().into();
            result.output = found.output_directory().into();
        }
        Ok(result)
    }
}

#[derive(Default)]
pub(super) struct SiteFramework {
    pub name: String,
    pub install: String,
    pub build: String,
    pub output: String,
}
