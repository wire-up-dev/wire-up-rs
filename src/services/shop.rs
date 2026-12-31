use std::collections::BTreeMap;

use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::localization;
use crate::models::behaviours::truthy;
use crate::models::{HasPublishing, PRICE_FIELD, Record, RecordType, is_numeric};
use crate::services::countries;
use crate::services::prices;
use crate::services::record_type_presets::{BILLING_FIELD, SHIPPABLE_FIELD};
use crate::services::site_settings::{SiteSettings, currency_for};
use crate::services::stripe;

pub const ONE_TIME: &str = "one-time";
pub const MONTHLY: &str = "monthly";
pub const YEARLY: &str = "yearly";
pub const MAX_SHIPPING_RATES: usize = 5;
pub const CART_KEY: &str = "cart";
pub const MAX_QUANTITY: u32 = 99;

const UNSHIPPABLE_REGIONS: [&str; 28] = [
    "AS", "CC", "CP", "CQ", "CU", "CX", "DG", "EA", "EU", "EZ", "FM", "HM", "IC", "IR", "KP", "MH", "MP", "NF", "PW",
    "QO", "SD", "SY", "UM", "UN", "VI", "XA", "XB", "ZZ",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShippingRate {
    pub name: String,
    pub amount: String,
}

pub struct CartLine {
    pub record: Record,
    pub record_type: RecordType,
    pub locale: String,
    pub quantity: u32,
    pub unit_amount: i64,
    pub line_amount: i64,
}

impl CartLine {
    pub async fn heading(&self) -> laravel::Result<String> {
        localization::with_locale(&self.locale, self.record.display_heading()).await
    }

    pub async fn url(&self) -> laravel::Result<Option<String>> {
        if !self.record_type.has_detail_page {
            return Ok(None);
        }

        localization::with_locale(&self.locale, self.record.url(&self.record_type))
            .await
            .map(Some)
    }
}

pub fn sells_online(settings: &SiteSettings) -> bool {
    stripe::configured(settings)
}

pub async fn is_open(settings: &SiteSettings) -> laravel::Result<bool> {
    Ok(sells_online(settings) && has_products().await?)
}

pub async fn has_products() -> laravel::Result<bool> {
    RecordType::query().filter(RecordType::sellable.eq(true)).exists().await
}

pub async fn to_minor(settings: &SiteSettings, amount: &str) -> laravel::Result<i64> {
    let decimals = settings.currency_decimals().await?;
    let value = amount.trim().parse::<f64>().unwrap_or_default();

    Ok((value * 10_f64.powi(decimals as i32)).round() as i64)
}

pub fn decimals_of(currency: &str) -> usize {
    currency_for(currency).map_or(2, |currency| currency.decimals)
}

pub fn major_units(amount: i64, currency: &str) -> f64 {
    amount as f64 / 10_f64.powi(decimals_of(currency) as i32)
}

pub fn format_minor(amount: i64, currency: &str) -> String {
    prices::written(major_units(amount, currency), currency, "en")
}

pub fn decimal_amount(amount: i64, currency: &str) -> String {
    let decimals = decimals_of(currency);

    format!("{:.*}", decimals, major_units(amount, currency))
}

pub fn country_options() -> Vec<(&'static str, &'static str)> {
    let mut options: Vec<_> = countries::COUNTRIES
        .iter()
        .copied()
        .filter(|(code, _)| !UNSHIPPABLE_REGIONS.contains(code))
        .collect();
    options.sort_by_key(|(_, name)| name.to_lowercase());

    options
}

pub fn shipping_countries(settings: &SiteSettings) -> Vec<String> {
    settings
        .get("shop_shipping_countries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|code| country_options().iter().any(|(option, _)| option == code))
        .map(str::to_owned)
        .collect()
}

pub fn shipping_rates(settings: &SiteSettings) -> Vec<ShippingRate> {
    settings
        .get("shop_shipping_rates")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|rate| {
            let name = rate
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())?;
            let amount = rate.get("amount").filter(|amount| is_numeric(amount))?;

            Some(ShippingRate {
                name: name.to_owned(),
                amount: scalar(amount),
            })
        })
        .take(MAX_SHIPPING_RATES)
        .collect()
}

pub fn calculates_tax(settings: &SiteSettings) -> bool {
    settings.flag("shop_automatic_tax", false)
}

pub fn prices_include_tax(settings: &SiteSettings) -> bool {
    settings.flag("shop_prices_include_tax", false)
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        other => other.to_string(),
    }
}

fn value(record: &Record, key: &str) -> Option<Value> {
    match record.data.as_ref()?.get(key)? {
        texts @ Value::Object(_) => localization::text_or_default(texts, &localization::current_locale()).cloned(),
        other => Some(other.clone()),
    }
}

pub fn price(record: &Record) -> Option<String> {
    let price = value(record, PRICE_FIELD)?;
    let positive = is_numeric(&price) && scalar(&price).parse::<f64>().is_ok_and(|amount| amount > 0.0);

    positive.then(|| scalar(&price))
}

pub fn billing(record: &Record) -> &'static str {
    let chosen = value(record, BILLING_FIELD).map(|billing| scalar(&billing).to_lowercase());

    match chosen.as_deref() {
        Some(MONTHLY) => MONTHLY,
        Some(YEARLY) => YEARLY,
        _ => ONE_TIME,
    }
}

pub fn is_subscription(record: &Record) -> bool {
    billing(record) != ONE_TIME
}

