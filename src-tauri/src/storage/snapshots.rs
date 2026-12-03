use super::*;

pub(super) const AUTOMATIC_INTERVAL: u64 = 15 * 60 * 1000;
const AUTOMATIC_LIMIT: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SnapshotKind {
    Manual,
    Automatic,
    BeforeRestore,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub id: Uuid,
    pub created: u64,
    pub kind: SnapshotKind,
    pub label: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct PortableSnapshot {
    pub info: SnapshotInfo,
    pub text: String,
}

impl Store {
    pub fn snapshots(&self, id: Uuid) -> io::Result<Vec<SnapshotInfo>> {
        let dir = self.document_dir(id, false);
        let _: Metadata = read_json(&dir.join("meta.json"))?;
        list(&dir)
    }

    pub fn snapshot_text(&self, id: Uuid, snapshot_id: Uuid) -> io::Result<String> {
        read_snapshot(&self.document_dir(id, false), snapshot_id)
    }

    pub fn make_snapshot(&self, id: Uuid, label: Option<String>) -> io::Result<SnapshotInfo> {
        validate_label(label.as_deref())?;
        let doc = self.read_document(id)?;
        capture(
            &self.document_dir(id, false),
            &doc.text,
            SnapshotKind::Manual,
            label,
        )
    }

    pub fn restore_snapshot(&self, id: Uuid, snapshot_id: Uuid) -> io::Result<Document> {
        let dir = self.document_dir(id, false);
        let path = dir.join("meta.json");
        let mut metadata: Metadata = read_json(&path)?;
        let body = body_path(&dir, metadata.format);
        let previous = read_text(&body)?;
        let restored = read_snapshot(&dir, snapshot_id)?;
        if restored != previous {
            capture(&dir, &previous, SnapshotKind::BeforeRestore, None)?;
            write_atomic(&body, restored.as_bytes())?;
            metadata.cursor = Cursor::default();
            metadata.checkpoint_at = now_ms();
            write_json(&path, &metadata)?;
        }
        self.read_document(id)
    }
}

pub(super) fn checkpoint_previous(dir: &Path, body: &Path, incoming: &str) -> io::Result<()> {
    let previous = read_text(body)?;
    if previous.is_empty() || previous == incoming {
        return Ok(());
    }
    let history = list(dir)?;
    if let Some(latest) = history.first() {
        if read_snapshot(dir, latest.id)? == previous {
            return Ok(());
        }
    }
    capture(dir, &previous, SnapshotKind::Automatic, None)?;
    for old in history
        .iter()
        .filter(|item| item.kind == SnapshotKind::Automatic)
        .skip(AUTOMATIC_LIMIT - 1)
    {
        let path = snapshot_dir(dir, old.id);
        fs::remove_file(path.join("info.json"))?;
        fs::remove_file(path.join("text.txt"))?;
        fs::remove_dir(path)?;
    }
    Ok(())
}

fn capture(
    dir: &Path,
    text: &str,
    kind: SnapshotKind,
    label: Option<String>,
) -> io::Result<SnapshotInfo> {
    let info = SnapshotInfo {
        id: Uuid::new_v4(),
        created: now_ms(),
        kind,
        label,
    };
    write_snapshot(dir, &info, text)?;
    Ok(info)
}

pub(super) fn write_snapshot(dir: &Path, info: &SnapshotInfo, text: &str) -> io::Result<()> {
    if info.created > 8_640_000_000_000_000 {
        return Err(invalid("The snapshot date is outside the supported range."));
    }
    validate_label(info.label.as_deref())?;
    validate_text(text)?;
    let folder = dir.join("snapshots");
    if !folder.is_dir() {
        fs::create_dir(&folder)?;
        sync_directory(dir);
    }
    let stage = tempfile::Builder::new()
        .prefix(".incoming-")
        .tempdir_in(&folder)?;
    write_atomic(&stage.path().join("text.txt"), text.as_bytes())?;
    write_json(&stage.path().join("info.json"), info)?;
    fs::rename(stage.path(), snapshot_dir(dir, info.id))?;
    sync_directory(&folder);
    Ok(())
}

pub(super) fn list(dir: &Path) -> io::Result<Vec<SnapshotInfo>> {
    let folder = dir.join("snapshots");
    let dirs = match id_dirs(&folder) {
        Ok(dirs) => dirs,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut items = Vec::with_capacity(dirs.len());
    for (id, path) in dirs {
        let mut snapshot: SnapshotInfo = match read_json(&path.join("info.json")) {
            Ok(info) => info,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        snapshot.id = id;
        items.push(snapshot);
    }
    items.sort_unstable_by(|a, b| b.created.cmp(&a.created).then(a.id.cmp(&b.id)));
    Ok(items)
}

pub(super) fn read_snapshot(dir: &Path, id: Uuid) -> io::Result<String> {
    let folder = snapshot_dir(dir, id);
    let _: SnapshotInfo = read_json(&folder.join("info.json"))?;
    read_text(&folder.join("text.txt"))
}

fn snapshot_dir(dir: &Path, id: Uuid) -> PathBuf {
    dir.join("snapshots").join(id.to_string())
}

fn validate_label(label: Option<&str>) -> io::Result<()> {
    if label.is_some_and(|name| name.chars().count() > 120 || name.chars().any(char::is_control)) {
        return Err(invalid(
            "Use a snapshot label of up to 120 characters on one line.",
        ));
    }
    Ok(())
}
