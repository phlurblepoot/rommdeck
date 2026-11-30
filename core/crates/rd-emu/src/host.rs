//! What detection needs to know about the machine: the user's home, environment
//! variables, `PATH`, Steam libraries and installed Flatpaks, plus a small file
//! system trait so detection and path discovery can be tested without touching disk.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use rd_model::Os;

/// The file system operations detection uses.
pub trait HostFs: Send + Sync {
    fn is_file(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
    fn read_to_string(&self, path: &Path) -> io::Result<String>;
    /// The immediate subfolders of `path` (none when it cannot be read).
    fn list_dirs(&self, path: &Path) -> Vec<PathBuf> {
        let _ = path;
        Vec::new()
    }
}

/// The real file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealFs;

impl HostFs for RealFs {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }
    fn list_dirs(&self, path: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(path) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect()
    }
}

/// An in-memory file system for tests: files with contents, and folders.
#[derive(Debug, Clone, Default)]
pub struct MemFs {
    files: HashMap<PathBuf, String>,
    dirs: Vec<PathBuf>,
}

impl MemFs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a file (and its parent folders).
    pub fn file(mut self, path: impl Into<PathBuf>, contents: &str) -> Self {
        let path = path.into();
        if let Some(parent) = path.parent() {
            self = self.dir(parent);
        }
        self.files.insert(path, contents.to_owned());
        self
    }

    /// Adds a folder (and its parents).
    pub fn dir(mut self, path: impl AsRef<Path>) -> Self {
        for p in path.as_ref().ancestors() {
            if !p.as_os_str().is_empty() && !self.dirs.iter().any(|d| d == p) {
                self.dirs.push(p.to_owned());
            }
        }
        self
    }
}

impl HostFs for MemFs {
    fn is_file(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.iter().any(|d| d == path)
    }
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.display().to_string()))
    }
    fn list_dirs(&self, path: &Path) -> Vec<PathBuf> {
        self.dirs
            .iter()
            .filter(|d| d.parent() == Some(path))
            .cloned()
            .collect()
    }
}

/// A program from Windows' installed-programs list (the Uninstall registry keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledProgram {
    pub name: String,
    /// `InstallLocation`, or the folder of `DisplayIcon` when that is missing.
    pub location: Option<PathBuf>,
}

/// Facts about the machine that catalog locations are resolved against.
#[derive(Debug, Clone)]
pub struct HostEnv {
    pub os: Os,
    pub home: Option<PathBuf>,
    /// Environment variables. Looked up case-insensitively on Windows.
    pub vars: HashMap<String, String>,
    /// The folders of `PATH`, in order.
    pub path_dirs: Vec<PathBuf>,
    /// Steam library folders (each holds `steamapps/`).
    pub steam_libraries: Vec<PathBuf>,
    /// Installed Flatpak application ids (Linux).
    pub flatpak_apps: Vec<String>,
    /// Android's primary shared storage, `/storage/emulated/0`.
    pub primary_storage: Option<PathBuf>,
    /// Installed programs registered with the OS (Windows only).
    pub installed_programs: Vec<InstalledProgram>,
    /// Folders searched two levels deep for portable installs: fixed drives on
    /// Windows, plus the user's home everywhere.
    pub search_roots: Vec<PathBuf>,
}

impl HostEnv {
    /// An empty environment for `os`, to fill in by hand (tests, Android).
    pub fn new(os: Os) -> Self {
        Self {
            os,
            home: None,
            vars: HashMap::new(),
            path_dirs: Vec::new(),
            steam_libraries: Vec::new(),
            flatpak_apps: Vec::new(),
            primary_storage: (os == Os::Android).then(|| PathBuf::from("/storage/emulated/0")),
            installed_programs: Vec::new(),
            search_roots: Vec::new(),
        }
    }

