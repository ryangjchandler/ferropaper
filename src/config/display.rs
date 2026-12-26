use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Display {
    /// The IANA time zone that screens show times in.
    #[env("DISPLAY_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// The plugin every device shows, named after its file in `plugins/`.
    #[env("DISPLAY_PLUGIN", default = "clock")]
    pub plugin: String,
}
