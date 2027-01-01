use std::io::Cursor;
use std::ops::Range;
use std::sync::LazyLock;

use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, PremultipliedColorU8, Rect, Transform};
use resvg::usvg::{FontdbResolver, Group, ImageHrefResolver, ImageKind, Node, Options, Resolvers, Tree, fontdb};

/// What can go wrong when something is drawn.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    Svg(#[from] resvg::usvg::Error),
    #[error(transparent)]
    Png(#[from] png::EncodingError),
}

/// The size of image that the firmware refuses on a TRMNL OG.
const OG_MAX_BYTES: usize = 90_000;

/// The image a device's panel needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    /// In the panel's own pixels, whichever way up it hangs.
    pub width: u32,
    pub height: u32,
    /// How many of the panel's pixels a plugin's pixel covers along each side.
    pub scale: f32,
    /// How far to turn what's drawn clockwise, in degrees.
    pub rotation: u16,
    /// 1 for black and white, 2 for four grays or 4 for sixteen.
    pub bit_depth: u8,
    pub is_inverted: bool,
    /// How much of the top a status bar takes up, in plugins' pixels.
    pub bar_height: u32,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            width: 800,
            height: 480,
            scale: 1.0,
            rotation: 0,
            bit_depth: 1,
            is_inverted: false,
            bar_height: 0,
        }
    }
}

impl Canvas {
    /// The panel's width and height as someone looks at it.
    fn viewed(&self) -> (u32, u32) {
        if self.rotation % 180 == 0 {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }

    /// The same picture for someone looking at it in a browser, whichever way up the panel hangs.
    pub fn upright(self) -> Self {
        let (width, height) = self.viewed();

        Self {
            width,
            height,
            rotation: 0,
            ..self
        }
    }

    /// The width and height that plugins draw in, below any status bar.
    pub fn size(&self) -> (u32, u32) {
        let (width, height) = self.viewed();
        let shrink = |side: u32| (side as f32 / self.scale).round() as u32;

        (shrink(width), shrink(height).saturating_sub(self.bar_height))
    }
}

/// Part of a screen in plugins' pixels, and the SVG elements to draw there.
pub struct Part {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub elements: String,
}

static FONTS: LazyLock<FontdbResolver> = LazyLock::new(|| {
    FontdbResolver::new(|| {
        let mut fonts = fontdb::Database::new();
        fonts.load_font_data(include_bytes!("../fonts/InstrumentSerif-Regular.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../fonts/Inter-Medium.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../fonts/Tiny5.ttf").to_vec());

        fonts
    })
});

/// The longest side of an image inside a drawing. A small file can say it's enormous.
const MAX_IMAGE_SIDE: u32 = 4096;

/// Images have to be part of the drawing. By default, a path would read a file from this server.
fn images() -> ImageHrefResolver<'static> {
    let resolve_data = ImageHrefResolver::default_data_resolver();

    ImageHrefResolver {
        resolve_data: Box::new(move |mime, data, options, resolvers| {
            let is_small = |data: &[u8]| {
                image::ImageReader::new(Cursor::new(data))
                    .with_guessed_format()
                    .ok()
                    .and_then(|reader| reader.into_dimensions().ok())
                    .is_some_and(|(width, height)| width.max(height) <= MAX_IMAGE_SIDE)
            };

            resolve_data(mime, data, options, resolvers).filter(|image| match image {
                ImageKind::PNG(data) | ImageKind::JPEG(data) | ImageKind::GIF(data) | ImageKind::WEBP(data) => {
                    is_small(data)
                }
                ImageKind::SVG(_) => true,
            })
        }),
        resolve_string: Box::new(|_, _, _| None),
    }
}