pub fn needs_shipping(record: &Record) -> bool {
    value(record, SHIPPABLE_FIELD).as_ref().is_some_and(truthy)
}

pub fn in_stock(record: &Record, quantity: u32) -> bool {
    record.stock.is_none_or(|stock| stock >= quantity)
}

pub async fn is_purchasable(
    record: &Record,
    record_type: &RecordType,
    settings: &SiteSettings,
) -> laravel::Result<bool> {
    Ok(is_for_sale(record, record_type, settings) && record.is_live_in_locale(None).await?)
}

fn is_for_sale(record: &Record, record_type: &RecordType, settings: &SiteSettings) -> bool {
    sells_online(settings) && record_type.sellable && price(record).is_some() && in_stock(record, 1)
}

async fn cart_locale(
    record: &Record,
    record_type: &RecordType,
    settings: &SiteSettings,
) -> laravel::Result<Option<String>> {
    if !is_for_sale(record, record_type, settings) || is_subscription(record) {
        return Ok(None);
    }
    let mut locales = vec![localization::current_locale()];
    locales.extend(localization::active_locale_codes().await?);
    for locale in locales {
        if record.is_live_in_locale(Some(&locale)).await? {
            return Ok(Some(locale));
        }
    }

    Ok(None)
}

pub async fn accepts(record: &Record, record_type: &RecordType, settings: &SiteSettings) -> laravel::Result<bool> {
    Ok(is_purchasable(record, record_type, settings).await? && !is_subscription(record))
}

pub fn max_quantity(record: &Record) -> u32 {
    record.stock.map_or(MAX_QUANTITY, |stock| stock.min(MAX_QUANTITY))
}

fn clamp(record: &Record, quantity: u32) -> u32 {
    quantity.min(max_quantity(record)).max(1)
}

pub fn stored(session: &Session) -> BTreeMap<i64, u32> {
    let Some(Value::Object(cart)) = session.get::<Value>(CART_KEY) else {
        return BTreeMap::new();
    };

    cart.iter()
        .filter_map(|(record_id, quantity)| {
            let record_id = record_id.parse::<i64>().ok()?;
            let quantity = u32::try_from(quantity.as_u64()?)
                .ok()
                .filter(|quantity| *quantity > 0)?;

            Some((record_id, quantity))
        })
        .collect()
}

fn store(session: &Session, cart: &BTreeMap<i64, u32>) {
    let map: Map<String, Value> = cart
        .iter()
        .map(|(record_id, quantity)| (record_id.to_string(), Value::from(*quantity)))
        .collect();
    session.put(CART_KEY, Value::Object(map));
}

pub fn clear(session: &Session) {
    session.forget(CART_KEY);
}

pub fn quantity_of(session: &Session, record_id: i64) -> u32 {
    stored(session).get(&record_id).copied().unwrap_or_default()
}

async fn sellable(record_id: i64) -> laravel::Result<Option<(Record, RecordType)>> {
    let Some(record) = Record::find(record_id).await? else {
        return Ok(None);
    };
    let record_type = RecordType::query().find_or_fail(record.record_type_id).await?;

    Ok(Some((record, record_type)))
}

pub fn add(session: &Session, record: &Record, quantity: u32) {
    let mut cart = stored(session);
    let total = cart
        .get(&record.id)
        .copied()
        .unwrap_or_default()
        .saturating_add(quantity);
    cart.insert(record.id, clamp(record, total));
    store(session, &cart);
}

pub async fn update(session: &Session, record_id: i64, quantity: i64) -> laravel::Result<()> {
    let mut cart = stored(session);
    if !cart.contains_key(&record_id) {
        return Ok(());
    }
    let settings = SiteSettings::current().await?;
    let kept = match sellable(record_id).await? {
        Some((record, record_type))
            if quantity >= 1 && cart_locale(&record, &record_type, &settings).await?.is_some() =>
        {
            Some(clamp(&record, u32::try_from(quantity).unwrap_or(MAX_QUANTITY)))
        }
        _ => None,
    };
    match kept {
        Some(quantity) => cart.insert(record_id, quantity),
        None => cart.remove(&record_id),
    };
    store(session, &cart);

    Ok(())
}

pub fn remove(session: &Session, record_id: i64) {
    let mut cart = stored(session);
    cart.remove(&record_id);
    store(session, &cart);
}

pub async fn lines(session: &Session) -> laravel::Result<Vec<CartLine>> {
    let cart = stored(session);
    if cart.is_empty() {
        return Ok(Vec::new());
    }
    let settings = SiteSettings::current().await?;
    let mut lines = Vec::new();
    let mut kept = BTreeMap::new();

    for (record_id, quantity) in &cart {
        let Some((record, record_type)) = sellable(*record_id).await? else {
            continue;
        };
        let Some(locale) = cart_locale(&record, &record_type, &settings).await? else {
            continue;
        };
        let quantity = clamp(&record, *quantity);
        let unit_amount = to_minor(&settings, &price(&record).unwrap_or_default()).await?;
        kept.insert(*record_id, quantity);
        lines.push(CartLine {
            record,
            record_type,
            locale,
            quantity,
            unit_amount,
            line_amount: unit_amount * i64::from(quantity),
        });
    }
    if kept != cart {
        store(session, &kept);
    }

    Ok(lines)
}

pub async fn count(session: &Session) -> laravel::Result<u32> {
    if stored(session).is_empty() {
        return Ok(0);
    }

    Ok(lines(session).await?.iter().map(|line| line.quantity).sum())
}
