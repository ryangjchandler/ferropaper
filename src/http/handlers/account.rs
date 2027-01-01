use laravel::auth::{Auth, Authenticated, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::json;

use crate::http::handlers::two_factor::SHOWS_RECOVERY_CODES;
use crate::models::User;

pub async fn show(user: Authenticated<User>, two_factor: TwoFactor<User>, session: Session) -> laravel::Result<Page> {
    let recovery_codes = user
        .two_factor
        .as_ref()
        .map(|credentials| credentials.recovery_codes().to_vec());
    let page = inertia::render(
        "Account",
        props! { username => &user.username, recovery_codes_left => recovery_codes.as_ref().map(Vec::len) },
    );

    // Flashed, because the browser would keep props in its history...
    Ok(if let Some(setup) = two_factor.pending()? {
        page.flash(
            "two_factor_setup",
            json!({ "qr_code": setup.qr_code_svg()?, "key": setup.secret() }),
        )
    } else if session.get::<bool>(SHOWS_RECOVERY_CODES) == Some(true) {
        page.flash("recovery_codes", recovery_codes)
    } else {
        page
    })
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
        username: form.username.to_lowercase()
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
