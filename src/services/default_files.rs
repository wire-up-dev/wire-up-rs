macro_rules! embedded {
    ($($path:literal),+ $(,)?) => {
        &[$(($path, include_bytes!(concat!("../../public/", $path)).as_slice())),+]
    };
}

pub const FILES: &[(&str, &[u8])] = embedded![
    "favicon.ico",
    "images/apple-touch-icon.png",
    "images/favicon-96x96.png",
    "images/favicon.svg",
    "images/socials/facebook-outline.svg",
    "images/socials/facebook-solid.svg",
    "images/socials/github-outline.svg",
    "images/socials/github-solid.svg",
    "images/socials/instagram-outline.svg",
    "images/socials/instagram-solid.svg",
    "images/socials/linkedin-outline.svg",
    "images/socials/linkedin-solid.svg",
    "images/socials/tiktok-outline.svg",
    "images/socials/tiktok-solid.svg",
    "images/socials/x-twitter-outline.svg",
    "images/socials/x-twitter-solid.svg",
    "images/socials/youtube-outline.svg",
    "images/socials/youtube-solid.svg",
];

pub fn find(path: &str) -> Option<(&'static str, &'static [u8])> {
    let (name, bytes) = FILES.iter().find(|(name, _)| *name == path)?;
    let content_type = match name.rsplit('.').next()? {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => "image/x-icon",
    };

    Some((content_type, *bytes))
}
