//! Linux adapter.
//!
//! All environment and kernel-interface inputs (env vars, `/proc`, mountinfo,
//! `/sys`) are snapshotted or injectable so the logic is testable against a
//! tempdir instead of the real machine.
//!
//! Semantic roots and the state dir are resolved in `roots`, mountinfo
//! parsing and snapshot detection live in `mounts`, file-manager entries in
//! `file_manager`, autostart and tray detection in `background`.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::{
    ClipContent, ClipboardWatch, DirEntry, DiskInfo, FileManagerStatus, FileMeta, LocalListener,
    LocalStream, OsKind, Platform, PlatformError, ProcessInfo, SemanticRoot, SnapshotCapability,
};

mod background;
mod call_audio;
#[cfg(feature = "screen")]
mod capture;
mod clipboard;
mod file_manager;
mod mounts;
mod name;
mod open;
mod roots;
mod screen;
#[cfg(test)]
#[path = "../../tests/linux/unit.rs"]
mod tests;
mod watch;
mod x11;

/// Snapshot of the environment variables the adapter depends on.
#[derive(Debug, Clone, Default)]
pub(crate) struct LinuxEnv {
    pub(crate) home: Option<OsString>,
    pub(crate) xdg_config_home: Option<OsString>,
    pub(crate) xdg_data_home: Option<OsString>,
    pub(crate) xdg_cache_home: Option<OsString>,
    pub(crate) xdg_state_home: Option<OsString>,
    pub(crate) path: Option<OsString>,
    /// Set by the AppImage runtime to the image file.
    pub(crate) appimage: Option<OsString>,
    /// Set by a Wayland session; without it the clipboard is X11's.
    pub(crate) wayland_display: Option<OsString>,
    /// `wayland` or `x11` in a graphical session: picks the screen-capture
    /// backend.
    #[cfg_attr(
        not(feature = "screen"),
        expect(dead_code, reason = "read by screen capture only")
    )]
    pub(crate) xdg_session_type: Option<OsString>,
}

