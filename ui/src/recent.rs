use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const KEPT: usize = 20;
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recent {
    pub path: PathBuf,
    pub used_at: u64,
}

pub fn existing(limit: usize) -> Vec<Recent> {
    let mut recent = read();
    recent.retain(|file| file.path.is_file());
    recent.truncate(limit);
    recent
}

pub fn remember(path: &Path) {
    let Ok(path) = std::path::absolute(path) else {
        return;
    };
    if let Err(error) = write(&with_latest(read(), path, now())) {
        eprintln!("Could not save the recent files: {error}");
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

pub fn age_text(seconds: u64) -> String {
    let (count, unit) = match seconds {
        ..MINUTE => return "just now".into(),
        MINUTE..HOUR => (seconds / MINUTE, "minute"),
        HOUR..DAY => (seconds / HOUR, "hour"),
        _ => (seconds / DAY, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

pub fn folder_text(path: &Path) -> String {
    let folder = path.parent().unwrap_or(path);
    match env::home_dir().map(|home| folder.strip_prefix(home).map(Path::to_path_buf)) {
        Some(Ok(inside)) => Path::new("~").join(inside).display().to_string(),
        _ => folder.display().to_string(),
    }
}

fn list_path() -> Option<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".local/state")))?;
    Some(state.join("gds-editor").join("recent"))
}

fn read() -> Vec<Recent> {
    list_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map_or_else(Vec::new, |text| parse(&text))
}

fn write(recent: &[Recent]) -> io::Result<()> {
    let Some(path) = list_path() else {
        return Ok(());
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, to_text(recent))
}

fn with_latest(mut recent: Vec<Recent>, path: PathBuf, used_at: u64) -> Vec<Recent> {
    recent.retain(|file| file.path != path);
    recent.insert(0, Recent { path, used_at });
    recent.truncate(KEPT);
    recent
}

fn parse(text: &str) -> Vec<Recent> {
    text.lines()
        .filter_map(|line| {
            let (used_at, path) = line.split_once('\t')?;
            Some(Recent {
                path: path.into(),
                used_at: used_at.parse().ok()?,
            })
        })
        .collect()
}

fn to_text(recent: &[Recent]) -> String {
    recent
        .iter()
        .filter_map(|file| {
            let path = file.path.to_str().filter(|path| !path.contains('\n'))?;
            Some(format!("{}\t{path}\n", file.used_at))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, used_at: u64) -> Recent {
        Recent {
            path: path.into(),
            used_at,
        }
    }

    #[test]
    fn the_list_survives_being_written_and_read() {
        let recent = [file("/a b/one.gds", 20), file("/two.gds", 10)];
        assert_eq!(parse(&to_text(&recent)), recent);
        assert_eq!(parse("damaged\nx\t/a.gds\n5\t/b.gds"), [file("/b.gds", 5)]);
    }

    #[test]
    fn opening_a_file_again_moves_it_to_the_top() {
        let recent = vec![file("/one.gds", 20), file("/two.gds", 10)];
        assert_eq!(
            with_latest(recent, "/two.gds".into(), 30),
            [file("/two.gds", 30), file("/one.gds", 20)]
        );
    }

    #[test]
    fn only_the_latest_files_are_kept() {
        let recent = (0..KEPT as u64).map(|i| file(&format!("/{i}.gds"), i));
        let recent = with_latest(recent.collect(), "/new.gds".into(), 99);
        assert_eq!(recent.len(), KEPT);
        assert_eq!(recent[0], file("/new.gds", 99));
    }

    #[test]
    fn ages_are_short() {
        assert_eq!(age_text(5), "just now");
        assert_eq!(age_text(MINUTE), "1 minute ago");
        assert_eq!(age_text(2 * HOUR + 5), "2 hours ago");
        assert_eq!(age_text(3 * DAY), "3 days ago");
    }
}