/// Draw each part of a white screen, as a PNG.
pub fn render(canvas: &Canvas, parts: &[Part]) -> Result<Vec<u8>, RenderError> {
    let (width, height) = canvas.viewed();
    let mut pixmap = pixmap(width, height);
    let scaled = |length: u32| (length as f32 * canvas.scale).round() as u32;
    let mut photos = Vec::new();

    for part in parts {
        // Drawing each part by itself keeps it from spilling into the others...
        let (part_width, part_height) = (scaled(part.width).max(1), scaled(part.height).max(1));
        let mut drawn = self::pixmap(part_width, part_height);
        let tree = parse(&part.elements, part.width, part.height)?;
        resvg::render(
            &tree,
            Transform::from_scale(canvas.scale, canvas.scale),
            &mut drawn.as_mut(),
        );
        find_photos(tree.root(), Transform::identity(), None, &mut |photo| {
            let within = |side: f32, offset: u32, limit: u32| {
                ((side * canvas.scale).round().max(0.0) as u32 + scaled(offset)).min(limit)
            };
            photos.push((
                within(photo.left(), part.x, width)..within(photo.right(), part.x, width),
                within(photo.top(), part.y, height)..within(photo.bottom(), part.y, height),
            ));
        });
        pixmap.draw_pixmap(
            scaled(part.x) as i32,
            scaled(part.y) as i32,
            drawn.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    encode(canvas, &pixmap, &photos)
}

/// The columns and rows that a photo covers.
type Area = (Range<u32>, Range<u32>);

/// Find where a drawing has photos, without the parts that were cropped.
fn find_photos(group: &Group, transform: Transform, crop: Option<Rect>, found: &mut impl FnMut(Rect)) {
    let transform = transform.pre_concat(group.transform());
    let cropped = |bounds: Rect| match crop {
        Some(crop) => bounds.intersect(&crop),
        None => Some(bounds),
    };
    let crop = match group.clip_path() {
        Some(clip) => clip
            .root()
            .abs_bounding_box()
            .and_then(|bounds| bounds.transform(transform.pre_concat(clip.transform())))
            .and_then(cropped),
        None => crop,
    };

    for node in group.children() {
        match node {
            Node::Group(group) => find_photos(group, transform, crop, found),
            Node::Image(image) if !matches!(image.kind(), ImageKind::SVG(_)) => {
                let bounds = image.abs_bounding_box();
                if let Some(bounds) = crop.map_or(Some(bounds), |crop| bounds.intersect(&crop)) {
                    found(bounds);
                }
            }
            _ => {}
        }
    }
}

fn pixmap(width: u32, height: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(width, height).expect("every part of a screen has an area");
    pixmap.fill(Color::WHITE);

    pixmap
}

/// Measure escaped text as it will be drawn, from the start of its first letter to where the next would go.
pub fn text_width(font: &str, size: f32, text: &str) -> f32 {
    text_box(font, size, text).map_or(0.0, |bounds| bounds.width())
}

/// How far a font reaches above and below its baseline.
pub fn font_height(font: &str, size: f32) -> (f32, f32) {
    text_box(font, size, "x").map_or((size, 0.0), |bounds| (-bounds.top(), bounds.bottom()))
}

fn text_box(font: &str, size: f32, text: &str) -> Option<Rect> {
    let tree = parse(&format!(r#"<text {font} font-size="{size}">{text}</text>"#), 1, 1).ok()?;

    match tree.root().children().first()? {
        Node::Text(text) => Some(text.bounding_box()),
        Node::Group(group) => match group.children().first()? {
            Node::Text(text) => Some(text.bounding_box()),
            _ => None,
        },
        _ => None,
    }
}

fn parse(elements: &str, width: u32, height: u32) -> Result<Tree, RenderError> {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{elements}</svg>"#);
    let resolvers = Resolvers {
        font: &*FONTS,
        image_href: images(),
    };

    Ok(Tree::from_str(&svg, &Options::default(), &resolvers)?)
}

/// Give each pixel the closest shade the panel has.
fn encode(canvas: &Canvas, pixmap: &Pixmap, photos: &[Area]) -> Result<Vec<u8>, RenderError> {
    let (width, height) = canvas.viewed();
    let lightest = (1_u32 << canvas.bit_depth) - 1;
    let shades = shades(pixmap, photos, lightest as i32, canvas.is_inverted);
    let shade = |x: u32, y: u32| u32::from(shades[(y * width + x) as usize]);

    let mut bytes = Vec::new();
    for y in 0..canvas.height {
        let (mut byte, mut filled) = (0_u32, 0);

        for x in 0..canvas.width {
            // Where this pixel of the panel falls in what was drawn...
            let (x, y) = match canvas.rotation {
                90 => (y, height - 1 - x),
                180 => (width - 1 - x, height - 1 - y),
                270 => (width - 1 - y, x),
                _ => (x, y),
            };
            byte = byte << canvas.bit_depth | shade(x, y);
            filled += canvas.bit_depth;

            if filled == 8 {
                bytes.push(byte as u8);
                (byte, filled) = (0, 0);
            }
        }
        if filled > 0 {
            bytes.push((byte << (8 - filled)) as u8);
        }
    }

    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, canvas.width, canvas.height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::from_u8(canvas.bit_depth).expect("PNG has this bit depth"));
    encoder.write_header()?.write_image_data(&bytes)?;

    // An OG only has memory for so much, and black and white always fits...
    if image.len() >= OG_MAX_BYTES && canvas.width * canvas.height <= 800 * 480 && canvas.bit_depth > 1 {
        return encode(
            &Canvas {
                bit_depth: 1,
                ..*canvas
            },
            pixmap,
            photos,
        );
    }

    Ok(image)
}

/// From 0 for black up to `lightest` for each pixel.
///
/// Photos are dithered, which passes on what's lost by rounding each pixel to the ones around it. Floyd and Steinberg's
/// shares keep that from forming patterns.
fn shades(pixmap: &Pixmap, photos: &[Area], lightest: i32, is_inverted: bool) -> Vec<u8> {
    const WHITE: i32 = 255_000;
    let (width, height) = (pixmap.width() as usize, pixmap.height() as usize);
    let mut levels: Vec<i32> = pixmap.pixels().iter().map(|pixel| brightness(pixel) as i32).collect();
    let mut is_photo = vec![false; levels.len()];
    for (columns, rows) in photos {
        for y in rows.clone() {
            is_photo[(y as usize * width + columns.start as usize)..(y as usize * width + columns.end as usize)]
                .fill(true);
        }
    }

    let mut shades = Vec::with_capacity(levels.len());
    for index in 0..levels.len() {
        let level = levels[index].clamp(0, WHITE);
        let shade = if lightest == 1 && !is_photo[index] {
            // Rounding to the closest would lose thin strokes, such as the one through a small dollar sign.
            i32::from(level >= WHITE * 3 / 5)
        } else {
            (level * lightest + WHITE / 2) / WHITE
        };
        // An inverted photo would be a negative.
        let shown = if is_inverted && !is_photo[index] {
            lightest - shade
        } else {
            shade
        };
        shades.push(shown as u8);

        if is_photo[index] {
            let lost = level - shade * WHITE / lightest;
            let (x, y) = (index % width, index / width);
            for (dx, dy, share) in [(1_isize, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)] {
                let Some(x) = x.checked_add_signed(dx).filter(|x| *x < width) else {
                    continue;
                };
                if y + dy < height && is_photo[(y + dy) * width + x] {
                    levels[(y + dy) * width + x] += lost * share / 16;
                }
            }
        }
    }

    shades
}

/// From 0 for black to 255,000 for white.
fn brightness(pixel: &PremultipliedColorU8) -> u32 {
    u32::from(pixel.red()) * 299 + u32::from(pixel.green()) * 587 + u32::from(pixel.blue()) * 114
}