impl LinuxEnv {
    fn from_process() -> Self {
        Self {
            home: std::env::var_os("HOME"),
            xdg_config_home: std::env::var_os("XDG_CONFIG_HOME"),
            xdg_data_home: std::env::var_os("XDG_DATA_HOME"),
            xdg_cache_home: std::env::var_os("XDG_CACHE_HOME"),
            xdg_state_home: std::env::var_os("XDG_STATE_HOME"),
            path: std::env::var_os("PATH"),
            appimage: std::env::var_os("APPIMAGE"),
            wayland_display: std::env::var_os("WAYLAND_DISPLAY"),
            xdg_session_type: std::env::var_os("XDG_SESSION_TYPE"),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct LinuxPlatform {
    env: LinuxEnv,
    proc_root: PathBuf,
    mountinfo: PathBuf,
    sys_root: PathBuf,
}

impl LinuxPlatform {
    pub(crate) fn from_env() -> Self {
        Self::new(LinuxEnv::from_process())
    }

    /// Adapter over an explicit environment, using the real `/proc` and `/sys`.
    pub(crate) fn new(env: LinuxEnv) -> Self {
        Self {
            env,
            proc_root: PathBuf::from("/proc"),
            mountinfo: PathBuf::from("/proc/self/mountinfo"),
            sys_root: PathBuf::from("/sys"),
        }
    }

    /// Override the procfs root (default `/proc`).
    #[cfg(test)]
    fn with_proc_root(mut self, p: impl Into<PathBuf>) -> Self {
        self.proc_root = p.into();
        self
    }

    /// Override the mountinfo file (default `/proc/self/mountinfo`).
    #[cfg(test)]
    fn with_mountinfo(mut self, p: impl Into<PathBuf>) -> Self {
        self.mountinfo = p.into();
        self
    }

    /// Override the sysfs root (default `/sys`).
    #[cfg(test)]
    fn with_sys_root(mut self, p: impl Into<PathBuf>) -> Self {
        self.sys_root = p.into();
        self
    }
}

impl Platform for LinuxPlatform {
    fn os(&self) -> OsKind {
        OsKind::Linux
    }

    fn resolve_root(&self, root: SemanticRoot) -> Result<PathBuf, PlatformError> {
        self.root_path(root)
    }

    fn find_binary(&self, name: &str) -> Result<Option<PathBuf>, PlatformError> {
        Ok(crate::sys::find_binary(self.env.path.as_deref(), name))
    }

    fn metadata(&self, path: &Path) -> Result<FileMeta, PlatformError> {
        crate::meta::lstat(path)
    }

    fn file_metadata(&self, file: &std::fs::File) -> std::io::Result<FileMeta> {
        crate::meta::fstat(file)
    }

    fn running_processes(&self) -> Result<Vec<ProcessInfo>, PlatformError> {
        let entries = std::fs::read_dir(&self.proc_root)
            .map_err(|e| PlatformError::io(&self.proc_root, e))?;
        let mut out = Vec::new();
        for entry in entries {
            // Entry errors mid-iteration: treat like a vanished process.
            let Ok(entry) = entry else { continue };
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            let dir = entry.path();
            // Process may exit between readdir and here: skip it.
            let Ok(comm) = std::fs::read_to_string(dir.join("comm")) else {
                continue;
            };
            let name = comm.strip_suffix('\n').unwrap_or(&comm).to_owned();
            // Other users' / kernel threads' exe is unreadable: None.
            let exe = std::fs::read_link(dir.join("exe")).ok();
            out.push(ProcessInfo { pid, name, exe });
        }
        out.sort_by_key(|p| p.pid);
        Ok(out)
    }

    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        crate::sys::free_space(path)
    }

    fn clipboard_read(&self) -> Result<Option<ClipContent>, PlatformError> {
        self.clipboard().read()
    }

    fn clipboard_write(&self, content: &ClipContent) -> Result<(), PlatformError> {
        self.clipboard().write(content)
    }

    fn watch_clipboard(
        &self,
        on_change: Box<dyn Fn() + Send>,
    ) -> Result<ClipboardWatch, PlatformError> {
        Ok(self.clipboard().watch(on_change))
    }

    fn downloads_dir(&self) -> Result<PathBuf, PlatformError> {
        self.downloads()
    }

    fn open_url(&self, url: &str) -> Result<(), PlatformError> {
        self.xdg_open(crate::open::checked_url(url)?.as_ref())
    }

    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        self.xdg_open(crate::open::checked_path(path)?.as_os_str())
    }

    fn bind_local_socket(&self, path: &Path) -> Result<LocalListener, PlatformError> {
        let owner = self
            .current_uid()
            .ok_or(PlatformError::Unsupported("current_uid"))?;
        LocalListener::bind(path, owner)
    }

    fn connect_local_socket(&self, path: &Path) -> Result<LocalStream, PlatformError> {
        LocalStream::connect(path)
    }

    fn wake_display(&self) -> Result<(), PlatformError> {
        screen::wake()
    }

    fn screen_lock(&self) -> crate::ScreenLock {
        screen::lock()
    }

    #[cfg(feature = "screen")]
    fn screen_encoders(&self) -> Vec<crate::Codec> {
        vec![crate::Codec::Vp8]
    }

    /// ScreenCast portal on Wayland, MIT-SHM on X11 (see `capture`).
    #[cfg(feature = "screen")]
    fn start_screen_capture(
        &self,
        req: &crate::CaptureRequest,
    ) -> Result<Box<dyn crate::ScreenCapture>, PlatformError> {
        capture::start(&self.env, req)
    }

    fn call_audio_status(&self) -> Result<crate::phone::CallAudioStatus, PlatformError> {
        self.call_audio_status_impl()
    }

    fn install_call_audio(&self) -> Result<(), PlatformError> {
        self.install_call_audio_impl()
    }

    fn set_call_audio_config(&self, on: bool) -> Result<(), PlatformError> {
        self.call_audio_config(on)
    }

    fn bt_pair(&self, on_passkey: Box<dyn Fn(u32) + Send>) -> Result<(), PlatformError> {
        call_audio::pair(on_passkey)
    }

    fn call_tones(&self, digits: &str) -> Result<(), PlatformError> {
        call_audio::tones(digits)
    }

    fn call_audio_to(&self, side: crate::phone::AudioSide) -> Result<(), PlatformError> {
        call_audio::audio_to(side)
    }

    fn call_audio_side(&self) -> Result<crate::phone::AudioSide, PlatformError> {
        call_audio::audio_side()
    }

    fn disk(&self, path: &Path) -> Result<DiskInfo, PlatformError> {
        crate::sys::disk(path)
    }

    /// See [`LinuxPlatform::detect_snapshot_capability`].
    fn snapshot_capability(&self, path: &Path) -> Result<SnapshotCapability, PlatformError> {
        self.detect_snapshot_capability(path)
    }

    fn state_dir(&self) -> Result<PathBuf, PlatformError> {
        self.state_dir_impl()
    }

    fn open_read_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        crate::sys::open_read_nofollow(path)
    }

    fn create_new_file(
        &self,
        path: &Path,
        mode: Option<u32>,
    ) -> Result<std::fs::File, PlatformError> {
        crate::sys::create_new_file(path, mode)
    }

    fn create_dir(&self, path: &Path, mode: Option<u32>) -> Result<(), PlatformError> {
        crate::sys::create_dir(path, mode)
    }

    fn set_mode(&self, path: &Path, mode: u32) -> Result<(), PlatformError> {
        crate::sys::set_mode(path, mode)
    }

    fn create_symlink(&self, target: &str, link: &Path) -> Result<(), PlatformError> {
        crate::sys::create_symlink(target, link)
    }

    fn read_link(&self, path: &Path) -> Result<PathBuf, PlatformError> {
        crate::sys::read_link(path)
    }

