use std::io::Cursor;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgba};

/// The longest side to keep, in pixels, which covers a TRMNL X.
const MAX_SIDE: u32 = 2000;

/// Turn a PNG, JPEG, WebP or GIF into a data URL for `<Image>`, in grays and no larger than a screen needs.
pub fn to_data_url(bytes: &[u8]) -> Result<String, String> {
    let unreadable = "The image isn't a PNG, JPEG, WebP or GIF that can be read".to_owned();

    // A small file can say it's enormous...
    let mut limits = Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    let mut reader = ImageReader::new(Cursor::new(bytes));
    reader.limits(limits);

    let mut decoder = reader
        .with_guessed_format()
        .map_err(|_| unreadable.clone())?
        .into_decoder()
        .map_err(|_| unreadable.clone())?;
    // Cameras save photos sideways, with a note of which way is up...
    let orientation = decoder.orientation().map_err(|_| unreadable.clone())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| unreadable.clone())?;
    image.apply_orientation(orientation);

    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
    }
    if image.color().has_alpha() {
        let mut page = image::RgbaImage::from_pixel(image.width(), image.height(), Rgba([255; 4]));
        image::imageops::overlay(&mut page, &image, 0, 0);
        image = page.into();
    }

    let mut png = Vec::new();
    image
        .into_luma8()
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|_| unreadable)?;

    Ok(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png)))
}
