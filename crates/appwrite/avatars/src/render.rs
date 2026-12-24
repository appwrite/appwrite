//! The images Appwrite draws itself, and the ones it resizes.

use std::path::PathBuf;
use std::sync::Arc;

use utopia_image::{Canvas, Drawing, Limits, OutputFormat, Result as ImageResult, Transform};

use appwrite_core::Result;
use appwrite_core::avatars::{Unavailable, initials as first_letters};
use appwrite_core::platform::{ActionContext, Reply};

use crate::http::avatars::CACHE_CONTROL;
use crate::photos::Owner;

/// `Photo::SURFACE` and `Photo::FIGURE`: the initials and the placeholder share their colours.
pub(crate) const SURFACE: &str = "#4F4F4F";
const FIGURE: &str = "#FFFFFF";

/// heroicons' `user` and `user-group`, solid (MIT), on a 24x24 grid (`Fallback.php`).
const USER: &str = "M7.5 6a4.5 4.5 0 1 1 9 0a4.5 4.5 0 0 1-9 0ZM3.751 20.105a8.25 8.25 0 0 1 16.498 0 .75.75 0 0 1-.437.695A18.683 18.683 0 0 1 12 22.5c-2.786 0-5.433-.608-7.812-1.7a.75.75 0 0 1-.437-.695Z";
const TEAM: &str = "M8.25 6.75a3.75 3.75 0 1 1 7.5 0a3.75 3.75 0 0 1-7.5 0ZM15.75 9.75a3 3 0 1 1 6 0a3 3 0 0 1-6 0ZM2.25 9.75a3 3 0 1 1 6 0a3 3 0 0 1-6 0ZM6.31 15.117A6.745 6.745 0 0 1 12 12a6.745 6.745 0 0 1 6.709 7.498a.75 .75 0 0 1-.372 .568A12.696 12.696 0 0 1 12 21.75c-2.305 0-4.47-.612-6.337-1.684a.75 .75 0 0 1-.372-.568a6.787 6.787 0 0 1 1.019-4.38ZM5.082 14.254a8.287 8.287 0 0 0-1.308 5.135a9.687 9.687 0 0 1-1.764-.44l-.115-.04a.563 .563 0 0 1-.373-.487l-.01-.121a3.75 3.75 0 0 1 3.57-4.047ZM20.226 19.389a8.287 8.287 0 0 0-1.308-5.135a3.75 3.75 0 0 1 3.57 4.047l-.01 .121a.563 .563 0 0 1-.373 .486l-.115 .04c-.567 .2-1.156 .349-1.764 .441Z";

/// `storage-image-limits`.
pub(crate) fn limits(ctx: &ActionContext<'_>) -> Limits {
    let limits = &ctx.config().avatar_limits;
    Limits { width: limits.width, height: limits.height, memory: limits.memory }
}

pub(crate) async fn png(
    ctx: &mut ActionContext<'_>,
    path: PathBuf,
    width: u32,
    height: u32,
    quality: Option<u8>,
) -> Result<Reply> {
    let limits = limits(ctx);
    let rendered = utopia_async::spawn_blocking(move || {
        let bytes = std::fs::read(path).ok()?;
        resize(&bytes, limits, width, height, OutputFormat::Png, quality).ok()
    })
    .await;
    let Ok(Some(bytes)) = rendered else {
        return Err(ctx.refuse(Unavailable));
    };
    Ok(ctx.image("image/png", bytes, CACHE_CONTROL))
}

/// An image cropped to `width` by `height`, where 0 follows the other side.
pub(crate) fn resize(
    image: &[u8],
    limits: Limits,
    width: u32,
    height: u32,
    format: OutputFormat,
    quality: Option<u8>,
) -> ImageResult<Vec<u8>> {
    Canvas::decode(image, limits)?.apply(Transform { width, height, ..Transform::default() })?.encode(format, quality)
}

