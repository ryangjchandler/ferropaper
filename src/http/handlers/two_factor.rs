use laravel::auth::{Authenticated, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::{devices, sessions};
use crate::models::User;

/// The session key that shows the recovery codes once.
pub const SHOWS_RECOVERY_CODES: &str = "shows_recovery_codes";

/// Ask for a code, after someone has entered the right password.
#[laravel::auth::page(two_factor_challenge)]
pub async fn show_challenge(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(inertia::render("EnterCode", props! {}).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required)]
    code: Password,
}

pub async fn challenge(two_factor: TwoFactor<User>, Valid(form): Valid<Challenge>) -> laravel::Result<Redirect> {
    two_factor.challenge(&form.code).await?;

    Ok(Redirect::intended(devices::index, ()))
}

/// Changing how someone signs in takes their password, in case they left a browser open.
#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    current_password: Password,
}

/// Start setting it up. Nothing changes until they enter a code.
pub async fn store(two_factor: TwoFactor<User>, _: Valid<ConfirmPassword>) -> laravel::Result<Redirect> {
    two_factor.enable().await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmSetup {
    #[validate(required)]
    code: Password,
}

pub async fn confirm(two_factor: TwoFactor<User>, Valid(form): Valid<ConfirmSetup>) -> laravel::Result<Redirect> {
    two_factor.confirm(&form.code).await?;

    Ok(Redirect::back().with(SHOWS_RECOVERY_CODES, true))
}

pub async fn cancel(user: Authenticated<User>, two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    // Once it's on, turning it off takes a password...
    if !user.has_two_factor() {
        two_factor.disable().await?;
    }

    Ok(Redirect::back())
}

pub async fn replace_recovery_codes(
    two_factor: TwoFactor<User>,
    _: Valid<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    two_factor.regenerate_recovery_codes().await?;

    Ok(Redirect::back().with(SHOWS_RECOVERY_CODES, true))
}

pub async fn destroy(two_factor: TwoFactor<User>, _: Valid<ConfirmPassword>) -> laravel::Result<Redirect> {
    two_factor.disable().await?;

    Ok(Redirect::back())
}
