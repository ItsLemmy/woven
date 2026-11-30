use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const FROM: &str = "ilo";

const LEFT_BEHIND: [&str; 4] = [
    "SingletonLock",
    "SingletonCookie",
    "SingletonSocket",
    "lockfile",
];

pub fn source() -> Option<PathBuf> {
    if let Some(from) = std::env::var_os("BROWSER_CARRY_FROM") {
        return Some(from.into());
    }
    let named = cfg!(feature = "prod") && !cfg!(feature = "rework") && env!("APP_NAME") != FROM;
    (named && std::env::var_os("BROWSER_PROFILE_DIR").is_none())
        .then(|| crate::profile_dir_named(FROM).into())
}

pub fn due(from: &Path, to: &Path) -> bool {
    from != to && fs::symlink_metadata(to).is_err() && from.is_dir()
}

pub fn carry(from: &Path, to: &Path) -> io::Result<()> {
    let landing = landing(to)?;
    if let Some(parent) = landing.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::remove_dir_all(&landing) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let carried = copy_folder(from, &landing)
        .and_then(|()| ask_agents_again(&landing))
        .and_then(|()| fs::rename(&landing, to));
    if carried.is_err() {
        _ = fs::remove_dir_all(&landing);
    }
    carried
}

fn landing(to: &Path) -> io::Result<PathBuf> {
    let name = to.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut landing = name.to_os_string();
    landing.push(".carrying");
    Ok(to.with_file_name(landing))
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, name) = (entry.file_type()?, entry.file_name());
        let target = to.join(&name);
        if LEFT_BEHIND.iter().any(|left| name == *left) {
            continue;
        }
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, &target)?;
        }
    }
    fs::set_permissions(to, fs::metadata(from)?.permissions())
}

