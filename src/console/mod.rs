mod inspire;
mod preview_plugin;
mod reset_password;
mod turn_off_two_factor;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
