use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use tempfile::NamedTempFile;

use super::{Error, Image, Key, Kind, Mode};

impl Key {
    pub(super) fn filename(self) -> String {
        let mode = match self.mode {
            Mode::Adult => "adult",
            Mode::General => "general",
        };
        let kind = match self.kind {
            Kind::Poster => "poster",
            Kind::Background => "background",
        };
        format!("{mode}-{kind}-{}.img", self.id)
    }

    fn managed(path: &Path) -> bool {
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".img"))
        else {
            return false;
        };
        let mut parts = name.splitn(3, '-');
        matches!(parts.next(), Some("general" | "adult"))
            && matches!(parts.next(), Some("poster" | "background"))
            && parts
                .next()
                .is_some_and(|id| id.parse::<crate::media::MediaId>().is_ok())
    }
}

type Index = BTreeMap<PathBuf, (SystemTime, u64)>;

pub(super) const FILE_LIMIT: usize = 16 * 1024 * 1024;
const FRESH: Duration = Duration::from_hours(7 * 24);

pub(super) struct Files {
    root: PathBuf,
    budget: u64,
    index: Arc<Mutex<Option<Index>>>,
}

impl Files {
    pub fn new(root: PathBuf, budget: u64) -> Self {
        Self {
            root,
            budget,
            index: Arc::default(),
        }
    }

    pub async fn read(&self, key: Key) -> Result<Option<(Image, bool)>, Error> {
        let path = self.root.join(key.filename());
        let meta = match tokio::fs::symlink_metadata(&path).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        if !meta.is_file() || meta.len() > FILE_LIMIT as u64 {
            return Ok(None);
        }

        let fresh = meta.modified()?.elapsed().is_ok_and(|age| age < FRESH);
        let bytes = match tokio::fs::read(path).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        Ok(Image::parse(bytes).map(|image| (image, fresh)))
    }

    // Only the server chooses a background. Never fetch, expose IDs or use adult artwork.
    pub(super) async fn backdrop(&self) -> Option<Image> {
        let root = self.root.clone();
        let index = self.index.clone();
        let id = tokio::task::spawn_blocking(move || {
            let mut state = index.lock().ok()?;
            if state.is_none() {
                *state = Some(scan(&root).ok()?);
            }
            state.as_ref()?.keys().find_map(|path| {
                path.file_name()?
                    .to_str()?
                    .strip_prefix("general-background-")?
                    .strip_suffix(".img")?
                    .parse::<crate::media::MediaId>()
                    .ok()
            })
        })
        .await
        .ok()??;

        let key = Key {
            id: crate::media::TitleId::Media(id),
            mode: Mode::General,
            kind: Kind::Background,
        };
        self.read(key).await.ok().flatten().map(|(image, _)| image)
    }

    pub async fn save(&self, key: Key, image: Image) -> Result<Image, Error> {
        let root = self.root.clone();
        let budget = self.budget;
        let index = self.index.clone();
        tokio::task::spawn_blocking(move || {
            fs::create_dir_all(&root)?;
            let target = root.join(key.filename());
            let mut state = index.lock().unwrap();
            if state.is_none() {
                *state = Some(scan(&root)?);
            }
            let entries = state.as_mut().unwrap();
            let size = image.bytes.len() as u64;
            if size > budget {
                return Err(Error::Unavailable);
            }
            let mut tmp = NamedTempFile::new_in(&root)?;
            tmp.write_all(&image.bytes)?;
            tmp.flush()?;

            make_room(entries, &target, budget, size)?;
            tmp.persist(&target).map_err(|e| e.error)?;
            entries.insert(target, (SystemTime::now(), size));
            Ok(image)
        })
        .await?
    }
}

fn scan(root: &Path) -> io::Result<Index> {
    let mut index = Index::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if Key::managed(&entry.path()) && entry.file_type()?.is_file() {
            let metadata = entry.metadata()?;
            index.insert(entry.path(), (metadata.modified()?, metadata.len()));
        }
    }
    Ok(index)
}

fn make_room(entries: &mut Index, target: &Path, budget: u64, incoming: u64) -> io::Result<()> {
    let mut total = incoming;
    for (path, (_, size)) in &*entries {
        if path != target {
            total = total.saturating_add(*size);
        }
    }
    while total > budget {
        let Some((path, &(_, size))) = entries
            .iter()
            .filter(|(p, _)| p.as_path() != target)
            .min_by_key(|(_, entry)| entry.0)
        else {
            break;
        };
        let path = path.clone();
        match fs::remove_file(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            other => other?,
        }
        total -= size;
        entries.remove(&path);
    }
    Ok(())
}
