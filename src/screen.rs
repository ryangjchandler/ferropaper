use std::sync::LazyLock;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{FontdbResolver, Options, Resolvers, Tree, fontdb};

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

/// Draw black SVG elements on a white screen, as a 1-bit PNG.
pub fn render(elements: &str) -> laravel::Result<Vec<u8>> {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">{elements}</svg>"#);
    let resolvers = Resolvers {
        font: &*FONTS,
        ..Resolvers::default()
    };
    let tree = Tree::from_str(&svg, &Options::default(), &resolvers)?;
    let mut pixmap = Pixmap::new(WIDTH, HEIGHT).expect("the screen has an area");
    resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());

    encode(&pixmap)
}

/// The background is transparent and everything drawn is black, so opacity alone decides each pixel.
fn encode(pixmap: &Pixmap) -> laravel::Result<Vec<u8>> {
    let bits: Vec<u8> = pixmap
        .pixels()
        .chunks(8)
        .map(|pixels| {
            pixels
                .iter()
                .fold(0, |byte, pixel| byte << 1 | u8::from(pixel.alpha() < 128))
        })
        .collect();

    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    encoder.write_header()?.write_image_data(&bits)?;

    Ok(image)
}
