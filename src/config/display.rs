use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Display {
    /// The IANA time zone that screens show times in.
    #[env("DISPLAY_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// The plugin a device shows until it has one of its own, named after its file in `plugins/`.
    #[env("DISPLAY_PLUGIN", default = "clock")]
    pub plugin: String,

    /// Where to send emails about devices. Nothing is emailed without one.
    #[env("ALERT_EMAIL")]
    pub alert_email: Option<String>,
}
