//! QR encoding with the mask selection used by the PHP Avatar action.
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};
use std::fmt::Write;
use utopia_image::{Canvas, Drawing, Limits, OutputFormat, Transform};

pub(crate) fn render(text: &str, size: u32, margin: u32) -> Option<Vec<u8>> {
    // PHP rejects "0" as empty and can treat byte pairs as Shift-JIS Kanji.
    if text == "0"
        || text.as_bytes().chunks_exact(2).remainder().is_empty()
            && text
                .as_bytes()
                .chunks_exact(2)
                .all(|pair| matches!(u16::from_be_bytes([pair[0],pair[1]]), 0x8140..=0x9ffc | 0xe040..=0xebbf))
    {
        return None;
    }
    let segments = QrSegment::make_segments(text);
    let code = (0..8)
        .map(|mask| {
            QrCode::encode_segments_advanced(
                &segments,
                QrCodeEcc::Low,
                Version::MIN,
                Version::MAX,
                Some(Mask::new(mask)),
                false,
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .ok()?
        .into_iter()
        .min_by_key(penalty)?;
    let mut data = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                write!(data, "M{} {}h1v1h-1Z", x as u32 + margin, y as u32 + margin).ok()?;
            }
        }
    }
    let side = (code.size() as u32 + 2 * margin) * 15;
    let drawing = Drawing::Path { data, color: "#000000".into(), x: 0.0, y: 0.0, scale: 15.0 };
    let transform = Transform { width: size, height: size, ..Transform::default() };
    Canvas::blank(side, side, "#ffffff", Limits::default())
        .ok()?
        .draw(drawing)
        .ok()?
        .apply(transform)
        .ok()?
        .encode(OutputFormat::Png, Some(90))
        .ok()
}

// PHP scores a trial matrix with format and version bits left light.
// The fixed dark module at (8, size - 8) stays dark.
fn trial(code: &QrCode, x: usize, y: usize) -> bool {
    let n = code.size() as usize;
    let format = (x == 8 && ((y <= 8 && y != 6) || y >= n - 7)) || (y == 8 && ((x <= 8 && x != 6) || x >= n - 8));
    let version = code.version().value() >= 7
        && ((x < 6 && (n - 11..n - 8).contains(&y)) || (y < 6 && (n - 11..n - 8).contains(&x)));
    !format && !version && code.get_module(x as i32, y as i32)
}

fn penalty(code: &QrCode) -> usize {
    let n = code.size() as usize;
    let grid: Vec<Vec<bool>> = (0..n).map(|y| (0..n).map(|x| trial(code, x, y)).collect()).collect();
    let mut score = 0;
    let mut dark = 0;
    const FINDER: [bool; 7] = [true, false, true, true, true, false, true];
    for (y, row) in grid.iter().enumerate() {
        for (x, &cell) in row.iter().enumerate() {
            dark += usize::from(cell);
            // Count same-colour neighbours, excluding the centre.
            let neighbours = grid[y.saturating_sub(1)..(y + 2).min(n)]
                .iter()
                .flat_map(|line| &line[x.saturating_sub(1)..(x + 2).min(n)])
                .filter(|&&other| other == cell)
                .count()
                - 1;
            if neighbours > 5 {
                score += neighbours - 2;
            }
            if x > 0 && y > 0 && row[x - 1] == cell && grid[y - 1][x] == cell && grid[y - 1][x - 1] == cell {
                score += 3;
            }
            if x + 7 <= n && row[x..x + 7] == FINDER {
                score += 40;
            }
            if y + 7 <= n && grid[y..y + 7].iter().map(|line| line[x]).eq(FINDER) {
                score += 40;
            }
        }
    }
    score + ((100.0 * dark as f64 / n as f64 / n as f64 - 50.0).abs() * 2.0) as usize
}
