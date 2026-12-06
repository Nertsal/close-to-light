#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(target_arch = "wasm32")]
mod web;

use super::*;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum LocalLevelId {
    Hash(String),
    Id(Id),
}

impl LocalLevelId {
    pub fn new(id: Id, hash: &str) -> Self {
        if id == 0 {
            Self::Hash(hash.into())
        } else {
            Self::Id(id)
        }
    }

    pub fn from_info(info: &LevelInfo) -> Self {
        Self::new(info.id, &info.hash)
    }

    pub fn convert_from_str(s: &str) -> Self {
        match s.parse::<u32>() {
            Ok(id) => Self::Id(id),
            Err(_) => Self::Hash(s.into()),
        }
    }
}

impl Display for LocalLevelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LocalLevelId::Hash(hash) => write!(f, "{}", hash),
            LocalLevelId::Id(id) => write!(f, "{}", id),
        }
    }
}

pub struct Controller {
    #[cfg(target_arch = "wasm32")]
    rexie: rexie::Rexie,
    geng: Geng,
}

impl Controller {
    pub async fn new(geng: &Geng) -> Result<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            let rexie = match web::build_database().await {
                Ok(rexie) => rexie,
                Err(err) => {
                    log::error!("failed to init web file system: {:?}", err);
                    anyhow::bail!("check logs");
                }
            };
            log::info!("Connected to browser indexed db");
            Ok(Self {
                rexie,
                geng: geng.clone(),
            })
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::init()?;
            Ok(Self { geng: geng.clone() })
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn init() -> Result<()> {
        let base_path = base_path();

        std::fs::create_dir_all(&base_path)?;
        std::fs::create_dir_all(base_path.join("levels"))?;

        Ok(())
    }

