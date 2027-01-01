use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::own_passwords;
use crate::models::User;

/// Send someone who signed in with a password Ferropaper made up to choose their own.
#[middleware]
pub async fn require_own_password(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.user().await?.is_some_and(|user| user.has_generated_password) {
        return Ok(redirect!(own_passwords::create).into_response());
    }

    Ok(next.run(request).await)
}