    /// The current machine: environment, `PATH`, Steam libraries and (Linux) `flatpak list`.
    pub fn from_system() -> Self {
        let os = Os::current();
        let vars: HashMap<String, String> = std::env::vars().collect();
        let home = std::env::home_dir();
        let path_dirs = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let mut env = Self {
            home,
            vars,
            path_dirs,
            ..Self::new(os)
        };
        env.steam_libraries = steam_libraries(&env, &RealFs);
        if os == Os::Linux {
            env.flatpak_apps = installed_flatpaks();
        }
        #[cfg(windows)]
        {
            env.installed_programs = windows_host::installed_programs();
            env.search_roots = windows_host::fixed_drives();
        }
        if let Some(home) = env.home.clone() {
            env.search_roots.push(home);
        }
        env
    }

    /// An environment variable; names compare case-insensitively on Windows.
    pub fn var(&self, name: &str) -> Option<&str> {
        let found = if self.os == Os::Windows {
            self.vars
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v)
        } else {
            self.vars.get(name)
        };
        found.map(String::as_str).filter(|v| !v.is_empty())
    }

    /// `$XDG_CONFIG_HOME` or `~/.config`; a Flatpak app's is `~/.var/app/<id>/config`.
    pub fn xdg_config(&self, flatpak: Option<&str>) -> Option<PathBuf> {
        self.xdg("XDG_CONFIG_HOME", ".config", "config", flatpak)
    }

    /// `$XDG_DATA_HOME` or `~/.local/share`; a Flatpak app's is `~/.var/app/<id>/data`.
    pub fn xdg_data(&self, flatpak: Option<&str>) -> Option<PathBuf> {
        self.xdg("XDG_DATA_HOME", ".local/share", "data", flatpak)
    }

    fn xdg(
        &self,
        var: &str,
        default: &str,
        flatpak_dir: &str,
        flatpak: Option<&str>,
    ) -> Option<PathBuf> {
        if let Some(app) = flatpak {
            return Some(
                self.home
                    .as_ref()?
                    .join(".var/app")
                    .join(app)
                    .join(flatpak_dir),
            );
        }
        if let Some(v) = self.var(var) {
            return Some(PathBuf::from(v));
        }
        Some(self.home.as_ref()?.join(default))
    }
}

/// Where Steam itself may be installed.
pub fn steam_roots(env: &HostEnv) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    match env.os {
        Os::Windows => {
            for var in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(dir) = env.var(var) {
                    roots.push(Path::new(dir).join("Steam"));
                }
            }
        }
        Os::Macos => {
            if let Some(home) = &env.home {
                roots.push(home.join("Library/Application Support/Steam"));
            }
        }
        Os::Linux => {
            if let Some(home) = &env.home {
                roots.push(home.join(".steam/steam"));
                roots.push(home.join(".local/share/Steam"));
                roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
            }
        }
        Os::Android | Os::Ios => {}
    }
    roots
}

/// Every Steam library folder: each Steam root that exists, plus the folders its
/// `steamapps/libraryfolders.vdf` lists.
pub fn steam_libraries(env: &HostEnv, fs: &dyn HostFs) -> Vec<PathBuf> {
    let mut libraries: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if !libraries.contains(&p) {
            libraries.push(p);
        }
    };
    for root in steam_roots(env) {
        if !fs.is_dir(&root.join("steamapps")) {
            continue;
        }
        add(root.clone());
        if let Ok(vdf) = fs.read_to_string(&root.join("steamapps/libraryfolders.vdf")) {
            for path in parse_library_folders(&vdf) {
                add(path);
            }
        }
    }
    libraries
}

