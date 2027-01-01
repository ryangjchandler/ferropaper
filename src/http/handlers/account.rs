use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

pub async fn show(user: Authenticated<User>) -> Page {
    inertia::render("Account", props! { username => &user.username })
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateUsername {
    #[validate(required, max_length(255))]
    username: String,
}

pub async fn update_username(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateUsername>,
) -> laravel::Result<Redirect> {
    update!(user {
        username: form.username
    })
    .await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// This signs out everywhere else.
pub async fn update_password(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    Ok(Redirect::back())
}
