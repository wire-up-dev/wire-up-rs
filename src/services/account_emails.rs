use laravel::auth::{EmailVerification, Passwords};
use laravel::mail::{self, Address, Mailable, Message};
use laravel::view::{data, view};
use serde::{Deserialize, Serialize};

use crate::http::handlers::auth;
use crate::localization::{self, phrase, t, t_with};
use crate::models::User;
use crate::services::mail_frame::{self, MailFrame};
use crate::services::site_settings::SiteSettings;
use crate::services::submissions::sender;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AccountLetter {
    from: Address,
    frame: MailFrame,
    heading: String,
    intro: String,
    button: String,
    expiry: String,
    fallback: String,
}

impl AccountLetter {
    async fn new(heading: &str, intro: &str, button: &str, expiry: &str) -> laravel::Result<Self> {
        let settings = SiteSettings::current().await?;

        Ok(Self {
            from: sender(&settings),
            frame: mail_frame::current().await,
            heading: t(heading).await,
            intro: t_with(intro, &[("app", &settings.brand_name())]).await,
            button: t(button).await,
            expiry: t_with(expiry, &[("minutes", "60")]).await,
            fallback: t("If the button doesn't work, paste this URL into your browser:").await,
        })
    }

    fn message(&self, url: &str) -> Message {
        Message::new()
            .from(self.from.clone())
            .subject(self.heading.clone())
            .view(view(
                "mail.account-link",
                data! { frame => self.frame, letter => self, url => url },
            ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetEmail {
    pub url: String,
    pub token: String,
    letter: AccountLetter,
}

impl Mailable for PasswordResetEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.letter.message(&self.url))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailConfirmation {
    pub url: String,
    letter: AccountLetter,
}

impl Mailable for EmailConfirmation {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.letter.message(&self.url))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwoFactorTurnedOff {
    pub url: String,
    letter: AccountLetter,
}

impl Mailable for TwoFactorTurnedOff {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.letter.message(&self.url))
    }
}

pub async fn send_two_factor_turned_off(user: &User) -> laravel::Result<()> {
    let letter = AccountLetter::new(
        phrase("Two-factor authentication was turned off"),
        phrase("An administrator turned off two-factor authentication for your :app account. You now sign in without a code from your authenticator app."),
        phrase("Sign in"),
        phrase("After you sign in, you can turn it on again on your account page. If you didn't expect this email, contact the people who run the site."),
    )
    .await?;
    let url = localization::url(&laravel::url::to("/login")).await;

    mail::to(user).queue(TwoFactorTurnedOff { url, letter }).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailAddressChanged {
    pub url: String,
    letter: AccountLetter,
}

impl Mailable for EmailAddressChanged {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.letter.message(&self.url))
    }
}

pub async fn send_email_address_changed(old_address: &str) -> laravel::Result<()> {
    let letter = AccountLetter::new(
        phrase("Your email address was changed"),
        phrase("An administrator changed the email address of your :app account. You can no longer sign in with this address."),
        phrase("Visit the site"),
        phrase("If you didn't expect this email, contact the people who run the site."),
    )
    .await?;
    let url = localization::url(&laravel::url::to("/")).await;

    mail::to(old_address).queue(EmailAddressChanged { url, letter }).await
}

pub async fn send_reset_link(passwords: &Passwords<User>, email: &str) -> laravel::Result<()> {
    let letter = AccountLetter::new(
        phrase("Reset your password"),
        phrase("We received a request to reset the password for your :app account. Use the button below to choose a new password."),
        phrase("Reset password"),
        phrase("This link expires in :minutes minutes. If you didn't ask to reset your password, you can ignore this email."),
    )
    .await?;

    passwords
        .send_reset_link_with(email, async |user, token| {
            let url = laravel::url::route(auth::show_reset_password, [("token", token.as_str()), ("email", email)])?;
            let url = localization::url(&url).await;

            mail::to(&user).queue(PasswordResetEmail { url, token, letter }).await
        })
        .await
}

pub async fn send_confirmation(verification: &EmailVerification<User>, user: &User) -> laravel::Result<()> {
    let letter = AccountLetter::new(
        phrase("Verify your email address"),
        phrase("Use the button below to verify the email address for your :app account."),
        phrase("Verify email address"),
        phrase("This link expires in :minutes minutes. If you didn't create an account, you can ignore this email."),
    )
    .await?;
    let url = localization::url(&verification.url(user)?).await;

    mail::to(user).queue(EmailConfirmation { url, letter }).await
}
