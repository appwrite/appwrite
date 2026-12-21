use appwrite_core::Result;
use appwrite_core::avatars::Unavailable;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::unported::Reason;
use std::path::PathBuf;
use utopia_image::{Canvas, Limits, OutputFormat, Transform};

pub(crate) async fn png(
    ctx: &mut ActionContext<'_>,
    path: PathBuf,
    width: u32,
    height: u32,
    quality: Option<u8>,
) -> Result<Reply> {
    let limits = &ctx.config().avatar_limits;
    let limits = Limits { width: limits.width, height: limits.height, memory: limits.memory };
    let transform = Transform { width, height, ..Transform::default() };
    let rendered = utopia_async::spawn_blocking(move || {
        let bytes = std::fs::read(path).ok()?;
        Canvas::decode(&bytes, limits).ok()?.apply(transform).ok()?.encode(OutputFormat::Png, quality).ok()
    })
    .await;
    let Ok(Some(bytes)) = rendered else {
        return Err(ctx.refuse(Unavailable));
    };
    Ok(ctx.avatar_png(bytes))
}

#[derive(Clone, Copy)]
pub(crate) enum InitialsError {
    UnsupportedGlyph,
    Unavailable,
}

impl Reason for InitialsError {
    fn name(self) -> &'static str {
        match self {
            Self::UnsupportedGlyph => "avatar-unsupported-glyph",
            Self::Unavailable => Unavailable.name(),
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::UnsupportedGlyph => "The initial needs transliteration.",
            Self::Unavailable => Unavailable.message(),
        }
    }
}

pub(crate) async fn initials(
    text: String,
    font: std::sync::Arc<[u8]>,
    width: u32,
    height: u32,
    background: String,
) -> std::result::Result<Vec<u8>, InitialsError> {
    utopia_async::spawn_blocking(move || {
        // PHP uses ICU transliteration for missing glyphs. Let it handle those names.
        for letter in text.chars() {
            if !utopia_image::has_glyph(&font, letter).map_err(|_| InitialsError::Unavailable)? {
                return Err(InitialsError::UnsupportedGlyph);
            }
        }
        let width = if width == 0 { 500 } else { width };
        let height = if height == 0 { 500 } else { height };
        let size = f64::from(width.min(height)) * 1.6 / (2 + text.chars().count()) as f64;
        let drawing = utopia_image::Drawing::Text {
            text,
            font,
            size,
            color: "#FFFFFF".to_owned(),
            x: f64::from(width) / 1.97,
            y: f64::from(height) / 2.0 + size / 3.0,
        };
        Canvas::blank(width, height, &background, Limits::default())
            .and_then(|canvas| canvas.draw(drawing))
            .and_then(|canvas| canvas.encode(OutputFormat::Png, None))
            .map_err(|_| InitialsError::Unavailable)
    })
    .await
    .map_err(|_| InitialsError::Unavailable)?
}