/// The library paths in a Steam `libraryfolders.vdf` (Valve KeyValues text).
///
/// Newer files have `"0" { "path" "D:\\SteamLibrary" ... }` blocks; older ones
/// list `"1" "D:\\SteamLibrary"` directly. Both are read.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    let tokens = vdf_tokens(vdf);
    let mut paths = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            VdfToken::Open => depth += 1,
            VdfToken::Close => depth = depth.saturating_sub(1),
            VdfToken::Str(key) => {
                if let Some(VdfToken::Str(value)) = tokens.get(i + 1) {
                    let is_path = (depth == 2 && key.eq_ignore_ascii_case("path"))
                        || (depth == 1 && key.chars().all(|c| c.is_ascii_digit()));
                    if is_path {
                        paths.push(PathBuf::from(value));
                    }
                    i += 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    paths
}

enum VdfToken {
    Str(String),
    Open,
    Close,
}

fn vdf_tokens(text: &str) -> Vec<VdfToken> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => tokens.push(VdfToken::Open),
            '}' => tokens.push(VdfToken::Close),
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(other) => s.push(other),
                            None => {}
                        },
                        c => s.push(c),
                    }
                }
                tokens.push(VdfToken::Str(s));
            }
            _ => {}
        }
    }
    tokens
}

/// Flatpak application ids from `flatpak list --app --columns=application`.
pub fn parse_flatpak_list(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.contains('.') && !l.contains(char::is_whitespace))
        .map(str::to_owned)
        .collect()
}

/// Runs `flatpak list`. Empty when Flatpak is not installed.
pub fn installed_flatpaks() -> Vec<String> {
    match std::process::Command::new("flatpak")
        .args(["list", "--app", "--columns=application"])
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => {
            parse_flatpak_list(&String::from_utf8_lossy(&out.stdout))
        }
        Ok(out) => {
            tracing::debug!(status = ?out.status, "flatpak list failed");
            Vec::new()
        }
        Err(e) => {
            tracing::debug!(error = %e, "flatpak is not available");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VDF: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"1118310"		"1234"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"contentid"		"42"
	}
}
"#;

    #[test]
    fn reads_library_folders() {
        assert_eq!(
            parse_library_folders(VDF),
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
    }

    #[test]
    fn reads_the_old_library_folders_format() {
        let old = "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\"\t\"1\"\n\t\"1\"\t\"/mnt/games/SteamLibrary\"\n}\n";
        assert_eq!(
            parse_library_folders(old),
            vec![PathBuf::from("/mnt/games/SteamLibrary")]
        );
    }

    #[test]
    fn finds_steam_libraries_from_the_roots() {
        let mut env = HostEnv::new(Os::Linux);
        env.home = Some("/home/u".into());
        let fs = MemFs::new()
            .dir("/home/u/.local/share/Steam/steamapps")
            .file(
                "/home/u/.local/share/Steam/steamapps/libraryfolders.vdf",
                "\"libraryfolders\" { \"0\" { \"path\" \"/home/u/.local/share/Steam\" } \"1\" { \"path\" \"/mnt/ssd/Steam\" } }",
            );
        assert_eq!(
            steam_libraries(&env, &fs),
            vec![
                PathBuf::from("/home/u/.local/share/Steam"),
                PathBuf::from("/mnt/ssd/Steam")
            ]
        );
    }

    #[test]
    fn reads_flatpak_list_output() {
        let out = "org.libretro.RetroArch\nnet.kuribo64.melonDS\n\n";
        assert_eq!(
            parse_flatpak_list(out),
            vec!["org.libretro.RetroArch", "net.kuribo64.melonDS"]
        );
    }

    #[test]
    fn windows_variables_ignore_case() {
        let mut env = HostEnv::new(Os::Windows);
        env.vars
            .insert("APPDATA".into(), r"C:\Users\u\AppData\Roaming".into());
        assert_eq!(env.var("AppData"), Some(r"C:\Users\u\AppData\Roaming"));
        let mut linux = HostEnv::new(Os::Linux);
        linux.vars.insert("HOME".into(), "/home/u".into());
        assert_eq!(linux.var("home"), None);
    }

    #[test]
    fn flatpak_apps_get_their_own_xdg_folders() {
        let mut env = HostEnv::new(Os::Linux);
        env.home = Some("/home/u".into());
        assert_eq!(env.xdg_config(None), Some("/home/u/.config".into()));
        env.vars.insert("XDG_CONFIG_HOME".into(), "/cfg".into());
        assert_eq!(env.xdg_config(None), Some("/cfg".into()));
        assert_eq!(
            env.xdg_config(Some("org.libretro.RetroArch")),
            Some("/home/u/.var/app/org.libretro.RetroArch/config".into())
        );
        assert_eq!(env.xdg_data(None), Some("/home/u/.local/share".into()));
    }
}

