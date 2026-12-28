use std::sync::LazyLock;

use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, PremultipliedColorU8, Rect, Transform};
use resvg::usvg::{FontdbResolver, Node, Options, Resolvers, Tree, fontdb};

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

    /// The width and height that plugins draw in.
    pub fn size(&self) -> (u32, u32) {
        let (width, height) = self.viewed();
        let shrink = |side: u32| (side as f32 / self.scale).round() as u32;

        (shrink(width), shrink(height))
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
        fonts.load_font_data(include_bytes!("../resources/fonts/InstrumentSerif-Regular.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../resources/fonts/Inter-Medium.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../resources/fonts/Tiny5.ttf").to_vec());

        fonts
    })
});

/// Draw each part of a white screen, as a PNG.
pub fn render(canvas: &Canvas, parts: &[Part]) -> laravel::Result<Vec<u8>> {
    let (width, height) = canvas.viewed();
    let mut pixmap = pixmap(width, height);
    let scaled = |length: u32| (length as f32 * canvas.scale).round() as u32;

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
        pixmap.draw_pixmap(
            scaled(part.x) as i32,
            scaled(part.y) as i32,
            drawn.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    encode(canvas, &pixmap)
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

fn parse(elements: &str, width: u32, height: u32) -> laravel::Result<Tree> {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{elements}</svg>"#);
    let resolvers = Resolvers {
        font: &*FONTS,
        ..Resolvers::default()
    };

    Ok(Tree::from_str(&svg, &Options::default(), &resolvers)?)
}

/// Give each pixel the closest shade the panel has.
fn encode(canvas: &Canvas, pixmap: &Pixmap) -> laravel::Result<Vec<u8>> {
    let (width, height) = canvas.viewed();
    let lightest = (1_u32 << canvas.bit_depth) - 1;
    let shade = |x: u32, y: u32| {
        let pixel = pixmap.pixel(x, y).expect("the pixel is on the screen");
        let shade = (brightness(&pixel) * lightest + 127_500) / 255_000;

        if canvas.is_inverted { lightest - shade } else { shade }
    };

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
        );
    }

    Ok(image)
}

/// From 0 for black to 255,000 for white.
fn brightness(pixel: &PremultipliedColorU8) -> u32 {
    u32::from(pixel.red()) * 299 + u32::from(pixel.green()) * 587 + u32::from(pixel.blue()) * 114
}
