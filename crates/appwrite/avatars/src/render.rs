use appwrite_core::Result;
use appwrite_core::avatars::Unavailable;
use appwrite_core::platform::{ActionContext, Reply};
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