/// Windows-only machine facts: the installed-programs registry and fixed drives.
#[cfg(windows)]
mod windows_host {
    use std::path::PathBuf;

    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    use super::InstalledProgram;

    const UNINSTALL_KEYS: [(HKEY, &str); 3] = [
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];
    const DRIVE_FIXED: u32 = 3;

    pub fn installed_programs() -> Vec<InstalledProgram> {
        let mut out = Vec::new();
        for (root, path) in UNINSTALL_KEYS {
            let mut key = HKEY::default();
            // SAFETY: valid key handle out-parameter and a null-terminated path.
            if unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut key) }
                != ERROR_SUCCESS
            {
                continue;
            }
            let mut index = 0u32;
            loop {
                let mut name = [0u16; 256];
                let mut len = name.len() as u32;
                // SAFETY: `name` holds `len` u16s; the other outputs are unused.
                let status = unsafe {
                    RegEnumKeyExW(
                        key,
                        index,
                        Some(PWSTR(name.as_mut_ptr())),
                        &mut len,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if status != ERROR_SUCCESS {
                    break;
                }
                index += 1;
                let sub = HSTRING::from_wide(&name[..len as usize]);
                let Some(display) = string_value(key, &sub, "DisplayName") else {
                    continue;
                };
                let location = string_value(key, &sub, "InstallLocation")
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| PathBuf::from(s.trim().trim_matches('"')))
                    .or_else(|| {
                        string_value(key, &sub, "DisplayIcon").and_then(|icon| {
                            let icon = icon
                                .split(',')
                                .next()
                                .unwrap_or_default()
                                .trim()
                                .trim_matches('"')
                                .to_owned();
                            PathBuf::from(icon).parent().map(PathBuf::from)
                        })
                    });
                out.push(InstalledProgram {
                    name: display,
                    location,
                });
            }
            // SAFETY: `key` was opened above.
            unsafe {
                let _ = RegCloseKey(key);
            }
        }
        out
    }

    fn string_value(key: HKEY, sub: &HSTRING, value: &str) -> Option<String> {
        let value = HSTRING::from(value);
        let mut bytes = 0u32;
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        // SAFETY: a size query with no data buffer.
        let status = unsafe {
            RegGetValueW(
                key,
                PCWSTR(sub.as_ptr()),
                PCWSTR(value.as_ptr()),
                flags,
                None,
                None,
                Some(&mut bytes),
            )
        };
        if status != ERROR_SUCCESS || bytes < 2 {
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        // SAFETY: `buf` holds `bytes` bytes.
        let status = unsafe {
            RegGetValueW(
                key,
                PCWSTR(sub.as_ptr()),
                PCWSTR(value.as_ptr()),
                flags,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    /// Root folders of fixed (non-removable, non-network) drives.
    pub fn fixed_drives() -> Vec<PathBuf> {
        // SAFETY: plain query with no arguments.
        let mask = unsafe { GetLogicalDrives() };
        (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("{}:\\", (b'A' + i) as char))
            .filter(|root| {
                // SAFETY: a null-terminated drive root.
                unsafe { GetDriveTypeW(&HSTRING::from(root.as_str())) == DRIVE_FIXED }
            })
            .map(PathBuf::from)
            .collect()
    }
}
