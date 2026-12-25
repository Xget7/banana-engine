use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rook_platform::files::Lock;
use serde_json::{Number, Value as Json, json};

use super::data_stores::{
    DataStoreStore, StoreKind, Version, empty_metadata, forget_version, record_version,
};

const FORMAT: u64 = 1;
const EXTENSION: &str = "jsonl";

#[derive(Debug)]
pub(super) struct Folder {
    dir: PathBuf,
    _lock: Box<dyn Lock>,
}

#[derive(Debug, Default)]
pub(super) struct Kept {
    pub(super) stores: Vec<DataStoreStore>,
    pub(super) last_version: u64,
    pub(super) last_timestamp_ms: i64,
    pub(super) cut_short: Vec<PathBuf>,
}

impl Folder {
    pub(super) fn open(dir: &Path) -> io::Result<(Rc<Self>, Kept)> {
        let files = &rook_platform::get().files;
        files.create_dir_all(dir)?;
        let Some(lock) = files.lock(&dir.join("in-use.lock"))? else {
            return Err(io::Error::new(
                io::ErrorKind::ResourceBusy,
                "another server is using this folder",
            ));
        };
        let folder = Rc::new(Self {
            dir: dir.to_owned(),
            _lock: lock,
        });
        let mut paths: Vec<PathBuf> = files
            .list(dir)?
            .into_iter()
            .filter(|e| e.is_file && e.path.extension().is_some_and(|e| e == EXTENSION))
            .map(|e| e.path)
            .collect();
        paths.sort();
        let mut kept = Kept::default();
        for path in paths {
            folder.load(&path, &mut kept).map_err(|e| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                io::Error::new(e.kind(), format!("{name}: {e}"))
            })?;
        }
        Ok((folder, kept))
    }

    pub(super) fn file(self: &Rc<Self>, kind: StoreKind, name: &str) -> StoreFile {
        let hash = blake3::hash(name.as_bytes()).to_hex();
        let path = (self.dir).join(format!("{}-{}.{EXTENSION}", kind_name(kind), &hash[..32]));
        StoreFile {
            folder: self.clone(),
            path,
            log: None,
        }
    }

    fn load(self: &Rc<Self>, path: &Path, kept: &mut Kept) -> io::Result<()> {
        let bytes = rook_platform::get().files.read(path)?;
        let (whole, cut) = match bytes.iter().rposition(|&b| b == b'\n') {
            Some(end) => (&bytes[..end], end + 1 < bytes.len()),
            None => return Err(damaged(1, "no complete record")),
        };
        if cut {
            kept.cut_short.push(path.to_owned());
        }
        let mut lines = whole.split(|&b| b == b'\n').enumerate().map(|(i, line)| {
            serde_json::from_slice::<Json>(line)
                .map(|record| (i + 1, record))
                .map_err(|_| damaged(i + 1, "not a record"))
        });
        let (_, header) = lines.next().expect("split gives at least one line")?;
        if header.get("format").and_then(Json::as_u64) != Some(FORMAT) {
            return Err(damaged(1, "not a data store of a format this build reads"));
        }
        let kind = text(&header, "kind").and_then(kind_from_name);
        let (Some(kind), Some(name)) = (kind, text(&header, "name")) else {
            return Err(damaged(1, "no store name"));
        };
        let mut store = DataStoreStore::new(kind, name.to_owned());
        for line in lines {
            let (number, record) = line?;
            replay(&mut store, &record, kept)
                .ok_or_else(|| damaged(number, "not a data store record"))?;
        }
        if let Some(created) = integer(&header, "created") {
            store.created_at_ms = Some(created);
        }
        if let Some(updated) = integer(&header, "updated") {
            store.updated_at_ms = store.updated_at_ms.max(updated);
        }
        store.file = Some(self.file(kind, name));
        kept.stores.push(store);
        Ok(())
    }
}

fn damaged(line: usize, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("line {line} is damaged: {why}"),
    )
}

fn text<'a>(record: &'a Json, name: &str) -> Option<&'a str> {
    record.get(name)?.as_str()
}

fn integer(record: &Json, name: &str) -> Option<i64> {
    record.get(name)?.as_i64()
}

fn kind_name(kind: StoreKind) -> &'static str {
    match kind {
        StoreKind::Data => "data",
        StoreKind::Ordered => "ordered",
        StoreKind::Global => "global",
    }
}

fn kind_from_name(name: &str) -> Option<StoreKind> {
    [StoreKind::Data, StoreKind::Ordered, StoreKind::Global]
        .into_iter()
        .find(|&kind| kind_name(kind) == name)
}

