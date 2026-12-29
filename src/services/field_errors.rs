use crate::localization::{self, OLDER_CHOICE, OLDER_EMAIL, OLDER_LENGTH, OLDER_NUMBER};

pub async fn email(attribute: &str) -> String {
    localization::t_or_older(
        "Enter a valid email address, such as name@example.com.",
        OLDER_EMAIL,
        &[("attribute", attribute)],
    )
    .await
}

pub async fn number(attribute: &str) -> String {
    localization::t_or_older("Enter a number.", OLDER_NUMBER, &[("attribute", attribute)]).await
}

pub async fn choice(attribute: &str) -> String {
    localization::t_or_older(
        "Choose an option from the list.",
        OLDER_CHOICE,
        &[("attribute", attribute)],
    )
    .await
}

pub async fn too_long(attribute: &str, max: usize) -> String {
    localization::t_or_older(
        "Use :max characters or fewer.",
        OLDER_LENGTH,
        &[("attribute", attribute), ("max", &max.to_string())],
    )
    .await
}