    pub async fn load_groups_all(&self) -> Result<Vec<LocalGroup>> {
        log::debug!("Loading all local groups");

        #[cfg(target_arch = "wasm32")]
        let groups: Result<Vec<LocalGroup>> = {
            match web::load_groups_all(&self.geng, &self.rexie).await {
                Ok(items) => Ok(items),
                Err(err) => {
                    log::error!("failed to load groups from web file system: {:?}", err);
                    anyhow::bail!("check logs");
                }
            }
        };

        #[cfg(not(target_arch = "wasm32"))]
        let groups = { native::load_groups_all(&self.geng).await };

        let mut groups = groups?;
        if let Ok(assets) = load_groups_all_assets(&self.geng).await {
            // If a group is already loaded from local storage
            // ignore its presence in assets
            let ids: Vec<_> = groups
                .iter()
                .map(|group| group.meta.id)
                .filter(|id| *id != 0)
                .collect();
            groups.extend(
                assets
                    .into_iter()
                    .filter(|group| !ids.contains(&group.meta.id)),
            );
        }
        Ok(groups)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn load_group(&self, path: PathBuf) -> Result<LocalGroup> {
        native::load_group_from(&self.geng, path).await
    }

    /// Saves group in the local filesystem.
    /// If `save_music` is false, skips writing music to the filesystem.
    pub async fn save_group(&self, group: &CachedGroup, save_music: bool) -> Result<()> {
        log::debug!("Saving group: {}", group.local.meta.id);
        #[cfg(target_arch = "wasm32")]
        {
            let id = group.local.meta.id.to_string();
            let id = group
                .local
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&id);
            let music = group.local.music.as_ref().map(|music| &*music.bytes);
            // TODO: save_music
            if let Err(err) = web::save_group(&self.rexie, group, music, id).await {
                log::error!("failed to save group into web file system: {:?}", err);
                anyhow::bail!("check logs");
            }
            if save_music {
                log::warn!("saving music on web is not supported yet");
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::save_group(group, save_music)?;
        }
        log::info!("Saved level group successfully at {:?}", group.local.path);
        Ok(())
    }

    pub async fn copy_music_from(
        &self,
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
    ) -> Result<()> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = source;
            let _ = destination;
            Ok(())
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::copy(source, destination)?;
            Ok(())
        }
    }

    pub async fn remove_group(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        log::debug!("Deleting a group: {path:?}");
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(id) = path.file_name().and_then(|name| name.to_str()) {
                if let Err(err) = web::remove_group(&self.rexie, id).await {
                    log::error!("failed to remove group from the web file system: {:?}", err);
                    anyhow::bail!("check logs");
                }
            }
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if path.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
            Ok(())
        }
    }

    pub async fn load_local_highscores(&self) -> Result<HashMap<LocalLevelId, SavedScore>> {
        #[cfg(target_arch = "wasm32")]
        {
            match web::load_local_highscores(&self.rexie).await {
                Ok(res) => Ok(res),
                Err(err) => {
                    log::error!(
                        "failed to load local highscores from the web file system: {:?}",
                        err
                    );
                    anyhow::bail!("check logs");
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::load_local_highscores()
        }
    }

    pub async fn load_local_scores(&self, level_id: &LocalLevelId) -> Result<Vec<SavedScore>> {
        #[cfg(target_arch = "wasm32")]
        {
            match web::load_local_scores(&self.rexie, level_id).await {
                Ok(res) => Ok(res),
                Err(err) => {
                    log::error!(
                        "failed to load local scores from the web file system: {:?}",
                        err
                    );
                    anyhow::bail!("check logs");
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::load_local_scores(level_id)
        }
    }

    pub async fn save_local_scores(
        &self,
        level_id: &LocalLevelId,
        scores: &[SavedScore],
    ) -> Result<()> {
        #[cfg(target_arch = "wasm32")]
        {
            if let Err(err) = web::save_local_scores(&self.rexie, level_id, scores).await {
                log::error!(
                    "failed to save local scores to the web file system: {:?}",
                    err
                );
                anyhow::bail!("check logs");
            }
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            native::save_local_scores(level_id, scores)
        }
    }
}

/// Path to the directory that hold locally saved levels and music.
pub fn base_path() -> PathBuf {
    #[cfg(target_arch = "wasm32")]
    {
        "close-to-light".into()
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let exe = std::env::current_exe().expect("Failed to find current exe");
        let app_name = exe.file_stem().unwrap();
        if let Some(dirs) =
            directories::ProjectDirs::from("", "", app_name.to_str().expect("Exe name is invalid"))
        {
            return dirs.data_dir().to_path_buf();
        }
        if let Some(dir) = exe.parent() {
            return dir.to_path_buf();
        }
        std::env::current_dir().unwrap()
    }
}

pub fn all_groups_path() -> PathBuf {
    base_path().join("levels")
}

pub fn generate_group_path(group: Id, name: Option<&str>) -> PathBuf {
    let base_path = all_groups_path();
    if let Some(name) = name {
        // use the name (find unoccupied version)
        let mut path = base_path.join(format!("{name}.ctz"));
        let mut i = 0;
        while path.exists() {
            i += 1;
            path = base_path.join(format!("{name} ({i}).ctz"));
        }
        path
    } else if group == 0 {
        // Generate a random string until it is available
        let mut rng = rand::thread_rng();
        loop {
            let name: String = (0..5).map(|_| rng.gen_range('a'..='z')).collect();
            let path = base_path.join(format!("{name}.ctz"));
            // TODO: validate on web
            if !path.exists() {
                return path;
            }
        }
    } else {
        base_path.join(format!("{group}.ctz"))
    }
}

pub fn decode_group(level_bytes: &[u8], meta: &str) -> Result<(LevelSet, LevelSetInfo)> {
    let versioned: (
        Result<ctl_core::legacy::VersionedLevelSet>,
        Result<ctl_core::legacy::VersionedLevelSetInfo>,
    ) = (
        cbor4ii::serde::from_slice(level_bytes).with_context(|| "when parsing levels data"),
        toml::from_str(meta).with_context(|| "when parsing meta file"),
    );
    match versioned {
        (Ok(set), Ok(info)) => {
            let group = ctl_core::legacy::migrate(set, info)?;
            Ok(group)
        }
        (Ok(_), Err(err)) | (Err(err), _) => {
            // Try legacy versions, for backwards compatibility
            // v1
            match bincode::deserialize::<ctl_core::legacy::v1::LevelSet>(level_bytes)
                .with_context(|| "when parsing levels data")
            {
                Ok(value) => {
                    let beat_time = r32(60.0) / r32(150.0);
                    let (set, info) = ctl_core::legacy::v1::migrate(beat_time, value);
                    log::info!("Migrating level {:?} from v1", info.id);
                    return Ok((set, info));
                }
                Err(err) => log::error!("v1 parse failed: {err:?}"),
            }

            Err(err)
        }
    }
}

async fn load_groups_all_assets(geng: &Geng) -> Result<Vec<LocalGroup>> {
    log::debug!("Loading groups from assets");
    let groups_path = run_dir().join("assets").join("levels");

    let list: Vec<String> = file::load_detect(groups_path.join("_list.ron")).await?;
    let paths: Vec<_> = list
        .into_iter()
        .map(|entry| groups_path.join(entry))
        .collect();

    let load_group = |path: PathBuf| async move {
        let context = format!("when loading: {path:?}");

        let result = async move {
            let bytes = file::load_bytes(&path.join("levels.cbor")).await?;
            let meta_str = file::load_string(&path.join("meta.toml")).await?;
            let (group, meta) = decode_group(&bytes, &meta_str)?;

            let music_bytes = file::load_bytes(&path.join("music.mp3")).await;
            let music = match music_bytes {
                Ok(bytes) => {
                    let music: geng::Sound = geng.audio().decode(bytes.clone()).await?;
                    Some((music, bytes))
                }
                Err(_) => None,
            };

            let music_meta = meta.music.clone();
            let music = music
                .map(|(music, bytes)| Rc::new(LocalMusic::new(music_meta, music, bytes.into())));

            let local = LocalGroup {
                path,
                loaded_from_assets: true,
                meta,
                music,
                data: group,
            };

            anyhow::Ok(local)
        };

        result.await.context(context)
    };

    let group_loaders = paths.into_iter().map(load_group);
    let groups = future::join_all(group_loaders).await;

    let mut res = Vec::new();
    for group in groups {
        match group {
            Ok(local) => {
                log::debug!("Loaded group from {:?}", local.path);
                res.push(local);
            }
            Err(err) => {
                log::error!("failed to load group: {err:?}");
            }
        }
    }

    Ok(res)
}
