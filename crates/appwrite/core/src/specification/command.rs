use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub fn run(
    args: impl Iterator<Item = String>,
    platforms: &[&str],
    mut render: impl FnMut(&str, Option<&str>) -> Result<String, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = args.collect();
    if args.iter().any(|arg| arg == "--git=yes") {
        return Err("Use the Generate Specs workflow in appwrite-labs/cloud to publish specifications.".into());
    }

    let (mut mode, mut platform, mut output, mut version) = (None, None, None, None);
    for arg in &args {
        match arg.split_once('=') {
            Some(("--mode", value @ ("normal" | "preview" | "mocks"))) if mode.is_none() => mode = Some(value),
            Some(("--platform", value)) if platform.is_none() && platforms.contains(&value) => platform = Some(value),
            Some(("--output", value)) if output.is_none() && !value.is_empty() => output = Some(Path::new(value)),
            Some(("--version", value)) if version.is_none() && valid_version(value) => version = Some(value),
            Some(("--git", "no")) => (),
            _ => return Err(format!("Unsupported specs argument {arg}").into()),
        }
    }

    let Some(directory) = output else {
        let document = render(mode.ok_or("Missing specs mode")?, platform)?;
        io::stdout().lock().write_all(document.as_bytes())?;
        return Ok(());
    };
    if platform.is_some() {
        return Err("--output writes all platforms and cannot be combined with --platform".into());
    }
    let mode = match mode.unwrap_or("normal") {
        "normal" if std::env::var("_APP_SDK_PREVIEW").as_deref() == Ok("enabled") => "preview",
        mode => mode,
    };
    let version = if mode == "mocks" { "mocks" } else { version.unwrap_or("latest") };
    fs::create_dir_all(directory)?;
    for platform in platforms.iter().copied().map(Some).chain(std::iter::once(None)) {
        let name = match platform {
            Some(platform) => format!("open-api3-{version}-{platform}.json"),
            None => format!("open-api3-{version}.json"),
        };
        fs::write(directory.join(name), render(mode, platform)?)?;
    }
    Ok(())
}

fn valid_version(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 16 && !value.contains(['/', '\\', '\0'])
}
