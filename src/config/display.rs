use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Display {
    /// The IANA time zone that screens show times in.
    #[env("DISPLAY_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// Send every device the test card instead of the clock.
    #[env("DISPLAY_TEST_CARD", default = false)]
    pub test_card: bool,
}
