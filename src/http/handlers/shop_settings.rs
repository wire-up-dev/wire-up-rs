use laravel::auth::Auth;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};
use serde_json::{Value, json};

use crate::http::handlers::users::{authorize, toast};
use crate::localization::{t, t_with};
use crate::models::User;
use crate::services::settings;
use crate::services::shop::{self, MAX_SHIPPING_RATES};
use crate::services::site_settings::SiteSettings;

#[laravel::input]
#[validate(anyone)]
pub struct ShopForm {
    #[serde(default)]
    countries: Vec<Value>,
    #[serde(default)]
    rates: Vec<Value>,
    #[serde(default)]
    automatic_tax: bool,
    #[serde(default)]
    prices_include_tax: bool,
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

pub async fn edit(auth: Auth<User>) -> laravel::Result<InertiaPage> {
    let viewer = authorize(&auth, "settings.view").await?;
    let settings = SiteSettings::current().await?;
    let countries: Vec<Value> = shop::country_options()
        .into_iter()
        .map(|(code, name)| json!({ "value": code, "label": name }))
        .collect();
    let rates: Vec<Value> = shop::shipping_rates(&settings)
        .into_iter()
        .map(|rate| json!({ "name": rate.name, "amount": rate.amount }))
        .collect();

    Ok(inertia::render(
        "Settings/Shop",
        props! {
            form => json!({
                "countries": shop::shipping_countries(&settings),
                "rates": rates,
                "automatic_tax": shop::calculates_tax(&settings),
                "prices_include_tax": shop::prices_include_tax(&settings),
            }),
            country_options => countries,
            max_rates => MAX_SHIPPING_RATES,
            currency_symbol => settings.currency_symbol().await?,
            can_edit => viewer.may("settings.edit").await?,
        },
    ))
}

pub async fn update(auth: Auth<User>, form: ValidRequest<ShopForm>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    let options = shop::country_options();
    let mut errors = InvalidInput::new();

    let mut countries = Vec::new();
    let mut unknown_country = false;
    for country in &form.countries {
        let code = text(Some(country));
        if options.iter().any(|(option, _)| *option == code) {
            if !countries.contains(&code) {
                countries.push(code);
            }
        } else {
            unknown_country = true;
        }
    }
    if unknown_country {
        errors.add("countries", t("Choose countries from the list.").await);
    }

    if form.rates.len() > MAX_SHIPPING_RATES {
        errors.add(
            "rates",
            t_with(
                "Add at most :count shipping rates.",
                &[("count", &MAX_SHIPPING_RATES.to_string())],
            )
            .await,
        );
    }
    let mut rates = Vec::new();
    for (index, rate) in form.rates.iter().enumerate() {
        let name = text(rate.get("name"));
        let amount = text(rate.get("amount"));
        if name.is_empty() {
            errors.add(format!("rates.{index}.name"), t("Enter a name for this rate.").await);
        } else if name.chars().count() > 100 {
            errors.add(
                format!("rates.{index}.name"),
                t("Keep the rate name under 100 characters.").await,
            );
        }
        let valid_amount = amount
            .parse::<f64>()
            .is_ok_and(|value| value.is_finite() && (0.0..=100_000.0).contains(&value));
        if !valid_amount {
            errors.add(
                format!("rates.{index}.amount"),
                t("Enter a price from 0 to 100000.").await,
            );
        }
        rates.push(json!({ "name": name, "amount": amount }));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::update([
        ("shop_shipping_countries".to_owned(), json!(countries)),
        ("shop_shipping_rates".to_owned(), Value::Array(rates)),
        ("shop_automatic_tax".to_owned(), json!(form.automatic_tax)),
        ("shop_prices_include_tax".to_owned(), json!(form.prices_include_tax)),
    ])
    .await?;

    Ok(Redirect::back().with(
        "toast",
        toast(t("Shop settings have been updated.").await, "success", None),
    ))
}
