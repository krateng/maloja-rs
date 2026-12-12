use crate::configuration::config::{MalojaConfig, get_config_file_path};
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use confique::Config;
use log::warn;
use std::fs::{OpenOptions, exists, remove_file};
use std::path::PathBuf;
use std::{env, fs};
use std::sync::Arc;
use reqwest::Client;
use tokio::sync::Mutex;
use crate::images_worker::JobQueue;
use crate::third_party::{LoadedThirdParty, ThirdPartyRateLimiter};

#[derive(Clone)]
pub struct AppState {
    pub folders: ApplicationFolders,
    pub config: Arc<MalojaConfig>,
    //pub db_connection: DatabaseConnection,
    pub db: MalojaDB,
    //pub third_party: Vec<Arc<dyn LoadedThirdParty>>,
    pub client: Client,
    pub queue: Option<JobQueue>,
    pub rate_limiter: Arc<ThirdPartyRateLimiter>,
}

#[derive(Clone)]
pub struct ApplicationFolders {
    pub data: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
}

impl ApplicationFolders {
    pub fn get_subfolders(&self) -> ApplicationSubfolders {
        ApplicationSubfolders {
            local_images: self.data.join("images/local"),
            cached_images: self.data.join("images/cached"),
        }
    }
}

pub struct ApplicationSubfolders {
    pub local_images: PathBuf,
    pub cached_images: PathBuf,
}

async fn ensure_folder(folder: &PathBuf, write: bool) -> Result<(), MalojaError> {
    fs::create_dir_all(folder)?;
    if write {
        let test_file = folder.join(".write_test");
        OpenOptions::new().write(true).create(true).truncate(true).open(&test_file).map_err(
            |e| MalojaError::FilesystemError { message: e.to_string(), path: Some(folder.clone()) },
        )?;
        remove_file(&test_file)?;
    }
    Ok(())
}

impl AppState {
    pub async fn new(custom_folders: Option<ApplicationFolders>) -> Result<Self, MalojaError> {
        let af = custom_folders.unwrap_or(ApplicationFolders {
            // we set the defaults to posix standards, even though maloja is container-oriented first
            // the Containerfile overwrites these
            data: PathBuf::from(
                env::var("MALOJA_DATA_PATH").unwrap_or(String::from("/var/lib/maloja")),
            ),
            config: PathBuf::from(
                env::var("MALOJA_CONFIG_PATH").unwrap_or(String::from("/etc/maloja")),
            ),
            logs: PathBuf::from(
                env::var("MALOJA_LOG_PATH").unwrap_or(String::from("/var/log/maloja")),
            ),
        });

        ensure_folder(&af.data, true).await?;
        ensure_folder(&af.logs, true).await?;
        ensure_folder(&af.config, false).await?;

        let subfolders = &af.get_subfolders();
        ensure_folder(&subfolders.local_images, true).await?;
        ensure_folder(&subfolders.cached_images, true).await?;

        if exists(af.data.join("malojadb.sqlite"))? {
            return Err(MalojaError::FilesystemError {
                message: "Old Maloja installation found. Please use a clean directory and import your data manually.".to_string(),
                path: None,
            });
        }

        let mc = MalojaConfig::from_file(get_config_file_path(&af)).unwrap_or_else(|_| {
            // we just load the default values
            warn!("Configuration file loading failed");
            MalojaConfig::builder().load().unwrap()
        });
        let db = MalojaDB::new(&af).await?;
        let client = Client::builder()
            .user_agent(crate::third_party::USER_AGENT)
            .build().expect("What");
        Ok(AppState {
            folders: af,
            config: Arc::new(mc),
            db,
            client,
            queue: None,
            rate_limiter: Arc::new(ThirdPartyRateLimiter::new())
        })
    }
}
