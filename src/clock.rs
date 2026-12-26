use std::sync::LazyLock;

use laravel::time::Timestamp;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{FontdbResolver, Options, Resolvers, Tree, fontdb};

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 480;

const FILENAME_PREFIX: &str = "screen-clock1-";

static FONTS: LazyLock<FontdbResolver> = LazyLock::new(|| {
    FontdbResolver::new(|| {
        let mut fonts = fontdb::Database::new();
        fonts.load_font_data(include_bytes!("../resources/fonts/InstrumentSerif-Regular.ttf").to_vec());

        fonts
    })
});

/// A screen showing the time and date of one minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    minute: Timestamp,
}

impl Clock {
    pub fn now() -> Self {
        Self::at(laravel::now().timestamp().as_second()).expect("the current time is a valid timestamp")
    }

    pub fn at(timestamp: i64) -> Option<Self> {
        let start_of_minute = timestamp.checked_sub(timestamp.rem_euclid(60))?;
        let minute = Timestamp::from_second(start_of_minute).ok()?;

        Some(Self { minute })
    }

    pub fn from_filename(filename: &str) -> Option<Self> {
        Self::at(filename.strip_prefix(FILENAME_PREFIX)?.parse().ok()?)
    }

    /// The name a device saves this screen under. It must end in a ten-digit timestamp.
    pub fn filename(self) -> String {
        format!("{FILENAME_PREFIX}{}", self.timestamp())
    }

    pub fn timestamp(self) -> i64 {
        self.minute.as_second()
    }

    /// Draw the screen as a 1-bit PNG.
    pub fn render(self, timezone: &str) -> laravel::Result<Vec<u8>> {
        let local = self.minute.in_tz(timezone)?;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" font-family="Instrument Serif" text-anchor="middle">
                <text x="400" y="290" font-size="300">{}</text>
                <text x="400" y="400" font-size="64">{}</text>
            </svg>"#,
            local.strftime("%H:%M"),
            local.strftime("%A %-d %B"),
        );
        let resolvers = Resolvers {
            font: &*FONTS,
            ..Resolvers::default()
        };
        let tree = Tree::from_str(&svg, &Options::default(), &resolvers)?;
        let mut pixmap = Pixmap::new(WIDTH, HEIGHT).expect("the screen has an area");
        resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());

        encode(&pixmap)
    }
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
