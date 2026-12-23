//! Native settings own a separate file. Legacy files are read-only.
mod backgrounds;
mod migration;
pub use backgrounds::{BACKGROUND_DIRECTORY, OWNED_BACKGROUND_PREFIX};
pub mod schema;
#[cfg(test)]
mod tests;

pub use schema::Settings;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

const LEGACY: &str = "settings.json";
const BACKUP: &str = "settings.before-gpui.json";
const LIVE: &str = "settings-gpui.json";
const GOOD: &str = "settings-gpui.last-good.json";
const DELAY: Duration = Duration::from_millis(500);

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid settings")
}
fn decode(bytes: &[u8]) -> io::Result<Value> {
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
fn native(bytes: &[u8]) -> io::Result<Settings> {
    let mut data = decode(bytes)?;
    let version = data
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    if version != 1 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Unsupported GPUI profile version",
        ));
    }
    Settings::checked(data["profile"].take())
}
fn replace(root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(root)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(root.join(name)).map_err(|error| error.error)?;
    Ok(())
}
fn save(root: &Path, settings: &Settings) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(&json!({"schemaVersion":1,"profile":settings.value()}))?;
    replace(root, LIVE, &bytes)?;
    replace(root, GOOD, &bytes)
}
fn read(root: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
    match fs::read(root.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
fn load(root: &Path) -> io::Result<Settings> {
    if let Some(bytes) = read(root, LIVE)? {
        let settings = native(&bytes)?;
        if read(root, GOOD)?.as_deref() != Some(&bytes) {
            replace(root, GOOD, &bytes)?;
        }
        return Ok(settings);
    }
    if root.join(GOOD).try_exists()? {
        return Err(invalid());
    }
    let Some(bytes) = read(root, LEGACY)? else {
        return Ok(Settings::initial());
    };
    let settings = migration::import(&bytes)?;
    if !root.join(BACKUP).try_exists()? {
        replace(root, BACKUP, &bytes)?;
    }
    if fs::read(root.join(BACKUP))? != bytes {
        return Err(io::Error::other("Tauri backup differs from source"));
    }
    save(root, &settings)?;
    Ok(settings)
}

enum Command {
    Changed,
    Flush(mpsc::Sender<io::Result<()>>),
}
type Pending = std::sync::Arc<std::sync::Mutex<PendingProfile>>;

#[derive(Default)]
struct PendingProfile {
    settings: Option<Settings>,
    unused_images: std::collections::BTreeSet<String>,
}

// Only the latest complete snapshot is retained. A failed save stays pending
// for an explicit flush, shutdown or the next change.
fn writer(root: PathBuf, pending: Pending, receiver: mpsc::Receiver<Command>) -> io::Result<()> {
    let mut latest = None;
    let mut unused_images = std::collections::BTreeSet::new();
    let mut flush = || {
        {
            let mut pending = mt_model::utils::lock_or_recover(&pending);
            if let Some(settings) = pending.settings.take() {
                latest = Some(settings);
            }
            unused_images.append(&mut pending.unused_images);
        }
        if let Some(settings) = &latest {
            save(&root, settings)?;
            let mut retained = backgrounds::owned_names(settings);
            let pending = mt_model::utils::lock_or_recover(&pending);
            if let Some(newer) = &pending.settings {
                retained.extend(backgrounds::owned_names(newer));
            }
            backgrounds::prune(
                &root,
                std::mem::take(&mut unused_images)
                    .into_iter()
                    .filter(|name| !retained.contains(name)),
            );
            latest = None;
        }
        Ok(())
    };
    let mut waiting = false;
    loop {
        let command = if waiting {
            receiver.recv_timeout(DELAY)
        } else {
            receiver
                .recv()
                .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
        };
        match command {
            Ok(Command::Changed) => {
                waiting = true;
                continue;
            }
            Ok(Command::Flush(reply)) => {
                let _ = reply.send(flush());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Err(error) = flush() {
                    eprintln!("Profile save failed: {error}");
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return flush(),
        }
        waiting = false;
    }
}

/// Holds the file lock through the final flush. An unreadable profile can only
/// be recovered explicitly. Consult settings() before enabling edit commands.
pub struct Profile {
    root: PathBuf,
    _lock: fs::File,
    current: io::Result<Settings>,
    pending: Pending,
    worker: Option<(mpsc::Sender<Command>, thread::JoinHandle<io::Result<()>>)>,
}

impl Profile {
    pub fn open(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join("settings-gpui.lock"))?;
        lock.try_lock()?;
        let current = load(root);
        let pending = Pending::default();
        let (sender, receiver) = mpsc::channel();
        let directory = root.to_owned();
        let changes = pending.clone();
        let worker = thread::Builder::new()
            .name("profile".into())
            .spawn(move || writer(directory, changes, receiver))?;
        Ok(Self {
            root: root.to_owned(),
            _lock: lock,
            current,
            pending,
            worker: Some((sender, worker)),
        })
    }
    pub fn settings(&self) -> Result<&Settings, &io::Error> {
        self.current.as_ref()
    }
    pub fn update(&mut self, settings: Settings) -> io::Result<()> {
        let current = self
            .current
            .as_ref()
            .map_err(|_| io::Error::other("Profile locked"))?;
        let previous_names = backgrounds::owned_names(current);
        let next_names = backgrounds::owned_names(&settings);
        {
            let mut pending = mt_model::utils::lock_or_recover(&self.pending);
            pending
                .unused_images
                .extend(previous_names.difference(&next_names).cloned());
            pending.settings = Some(settings.clone());
        }
        self.current = Ok(settings);
        self.send(Command::Changed)
    }
    fn send(&self, command: Command) -> io::Result<()> {
        self.worker
            .as_ref()
            .ok_or_else(invalid)?
            .0
            .send(command)
            .map_err(io::Error::other)
    }
    pub fn flush(&self) -> io::Result<()> {
        let (sender, receiver) = mpsc::channel();
        self.send(Command::Flush(sender))?;
        receiver.recv().map_err(io::Error::other)?
    }
    pub fn restore(&mut self) -> io::Result<()> {
        if !matches!(&self.current, Err(error) if error.kind() == io::ErrorKind::InvalidData) {
            return Err(invalid());
        }
        self.recover(native(&fs::read(self.root.join(GOOD))?)?)
    }
    pub fn reset(&mut self) -> io::Result<()> {
        self.recover(Settings::initial())
    }
    fn recover(&mut self, settings: Settings) -> io::Result<()> {
        self.flush()?;
        if let Some(bytes) = read(&self.root, LIVE)? {
            let mut file = tempfile::Builder::new()
                .prefix("settings-gpui-before-reset-")
                .suffix(".bak")
                .tempfile_in(&self.root)?;
            file.write_all(&bytes)?;
            file.as_file().sync_all()?;
            file.keep().map_err(|error| error.error)?;
        }
        if let Err(error) = save(&self.root, &settings) {
            self.current = Err(io::Error::new(error.kind(), error.to_string()));
            return Err(error);
        }
        self.current = Ok(settings);
        Ok(())
    }
    fn stop(&mut self) -> io::Result<()> {
        if let Some((sender, worker)) = self.worker.take() {
            drop(sender);
            worker
                .join()
                .map_err(|_| io::Error::other("Profile worker failed"))??;
        }
        Ok(())
    }
    pub fn close(mut self) -> io::Result<()> {
        self.stop()
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
