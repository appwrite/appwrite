//! A large JPEG is decoded near the size it is resized to. What comes out has to look as it does
//! from the whole image.

use utopia_image::{Canvas, FocalPoint, Gravity, Limits, OutputFormat, Transform};

/// A smooth picture whose sides and corners all differ, with some texture.
fn picture(width: u32, height: u32) -> image::RgbImage {
    image::RgbImage::from_fn(width, height, |x, y| {
        let (u, v) = (f64::from(x) / f64::from(width), f64::from(y) / f64::from(height));
        let texture = if (x / 40 + y / 40) % 2 == 0 { 12.0 } else { -12.0 };
        let channel = |value: f64| (value * 200.0 + 28.0 + texture) as u8;
        image::Rgb([channel(u), channel(v), channel((u * 9.0).sin().abs())])
    })
}

fn jpeg(image: impl Into<image::DynamicImage>) -> Vec<u8> {
    let mut data = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 90);
    image.into().write_with_encoder(encoder).unwrap();
    data
}

/// The greatest and the mean difference of a channel between resizing in one go and resizing the
/// whole image, which a plan that starts with something else does.
fn difference(data: &[u8], transform: &Transform) -> (u8, f64) {
    let canvas = Canvas::decode(data, Limits::default()).unwrap();
    let whole = canvas.apply(Transform::default()).unwrap();
    let [small, whole] = [canvas, whole].map(|canvas| {
        let png = canvas.apply(transform.clone()).unwrap().encode(OutputFormat::Png, None).unwrap();
        image::load_from_memory(&png).unwrap().to_rgb8()
    });
    assert_eq!(small.dimensions(), whole.dimensions(), "{transform:?}");
    let differences = small.as_raw().iter().zip(whole.as_raw()).map(|(a, b)| a.abs_diff(*b));
    let sum: u64 = differences.clone().map(u64::from).sum();
    (differences.max().unwrap(), sum as f64 / small.as_raw().len() as f64)
}

#[test]
fn a_shrunk_jpeg_looks_like_the_whole_one() {
    let colour = jpeg(picture(2003, 1501));
    let grey = jpeg(image::DynamicImage::from(picture(2003, 1501)).into_luma8());
    let resize = |width, height| Transform { width, height, ..Transform::default() };
    let transforms = [
        resize(48, 48),
        resize(256, 0),
        resize(0, 200),
        resize(300, 100),
        Transform { gravity: Gravity::TopLeft, ..resize(120, 200) },
        Transform { gravity: Gravity::BottomRight, ..resize(120, 200) },
        Transform { focus: Some(FocalPoint::new(0.8, 0.3).unwrap()), ..resize(90, 200) },
        Transform { radius: 20, rotation: 90, border: Some((3, "#ff0000".into())), ..resize(200, 150) },
    ];
    for data in [&colour, &grey] {
        for transform in &transforms {
            let (most, mean) = difference(data, transform);
            assert!(most <= 12 && mean < 2.0, "{most} {mean} {transform:?}");
        }
    }
}

/// A plan that needs the image as it is decodes all of it.
#[test]
fn an_image_that_is_not_resized_keeps_its_size() {
    let data = jpeg(picture(900, 600));
    let canvas = Canvas::decode(&data, Limits::default()).unwrap();
    for (transform, size) in [
        (Transform::default(), (900, 600)),
        (Transform { width: 900, height: 600, ..Transform::default() }, (900, 600)),
        (Transform { width: 1800, ..Transform::default() }, (1800, 1200)),
    ] {
        let png = canvas.apply(transform).unwrap().encode(OutputFormat::Png, None).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().to_rgb8().dimensions(), size);
    }
}

/// A damaged file is refused, or not, whatever size is asked for.
#[test]
fn a_damaged_jpeg_is_treated_as_the_whole_one_is() {
    let data = jpeg(picture(2003, 1501));
    for kept in [data.len() / 20, data.len() / 2, data.len() - 2] {
        let canvas = Canvas::decode(&data[..kept], Limits::default()).unwrap();
        let resize = Transform { width: 48, height: 48, ..Transform::default() };
        let small = canvas.apply(resize.clone()).unwrap().encode(OutputFormat::Png, None);
        let whole = canvas.apply(Transform::default()).unwrap().apply(resize).unwrap().encode(OutputFormat::Png, None);
        assert_eq!(small.is_ok(), whole.is_ok(), "{kept} of {}: {small:?} {whole:?}", data.len());
    }
}
