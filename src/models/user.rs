use laravel::auth::{Authenticatable, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::db::values;
use laravel::hash::{Password, PasswordHash};
use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;
use laravel::{db, str};

/// The person who looks after this server. There's only one.
#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    #[auth(username)]
    pub username: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// Whether Ferropaper made up the password, and they still have to choose their own.
    pub has_generated_password: bool,
    /// What an authenticator app needs to make codes, once it's on.
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    /// Create the first user unless there is one, and log the password, because nothing else can show it.
    pub async fn create_first() -> laravel::Result<()> {
        if Self::query().exists().await? {
            return Ok(());
        }

        let password = str::random(20);
        match Self::create_admin(&password).await {
            Ok(user) => {
                tracing::warn!(
                    "Sign in to Ferropaper with username {} and password {password}, then choose your own password.",
                    user.username,
                );

                Ok(())
            }
            // Another server that started at the same time got there first...
            Err(error) if db::is_unique_violation(&error) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Give the user a new password, which signs them out everywhere, and return it with their username.
    pub async fn reset_password() -> laravel::Result<(String, String)> {
        let password = str::random(20);
        let user = match Self::query().first().await? {
            Some(mut user) => {
                update!(user {
                    password: Password::from(password.as_str()),
                    has_generated_password: true
                })
                .await?;

                user
            }
            None => Self::create_admin(&password).await?,
        };

        Ok((user.username, password))
    }

    /// This doesn't load the user, which fails when `APP_KEY` has changed since they turned it on.
    pub async fn turn_off_two_factor() -> laravel::Result<()> {
        db::table("users")
            .update(values! { two_factor: None::<String> })
            .await?;

        Ok(())
    }

    async fn create_admin(password: &str) -> laravel::Result<Self> {
        create!(User {
            username: "admin",
            password,
            has_generated_password: true,
        })
        .await
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            username: fake.unique().email(),
            password: "password",
            has_generated_password: false,
        })
    }
}