fn ask_agents_again(profile: &Path) -> io::Result<()> {
    let file = profile.join(crate::agents::SAVED);
    let saved = match fs::read_to_string(&file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        saved => saved?,
    };
    match crate::agents::asked_again(&saved) {
        Some(asked) => fs::write(&file, asked),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Temp {
            let dir =
                std::env::temp_dir().join(format!("carry-over-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ilo_profile(temp: &Temp) -> PathBuf {
        let ilo = temp.0.join("ilo");
        fs::create_dir_all(ilo.join("Default")).unwrap();
        fs::write(ilo.join("Default/Cookies"), "cookies").unwrap();
        fs::write(ilo.join("Spaces.json"), r#"{"spaces":[]}"#).unwrap();
        ilo
    }

    fn listed(folder: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut all = Vec::new();
        let mut left = vec![folder.to_path_buf()];
        while let Some(dir) = left.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                let at = path.strip_prefix(folder).unwrap().to_path_buf();
                let kind = fs::symlink_metadata(&path).unwrap().file_type();
                if kind.is_dir() {
                    left.push(path);
                    all.push((at, None));
                } else {
                    all.push((at, fs::read(&path).ok()));
                }
            }
        }
        all.sort();
        all
    }

    #[test]
    fn a_profile_is_carried_over_only_when_the_new_one_has_none_and_the_old_one_exists() {
        let temp = Temp::new("due");
        let (ilo, woven) = (temp.0.join("ilo"), temp.0.join("new"));
        assert!(
            !due(&ilo, &woven),
            "carried over from a profile that isn't there"
        );
        fs::create_dir(&ilo).unwrap();
        assert!(due(&ilo, &woven));
        assert!(!due(&ilo, &ilo), "carried a profile over onto itself");
        fs::create_dir(&woven).unwrap();
        assert!(
            !due(&ilo, &woven),
            "carried over onto a profile the app already has"
        );
    }

    #[test]
    fn the_carried_profile_holds_what_ilos_did_and_ilos_is_left_as_it_was() {
        let temp = Temp::new("copies");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new");
        let before = listed(&ilo);

        carry(&ilo, &woven).unwrap();

        assert_eq!(listed(&woven), before);
        assert_eq!(listed(&ilo), before, "ilo's profile changed");
        assert!(!due(&ilo, &woven), "the carry-over would run again");
        assert!(
            !temp.0.join("new.carrying").exists(),
            "the landing folder was left"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_lock_and_sockets_of_ilos_profile_stay_behind_and_its_privacy_comes_along() {
        use std::os::unix::fs::PermissionsExt;
        let temp = Temp::new("lock");
        let ilo = ilo_profile(&temp);
        fs::set_permissions(&ilo, fs::Permissions::from_mode(0o700)).unwrap();
        std::os::unix::fs::symlink("host-123", ilo.join("SingletonLock")).unwrap();
        std::os::unix::fs::symlink("Default", ilo.join("Linked")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(ilo.join("Agents.sock")).unwrap();
        let woven = temp.0.join("new");

        carry(&ilo, &woven).unwrap();

        assert!(fs::symlink_metadata(woven.join("SingletonLock")).is_err());
        assert!(fs::symlink_metadata(woven.join("Agents.sock")).is_err());
        assert_eq!(
            fs::read_link(woven.join("Linked")).unwrap(),
            Path::new("Default")
        );
        let mode = fs::metadata(&woven).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "the carried profile is open to others");
    }

    #[test]
    fn a_carry_over_that_fails_leaves_no_profile_and_can_run_again() {
        let temp = Temp::new("fails");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new");
        fs::create_dir(temp.0.join("new.carrying")).unwrap();
        fs::write(temp.0.join("new.carrying/half"), "").unwrap();
        fs::create_dir(ilo.join("Unreadable")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let blocked = fs::Permissions::from_mode(0o000);
            fs::set_permissions(ilo.join("Unreadable"), blocked).unwrap();
            if fs::read_dir(ilo.join("Unreadable")).is_err() {
                assert!(carry(&ilo, &woven).is_err());
                assert!(!woven.exists(), "a failed carry-over left a profile");
                assert!(
                    !temp.0.join("new.carrying").exists(),
                    "it left its half copy"
                );
                assert!(due(&ilo, &woven), "a failed carry-over won't run again");
            }
            let open = fs::Permissions::from_mode(0o700);
            fs::set_permissions(ilo.join("Unreadable"), open).unwrap();
        }
        carry(&ilo, &woven).unwrap();
        assert!(
            !woven.join("half").exists(),
            "an earlier half copy came along"
        );
        assert!(woven.join("Default/Cookies").exists());
    }

    #[test]
    fn the_new_profiles_parent_is_made_as_windows_profiles_sit_in_user_data() {
        let temp = Temp::new("parent");
        let ilo = ilo_profile(&temp);
        let woven = temp.0.join("new").join("User Data");
        carry(&ilo, &woven).unwrap();
        assert!(woven.join("Default/Cookies").exists());
    }

    #[test]
    fn agents_connected_in_ilo_are_asked_to_connect_again_to_woven() {
        let temp = Temp::new("agents");
        let ilo = ilo_profile(&temp);
        let saved = serde_json::json!({
            "agents": [{ "client": "codex", "token": "t", "name": crate::product::PRODUCT }],
            "grants": { "codex": { "example.com": "always" } },
        });
        fs::write(ilo.join(crate::agents::SAVED), saved.to_string()).unwrap();
        let woven = temp.0.join("new");

        carry(&ilo, &woven).unwrap();

        let carried = fs::read_to_string(woven.join(crate::agents::SAVED)).unwrap();
        let carried: serde_json::Value = serde_json::from_str(&carried).unwrap();
        assert_eq!(
            carried["agents"],
            serde_json::json!([{ "client": "codex", "token": "t" }])
        );
        assert_eq!(carried["grants"], saved["grants"]);
        let kept = fs::read_to_string(ilo.join(crate::agents::SAVED)).unwrap();
        assert_eq!(kept, saved.to_string(), "the old profile's agents changed");
    }
}
