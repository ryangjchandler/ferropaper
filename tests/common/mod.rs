use app::models::User;

/// Who tests sign in as.
pub async fn owner() -> User {
    match User::query().first().await.unwrap() {
        Some(user) => user,
        None => User::factory().create().await.unwrap(),
    }
}