    fn rename_noreplace(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        crate::sys::rename_noreplace(from, to)
    }

    fn rename_replace(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        crate::sys::rename_replace(from, to)
    }

    fn sync_dir(&self, path: &Path) -> Result<(), PlatformError> {
        crate::sys::sync_dir(path)
    }

    fn remove_file(&self, path: &Path) -> Result<(), PlatformError> {
        crate::sys::remove_file(path)
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        crate::sys::read_dir(path)
    }

    fn remove_dir_all_confined(&self, path: &Path, within: &Path) -> Result<(), PlatformError> {
        crate::sys::remove_dir_all_confined(path, within)
    }

    fn open_append_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        crate::sys::open_append_nofollow(path)
    }

    fn open_rw_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        crate::sys::open_rw_nofollow(path)
    }

    fn fs_id(&self, path: &Path) -> Result<crate::FsId, PlatformError> {
        crate::sys::fs_id(path)
    }

    fn sync_fs(&self, path: &Path) -> Result<(), PlatformError> {
        crate::sys::sync_fs(path)
    }

    fn write_all_at(&self, file: &std::fs::File, buf: &[u8], offset: u64) -> io::Result<()> {
        crate::sys::write_all_at(file, buf, offset)
    }

    fn preallocate(&self, file: &std::fs::File, len: u64) -> io::Result<crate::Allocation> {
        crate::sys::preallocate(file, len)
    }

    fn lock_exclusive(&self, path: &Path) -> Result<crate::FileLock, PlatformError> {
        crate::sys::lock_exclusive(path)
    }

    fn try_lock_exclusive(&self, path: &Path) -> Result<Option<crate::FileLock>, PlatformError> {
        crate::sys::try_lock_exclusive(path)
    }

    fn current_uid(&self) -> Option<u32> {
        Some(crate::netops::current_uid())
    }

    fn watch_dirs(
        &self,
        dirs: &[PathBuf],
        changed: Box<dyn Fn() + Send>,
    ) -> Result<crate::DirWatch, PlatformError> {
        watch::watch_dirs(dirs, changed)
    }

    fn device_name(&self) -> Option<String> {
        name::device_name()
    }

    fn lan_ipv4_interfaces(&self) -> Result<Vec<crate::LanInterface>, PlatformError> {
        crate::netops::lan_ipv4_interfaces()
    }

    // shortcut: IPv4 only (`/proc/net/arp`); IPv6 needs netlink, upgrade when
    // IPv6-only LANs matter.
    fn neighbour_mac(&self, addr: std::net::IpAddr) -> Option<[u8; 6]> {
        let std::net::IpAddr::V4(ip) = addr else {
            return None;
        };
        let table = std::fs::read_to_string("/proc/net/arp").ok()?;
        crate::neighbours::mac_from_proc_arp(&table, ip)
    }

    fn send_magic_packet(&self, mac: [u8; 6]) -> Result<(), PlatformError> {
        crate::netops::send_magic_packet(mac)
    }

    fn bind_broadcast_udp(&self, port: u16) -> io::Result<std::net::UdpSocket> {
        crate::netops::bind_broadcast_udp(port)
    }

    fn bind_udp(
        &self,
        port: u16,
        buffer: usize,
    ) -> io::Result<(std::net::UdpSocket, crate::SocketBuffers)> {
        crate::netops::bind_udp(port, buffer)
    }

    fn udp_buffer_hint(&self, wanted: usize) -> Option<String> {
        Some(crate::netops::udp_buffer_hint(wanted))
    }

    /// Always `<home>/.gnupg` (an inherited `$GNUPGHOME` is ignored).
    fn gnupg_home(&self) -> Result<PathBuf, PlatformError> {
        Ok(self.home()?.join(".gnupg"))
    }

    fn tool_command(&self, bin: &Path) -> Result<std::process::Command, PlatformError> {
        Ok(crate::sys::tool_command(
            bin,
            &self.home()?,
            self.env.path.as_deref(),
        ))
    }

    /// `$APPIMAGE` when running from an AppImage, else this executable.
    fn launcher(&self) -> Result<PathBuf, PlatformError> {
        self.launcher_path()
    }

    fn file_manager_status(&self) -> Result<FileManagerStatus, PlatformError> {
        self.entries_status()
    }

    fn install_file_manager_entries(
        &self,
        launcher: &Path,
    ) -> Result<FileManagerStatus, PlatformError> {
        self.install_entries(launcher)
    }

    fn remove_file_manager_entries(&self) -> Result<FileManagerStatus, PlatformError> {
        self.remove_entries()
    }

    fn has_status_tray(&self) -> bool {
        background::status_tray()
    }

    fn autostart_status(&self) -> Result<bool, PlatformError> {
        self.autostart_on()
    }

    fn set_autostart(&self, launcher: &Path, on: bool) -> Result<bool, PlatformError> {
        self.write_autostart(launcher, on)
    }
}
