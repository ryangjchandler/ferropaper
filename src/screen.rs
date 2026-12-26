use std::sync::LazyLock;

use resvg::tiny_skia::{Color, Pixmap, PremultipliedColorU8, Rect, Transform};
use resvg::usvg::{FontdbResolver, Node, Options, Resolvers, Tree, fontdb};

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 480;

static FONTS: LazyLock<FontdbResolver> = LazyLock::new(|| {
    FontdbResolver::new(|| {
        let mut fonts = fontdb::Database::new();
        fonts.load_font_data(include_bytes!("../resources/fonts/InstrumentSerif-Regular.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../resources/fonts/Inter-Medium.ttf").to_vec());
        fonts.load_font_data(include_bytes!("../resources/fonts/Tiny5.ttf").to_vec());

        fonts
    })
});

/// Draw SVG elements on a white screen, as a 1-bit PNG.
pub fn render(elements: &str) -> laravel::Result<Vec<u8>> {
    let tree = parse(elements)?;
    let mut pixmap = Pixmap::new(WIDTH, HEIGHT).expect("the screen has an area");
    pixmap.fill(Color::WHITE);
    resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());

    encode(&pixmap)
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
    let tree = parse(&format!(r#"<text {font} font-size="{size}">{text}</text>"#)).ok()?;

    match tree.root().children().first()? {
        Node::Text(text) => Some(text.bounding_box()),
        Node::Group(group) => match group.children().first()? {
            Node::Text(text) => Some(text.bounding_box()),
            _ => None,
        },
        _ => None,
    }
}

fn parse(elements: &str) -> laravel::Result<Tree> {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">{elements}</svg>"#);
    let resolvers = Resolvers {
        font: &*FONTS,
        ..Resolvers::default()
    };

    Ok(Tree::from_str(&svg, &Options::default(), &resolvers)?)
}

/// Each pixel is black or white, whichever is closer.
fn encode(pixmap: &Pixmap) -> laravel::Result<Vec<u8>> {
    let bits: Vec<u8> = pixmap
        .pixels()
        .chunks(8)
        .map(|pixels| {
            pixels
                .iter()
                .fold(0, |byte, pixel| byte << 1 | u8::from(is_white(pixel)))
        })
        .collect();

    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    encoder.write_header()?.write_image_data(&bits)?;

    Ok(image)
}

fn is_white(pixel: &PremultipliedColorU8) -> bool {
    let brightness = u32::from(pixel.red()) * 299 + u32::from(pixel.green()) * 587 + u32::from(pixel.blue()) * 114;

    brightness >= 127_500
}