fn replay(store: &mut DataStoreStore, record: &Json, kept: &mut Kept) -> Option<()> {
    let key = text(record, "key")?;
    if let Some(version) = record.get("remove") {
        forget_version(store, key, version.as_str()?);
        return Some(());
    }
    let id = text(record, "version")?;
    let at = integer(record, "at")?;
    let deleted = record.get("deleted") == Some(&Json::Bool(true));
    let mut value = record.get("value").cloned();
    if let Some(exact) = record.get("exact") {
        let mut exact = exact.as_array()?.iter();
        restore(value.as_mut()?, &mut exact)?;
    }
    let users = record.get("users").map_or(Some(Vec::new()), |users| {
        users.as_array()?.iter().map(Json::as_i64).collect()
    })?;
    let version = Version {
        id: id.to_owned(),
        created_at_ms: at,
        value: if deleted { Json::Null } else { value? },
        user_ids: users,
        metadata: (record.get("metadata").cloned()).unwrap_or_else(empty_metadata),
        is_deleted: deleted,
    };
    record_version(store, key, version);
    if let Some(replaced) = text(record, "replaces") {
        forget_version(store, key, replaced);
    }
    if let Some(created) = integer(record, "created")
        && let Some(history) = store.keys.get_mut(key)
    {
        history.created_at_ms = created;
    }
    kept.last_version = (kept.last_version).max(u64::from_str_radix(id, 16).ok()?);
    kept.last_timestamp_ms = kept.last_timestamp_ms.max(at);
    Some(())
}

pub(super) fn version_record(key: &str, version: &Version) -> Json {
    let mut record = json!({
        "key": key,
        "version": version.id,
        "at": version.created_at_ms,
    });
    let fields = record.as_object_mut().expect("made as an object");
    if version.is_deleted {
        fields.insert("deleted".into(), Json::Bool(true));
        return record;
    }
    let mut exact = Vec::new();
    if inexact(&version.value, &mut exact) {
        fields.insert("exact".into(), Json::Array(exact));
    }
    fields.insert("value".into(), version.value.clone());
    if !version.user_ids.is_empty() {
        fields.insert("users".into(), json!(version.user_ids));
    }
    if version.metadata != empty_metadata() {
        fields.insert("metadata".into(), version.metadata.clone());
    }
    record
}

pub(super) fn removal_record(key: &str, version: &str) -> Json {
    json!({ "key": key, "remove": version })
}

fn fraction(number: &Number) -> Option<f64> {
    number.is_f64().then(|| number.as_f64()).flatten()
}

fn inexact(value: &Json, bits: &mut Vec<Json>) -> bool {
    match value {
        Json::Number(number) => {
            let Some(exact) = fraction(number) else {
                return false;
            };
            bits.push(exact.to_bits().into());
            let read = serde_json::from_str::<f64>(&number.to_string());
            read.map(f64::to_bits).ok() != Some(exact.to_bits())
        }
        Json::Array(items) => items.iter().fold(false, |any, v| inexact(v, bits) | any),
        Json::Object(map) => map.values().fold(false, |any, v| inexact(v, bits) | any),
        _ => false,
    }
}

fn restore<'a>(value: &mut Json, bits: &mut impl Iterator<Item = &'a Json>) -> Option<()> {
    match value {
        Json::Number(number) if fraction(number).is_some() => {
            *number = Number::from_f64(f64::from_bits(bits.next()?.as_u64()?))?;
        }
        Json::Array(items) => items.iter_mut().try_for_each(|v| restore(v, bits))?,
        Json::Object(map) => map.values_mut().try_for_each(|v| restore(v, bits))?,
        _ => {}
    }
    Some(())
}

pub(super) struct StoreFile {
    folder: Rc<Folder>,
    path: PathBuf,
    log: Option<Box<dyn Write + Send>>,
}

impl fmt::Debug for StoreFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoreFile")
            .field("path", &self.path)
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

impl StoreFile {
    pub(super) fn append(&mut self, store: &DataStoreStore, record: &Json) -> io::Result<()> {
        let mut log = match self.log.take() {
            Some(log) => log,
            None => self.rewrite(store)?,
        };
        log.write_all(&line(record)?)?;
        log.flush()?;
        self.log = Some(log);
        Ok(())
    }

    fn rewrite(&self, store: &DataStoreStore) -> io::Result<Box<dyn Write + Send>> {
        let files = &rook_platform::get().files;
        let fresh = self.path.with_extension("new");
        let mut log = files.create(&fresh)?;
        let header = json!({
            "format": FORMAT,
            "kind": kind_name(store.kind),
            "name": store.name,
            "created": store.created_at_ms,
            "updated": store.updated_at_ms,
        });
        log.write_all(&line(&header)?)?;
        let mut keys: Vec<_> = store.keys.iter().collect();
        keys.sort_by_key(|(key, _)| *key);
        for (key, history) in keys {
            for (i, version) in history.versions.iter().enumerate() {
                let mut record = version_record(key, version);
                if i == 0 {
                    record["created"] = history.created_at_ms.into();
                }
                log.write_all(&line(&record)?)?;
            }
        }
        log.flush()?;
        files.rename(&fresh, &self.path)?;
        Ok(log)
    }
}

fn line(record: &Json) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    Ok(line)
}
