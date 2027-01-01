use laravel::config::Section;

/// How requests reach the server. Each is a list with commas between.
#[derive(Debug, Clone, Section)]
pub struct Network {
    /// The hosts to answer to besides the one in `APP_URL`.
    #[env("TRUSTED_HOSTS", default = "")]
    pub trusted_hosts: String,

    /// The addresses or networks of proxies that say which address and scheme someone used.
    #[env("TRUSTED_PROXIES", default = "")]
    pub trusted_proxies: String,
}