/// The first letters of the words of `name` as the font can draw them (`getInitials()`), empty
/// when it has none.
pub(crate) fn letters(name: &str, font: &[u8]) -> ImageResult<String> {
    let mut drawable = String::new();
    for letter in first_letters(name).unwrap_or_default().chars() {
        if utopia_image::has_glyph(font, letter)? {
            drawable.push(letter);
        } else if let Some(latin) = latin(letter) {
            drawable.push(latin);
        }
    }
    Ok(drawable)
}

/// The letters whose Latin form starts differently in ICU, which PHP asks, and `any_ascii`. Rare
/// Han characters and compatibility forms keep `any_ascii`'s.
const LATIN: &[(char, &str)] = &[
    ('A', "Яأإاۍےۓအဩဪኧﺃﺄﺇﺈ"),
    ('B', "Βב"),
    ('C', "ЦӴԾՑ"),
    ('D', "ޟፀፁፂፃፄፅፆぢづヂヅ"),
    ('E', "ΉΗЄӬἨἪἬἮῊΉ"),
    ('F', "ਫ਼"),
    ('G', "ܔጀጁጂጃጄጅጆጇ"),
    ('H', "Хۀەஃခစဌထဖ"),
    ('I', "ใไๅ"),
    ('J', "ЙՁ"),
    ('K', "Қኸኹኺኻኼኽኾዀዂዃዄዅ"),
    ('L', "〇"),
    ('N', "ޏ〹"),
    ('O', "Ƣ"),
    ('P', "Φףפ"),
    ('Q', "קቀቁቂቃቄቅቆቈቊቋቌቍቐቑቒቓቔቕቖቘቚቛቜቝ"),
    ('R', "ৱ"),
    ('S', "ဆጸጹጺጻጼጽጾጿ〸〺"),
    ('T', "ةܜﺓﺔ"),
    ('U', "Ю"),
    ('V', "ฤ"),
    ('W', "וװױؤٶဝゐゑをヰヱヲㄨﺅﺆｦ"),
    ('X', "Խอ"),
    ('Y', "ײئىٸㄧㄩﺉﺊﺋﺌﻯﻰ"),
    ('Z', "ЅӁӜӞץצظﴻﻅﻆﻇﻈ𞸚𞹺𞺚𞺺"),
];

/// The first letter of `letter`'s Latin form (`Any-Latin; Latin-ASCII`), upper case.
fn latin(letter: char) -> Option<char> {
    if let Some((latin, _)) = LATIN.iter().find(|(_, letters)| letters.contains(letter)) {
        return Some(*latin);
    }
    let latin = any_ascii::any_ascii_char(letter);
    latin.chars().find(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase())
}

/// `Initials::render()` of letters the font can draw.
pub(crate) fn initials(
    text: String,
    font: Arc<[u8]>,
    width: u32,
    height: u32,
    background: &str,
) -> ImageResult<Vec<u8>> {
    let width = if width == 0 { 500 } else { width };
    let height = if height == 0 { 500 } else { height };
    // Longer initials shrink to keep fitting the square.
    let size = f64::from(width.min(height)) * 1.6 / (2 + text.chars().count()) as f64;
    let drawing = Drawing::Text {
        text,
        font,
        size,
        color: FIGURE.to_owned(),
        x: f64::from(width) / 1.97,
        y: f64::from(height) / 2.0 + size / 3.0,
    };
    Canvas::blank(width, height, background, Limits::default())?.draw(drawing)?.encode(OutputFormat::Png, None)
}

/// `Fallback::render()`: the mark of a user or team without a photo, just over half as large as
/// the image, in its centre.
pub(crate) fn placeholder(owner: Owner, width: u32, height: u32) -> ImageResult<Vec<u8>> {
    let mark = f64::from(width.min(height)) * 0.55;
    let drawing = Drawing::Path {
        data: match owner {
            Owner::User => USER,
            Owner::Team => TEAM,
        }
        .to_owned(),
        color: FIGURE.to_owned(),
        x: (f64::from(width) - mark) / 2.0,
        y: (f64::from(height) - mark) / 2.0,
        scale: mark / 24.0,
    };
    Canvas::blank(width, height, SURFACE, Limits::default())?.draw(drawing)?.encode(OutputFormat::Png, None)
}
