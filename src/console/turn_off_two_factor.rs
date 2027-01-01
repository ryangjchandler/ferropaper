use laravel::console::{Console, command};

use crate::models::User;

/// Let the user sign in with only their password, for when they've lost their phone and recovery codes.
#[command("user:turn-off-two-factor")]
async fn turn_off_two_factor(console: &mut Console) -> laravel::Result<()> {
    User::turn_off_two_factor().await?;

    console.success("The password is enough to sign in now.");

    Ok(())
}
