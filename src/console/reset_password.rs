use laravel::console::{Console, command};

use crate::models::User;

/// Show a new password for signing in, and sign out everyone who used the old one.
#[command("user:reset-password")]
async fn reset_password(console: &mut Console) -> laravel::Result<()> {
    let (username, password) = User::reset_password().await?;

    console.line(format!("Username: {username}"));
    console.line(format!("Password: {password}"));

    Ok(())
}
