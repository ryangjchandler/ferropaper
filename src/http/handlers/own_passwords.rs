use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::{account, devices};
use crate::models::User;

/// Ask for a password to replace the one Ferropaper made up.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Response> {
    if !user.has_generated_password {
        return Ok(redirect!(account::show).into_response());
    }

    Ok(inertia::render("ChoosePassword", props! { username => &user.username }).into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChoosePassword {
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn store(
    auth: Auth<User>,
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ChoosePassword>,
) -> laravel::Result<Redirect> {
    // After this, changing it takes the current one...
    if !user.has_generated_password {
        return Ok(redirect!(account::show));
    }
    if auth.check_password(&form.password).await? {
        invalid!(password => "Choose a different password from the one you signed in with.");
    }

    auth.update_password(&form.password).await?;
    update!(user {
        has_generated_password: false
    })
    .await?;

    Ok(redirect!(devices::index))
}
