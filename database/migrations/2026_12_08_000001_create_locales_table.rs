use laravel::db::{self, AnyTransaction, values};

const RTL_SCRIPTS: [&str; 5] = ["Arab", "Hebr", "Mong", "Tfng", "Thaa"];

const LOCALES: [(&str, &str, &str, &str, &str); 62] = [
    ("en", "English", "Latn", "English", "en-US"),
    ("zh", "Chinese (Simplified)", "Hans", "简体中文", "zh-CN"),
    ("hi", "Hindi", "Deva", "हिन्दी", "hi-IN"),
    ("es", "Spanish", "Latn", "Español", "es-ES"),
    ("fr", "French", "Latn", "Français", "fr-FR"),
    ("ar", "Arabic", "Arab", "العربية", "ar-SA"),
    ("bn", "Bengali", "Beng", "বাংলা", "bn-BD"),
    ("pt", "Portuguese", "Latn", "Português", "pt-PT"),
    ("ru", "Russian", "Cyrl", "Русский", "ru-RU"),
    ("ur", "Urdu", "Arab", "اردو", "ur-PK"),
    ("id", "Indonesian", "Latn", "Bahasa Indonesia", "id-ID"),
    ("de", "German", "Latn", "Deutsch", "de-DE"),
    ("ja", "Japanese", "Jpan", "日本語", "ja-JP"),
    ("sw", "Swahili", "Latn", "Kiswahili", "sw-KE"),
    ("mr", "Marathi", "Deva", "मराठी", "mr-IN"),
    ("te", "Telugu", "Telu", "తెలుగు", "te-IN"),
    ("tr", "Turkish", "Latn", "Türkçe", "tr-TR"),
    ("ko", "Korean", "Hang", "한국어", "ko-KR"),
    ("ta", "Tamil", "Taml", "தமிழ்", "ta-IN"),
    ("fr-CA", "French (Canadian)", "Latn", "Français canadien", "fr-CA"),
    ("vi", "Vietnamese", "Latn", "Tiếng Việt", "vi-VN"),
    ("it", "Italian", "Latn", "Italiano", "it-IT"),
    ("th", "Thai", "Thai", "ไทย", "th-TH"),
    ("gu", "Gujarati", "Gujr", "ગુજરાતી", "gu-IN"),
    ("kn", "Kannada", "Knda", "ಕನ್ನಡ", "kn-IN"),
    ("fa", "Persian", "Arab", "فارسی", "fa-IR"),
    ("pl", "Polish", "Latn", "Polski", "pl-PL"),
    ("uk", "Ukrainian", "Cyrl", "Українська", "uk-UA"),
    ("ml", "Malayalam", "Mlym", "മലയാളം", "ml-IN"),
    ("or", "Oriya", "Orya", "ଓଡ଼ିଆ", "or-IN"),
    ("my", "Burmese", "Mymr", "မြန်မာဘာသာ", "my-MM"),
    ("pa", "Punjabi (Gurmukhi)", "Guru", "ਪੰਜਾਬੀ", "pa-IN"),
    ("jv", "Javanese (Latin)", "Latn", "Basa Jawa", "jv-ID"),
    ("ro", "Romanian", "Latn", "Română", "ro-RO"),
    ("ms", "Malay", "Latn", "Bahasa Melayu", "ms-MY"),
    ("az", "Azerbaijani (Latin)", "Latn", "Azərbaycanca", "az-AZ"),
    ("ne", "Nepali", "Deva", "नेपाली", "ne-NP"),
    ("si", "Sinhala", "Sinh", "සිංහල", "si-LK"),
    ("km", "Khmer", "Khmr", "ភាសាខ្មែរ", "km-KH"),
    ("tk", "Turkmen", "Cyrl", "Түркменче", "tk-TM"),
    ("hu", "Hungarian", "Latn", "Magyar", "hu-HU"),
    ("nl", "Dutch", "Latn", "Nederlands", "nl-NL"),
    ("he", "Hebrew", "Hebr", "עברית", "he-IL"),
    ("el", "Greek", "Grek", "Ελληνικά", "el-GR"),
    ("be", "Belarusian", "Cyrl", "Беларуская", "be-BY"),
    ("cs", "Czech", "Latn", "Čeština", "cs-CZ"),
    ("sv", "Swedish", "Latn", "Svenska", "sv-SE"),
    ("bg", "Bulgarian", "Cyrl", "Български", "bg-BG"),
    ("hr", "Croatian", "Latn", "Hrvatski", "hr-HR"),
    ("sk", "Slovak", "Latn", "Slovenčina", "sk-SK"),
    ("da", "Danish", "Latn", "Dansk", "da-DK"),
    ("fi", "Finnish", "Latn", "Suomi", "fi-FI"),
    ("no", "Norwegian", "Latn", "Norsk", "no-NO"),
    ("mk", "Macedonian", "Cyrl", "Македонски", "mk-MK"),
    ("sl", "Slovene", "Latn", "Slovenščina", "sl-SI"),
    ("et", "Estonian", "Latn", "Eesti", "et-EE"),
    ("lv", "Latvian", "Latn", "Latviešu", "lv-LV"),
    ("lt", "Lithuanian", "Latn", "Lietuvių", "lt-LT"),
    ("ca", "Catalan", "Latn", "Català", "ca-ES"),
    ("eu", "Basque", "Latn", "Euskara", "eu-ES"),
    ("gl", "Galician", "Latn", "Galego", "gl-ES"),
    ("cy", "Welsh", "Latn", "Cymraeg", "cy-GB"),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("locales", |table| {
            table.id();
            table.string("code").unique();
            table.string("name");
            table.string("endonym").nullable();
            table.string("script").nullable();
            table.string("regional").nullable();
            table.boolean("rtl").default(false);
            table.boolean("active").default(false);
            table.boolean("published").default(false);
            table.timestamps();
        })
        .await?;

    let default_locale = std::env::var("APP_LOCALE").unwrap_or_else(|_| "en".to_string());
    let active = if LOCALES.iter().any(|locale| locale.0 == default_locale) { default_locale } else { "en".to_string() };
    let now = laravel::now();

    let rows: Vec<_> = LOCALES
        .iter()
        .map(|(code, name, script, endonym, regional)| {
            values! {
                code: code,
                name: name,
                endonym: endonym,
                script: script,
                regional: regional,
                rtl: RTL_SCRIPTS.contains(script),
                active: *code == active,
                published: true,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("locales").insert(rows).await?;

    Ok(())
}
