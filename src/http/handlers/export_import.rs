use std::path::{Path, PathBuf};

use laravel::auth::Auth;
use laravel::http::{File, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::config::services::Transfers;
use crate::http::handlers::users::{authorize, toast};
use crate::jobs::RunSiteImport;
use crate::localization::t;
use crate::models::{Role, User};
use crate::services::media_store::{MediaKind, upload_cap_kilobytes};
use crate::services::{site_exporter, site_importer, transfers};

const STAGED_BUNDLE: &str = "transfer.staged";
const INSPECTION: &str = "transfer.inspection";

#[laravel::query]
pub struct ExportOptions {
    #[serde(default)]
    secrets: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct BundleCheck {
    bundle: Option<UploadedFile>,
    #[validate(max_length(1024))]
    server_path: Option<String>,
}

pub fn transfer_root() -> PathBuf {
    let base = &laravel::config().app.base_path;

    laravel::config()
        .section::<Transfers>()
        .path
        .clone()
        .filter(|path| !path.is_empty())
        .map_or_else(
            || laravel::config().app.storage_path("app/transfers"),
            |path| base.join(path),
        )
}

pub async fn includes_secrets(user: &User) -> laravel::Result<bool> {
    let Some(role_id) = user.role_id else {
        return Ok(false);
    };

    Ok(Role::find(role_id).await?.is_some_and(|role| role.bypass))
}

pub async fn show(auth: Auth<User>, session: Session) -> laravel::Result<Page> {
    let viewer = authorize(&auth, "settings.view").await?;
    let staged = session
        .get::<String>(STAGED_BUNDLE)
        .filter(|path| Path::new(path).is_file());

    Ok(inertia::render(
        "Settings/ExportImport",
        props! {
            can_edit => viewer.may("settings.edit").await?,
            may_include_secrets => includes_secrets(&viewer).await?,
            max_upload_megabytes => upload_cap_kilobytes(&[MediaKind::Video]) / 1024,
            transfer => serde_json::to_value(transfers::state().await)?,
            inspection => if staged.is_some() { session.get::<Value>(INSPECTION) } else { None },
        },
    ))
}

pub async fn download(auth: Auth<User>, Query(options): Query<ExportOptions>) -> laravel::Result<File> {
    let user = authorize(&auth, "settings.edit").await?;
    let with_secrets = options.secrets && includes_secrets(&user).await?;
    let name = site_exporter::bundle_name(None).await?;
    let path = transfer_root().join(format!("export-{}.zip", laravel::str::random(16)));

    site_exporter::export(&path, with_secrets).await?;

    Ok(File::download(path)
        .name(name)
        .content_type("application/zip")
        .delete_after_send())
}

pub async fn inspect(auth: Auth<User>, session: Session, form: ValidRequest<BundleCheck>) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;

    if transfers::importing().await {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("An import is already running.").await, "warning", None),
        ));
    }

    let source = match (
        &form.bundle,
        form.server_path.as_deref().map(str::trim).unwrap_or_default(),
    ) {
        (Some(bundle), _) => {
            let extension = bundle.client_extension().unwrap_or_default().to_lowercase();
            if extension != "zip" {
                invalid!(bundle => t("Choose a .zip bundle.").await);
            }
            if bundle.size() > upload_cap_kilobytes(&[MediaKind::Video]) * 1024 {
                invalid!(bundle => t("The bundle is larger than this server accepts. Copy it onto the server and give its path instead.").await);
            }
            bundle.path().to_owned()
        }
        (None, "") => {
            invalid!(bundle => t("Upload a bundle or give a path to one on the server.").await);
        }
        (None, given) => {
            let path = if given.starts_with('/') {
                PathBuf::from(given)
            } else {
                laravel::config().app.base_path.join(given)
            };
            if !path.is_file() {
                invalid!(server_path => t("No bundle found at that path.").await);
            }
            path
        }
    };

    discard_staged(&session);
    let staged = stage(&source).await?;

    let inspection = match site_importer::inspect(&staged, !includes_secrets(&user).await?).await {
        Ok(report) => json!({
            "problems": report.problems,
            "accounts": report.accounts,
            "tables": report.tables.iter().filter(|(_, count)| *count > 0).map(|(table, count)| json!({ "name": table.replace('_', " "), "count": count })).collect::<Vec<_>>(),
            "media": report.media.present,
            "version": report.manifest["app_version"],
            "exported_at": report.manifest["exported_at"],
        }),
        Err(error) => json!({ "problems": [error.to_string()], "tables": [], "media": 0 }),
    };

    session.put(STAGED_BUNDLE, staged.to_string_lossy());
    session.put(INSPECTION, &inspection);

    Ok(Redirect::back())
}

pub async fn start(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let user = authorize(&auth, "settings.edit").await?;

    if transfers::importing().await {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("An import is already running.").await, "warning", None),
        ));
    }

    let ready = session
        .get::<Value>(INSPECTION)
        .is_some_and(|inspection| inspection["problems"].as_array().is_some_and(Vec::is_empty));
    let Some(staged) = session
        .get::<String>(STAGED_BUNDLE)
        .filter(|path| ready && Path::new(path).is_file())
    else {
        return Ok(Redirect::back().with(
            "toast",
            toast(t("Check the bundle again before importing it.").await, "warning", None),
        ));
    };

    session.forget(STAGED_BUNDLE);
    session.forget(INSPECTION);

    let bundle = Path::new(&staged)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    transfers::mark_pending(&bundle).await?;

    RunSiteImport {
        path: staged,
        owner_id: Some(user.id),
        delete_bundle: true,
    }
    .dispatch()
    .await?;

    Ok(Redirect::back())
}

pub async fn forget_inspection(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    discard_staged(&session);

    Ok(Redirect::back())
}

pub async fn dismiss(auth: Auth<User>) -> laravel::Result<Redirect> {
    authorize(&auth, "settings.edit").await?;
    transfers::clear_state().await?;

    Ok(Redirect::back())
}

fn discard_staged(session: &Session) {
    if let Some(previous) = session.get::<String>(STAGED_BUNDLE) {
        std::fs::remove_file(previous).ok();
    }
    session.forget(STAGED_BUNDLE);
    session.forget(INSPECTION);
}

async fn stage(source: &Path) -> laravel::Result<PathBuf> {
    let root = transfer_root();
    tokio::fs::create_dir_all(&root).await?;

    let stamp = laravel::now().strftime("%Y-%m-%d-%H%M%S");
    let staged = root.join(format!("import-{stamp}-{}.zip", laravel::str::random(6).to_lowercase()));
    tokio::fs::copy(source, &staged).await?;

    Ok(staged)
}
