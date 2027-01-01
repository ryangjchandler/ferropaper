use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::devices;
use crate::models::User;

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("SignIn", props! {})
}

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[validate(required)]
    username: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<SignIn>) -> laravel::Result<Redirect> {
    // Usernames are saved in lower case, because SQLite tells cases apart...
    let username = form.username.to_lowercase();
    auth.attempt(&username, &form.password).remember(form.remember).await?;

    Ok(Redirect::intended(devices::index, ()))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout_current_device().await?;

    Ok(Redirect::to("/login"))
}
