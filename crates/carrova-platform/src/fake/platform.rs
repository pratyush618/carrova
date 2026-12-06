//! [`Platform`] implementation of [`FakePlatform`].

use std::path::{Path, PathBuf};

use super::{EntriesWrite, FakePlatform};
use crate::{CaptureRequest, ClipContent, ClipboardWatch, Codec, LinkNotice, ScreenCapture};
use crate::{
    DiskInfo, FileManagerStatus, FileMeta, FsId, OsKind, PermissionModel, Platform, PlatformError,
    ProcessInfo, SemanticRoot, SnapshotCapability,
};
#[cfg(any(target_os = "linux", target_os = "android"))]
use crate::{LocalListener, LocalStream};

impl Platform for FakePlatform {
    fn os(&self) -> OsKind {
        self.os
    }

    /// Follows [`Platform::os`] on a Unix host. A Windows host's real files
    /// carry no mode bits, so there it is always ACL, whatever `os`.
    fn permission_model(&self) -> PermissionModel {
        if cfg!(unix) {
            self.os.permission_model()
        } else {
            PermissionModel::Acl
        }
    }

    fn resolve_root(&self, root: SemanticRoot) -> Result<PathBuf, PlatformError> {
        self.roots
            .get(&root)
            .cloned()
            .ok_or_else(|| PlatformError::RootUnavailable {
                root,
                reason: "not configured in FakePlatform".into(),
            })
    }

    fn find_binary(&self, name: &str) -> Result<Option<PathBuf>, PlatformError> {
        Ok(self.binaries.get(name).cloned())
    }

    fn metadata(&self, path: &Path) -> Result<FileMeta, PlatformError> {
        crate::meta::lstat(path).map(|m| self.hooks.path_meta(path, m))
    }

    fn file_metadata(&self, file: &std::fs::File) -> std::io::Result<FileMeta> {
        crate::meta::fstat(file).map(|m| self.hooks.fd_meta(m))
    }

    fn running_processes(&self) -> Result<Vec<ProcessInfo>, PlatformError> {
        Ok(self.processes.clone())
    }

    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        if let Some(bytes) = self.hooks.free_space() {
            return Ok(bytes);
        }
        Ok(self.fake_fs(path).map_or(self.free_space, |f| f.free))
    }

    /// Mount point: the longest matching [`FakePlatform::filesystem`],
    /// else the root of `path`.
    fn disk(&self, path: &Path) -> Result<DiskInfo, PlatformError> {
        let mount_point = self.fake_fs(path).map_or_else(
            || path.ancestors().last().unwrap_or(path).to_path_buf(),
            |f| f.mount.clone(),
        );
        Ok(DiskInfo {
            total: self.disk_total,
            mount_point,
        })
    }

    fn snapshot_capability(&self, _path: &Path) -> Result<SnapshotCapability, PlatformError> {
        Ok(SnapshotCapability::None)
    }

    fn state_dir(&self) -> Result<PathBuf, PlatformError> {
        Ok(self.state_dir.clone())
    }

    #[cfg(any(unix, windows))]
    fn open_read_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        let file = crate::sys::open_read_nofollow(path)?;
        if let Some(hook) = &self.hooks.hooks.on_open {
            hook(path);
        }
        Ok(file)
    }

    #[cfg(any(unix, windows))]
    fn create_new_file(
        &self,
        path: &Path,
        mode: Option<u32>,
    ) -> Result<std::fs::File, PlatformError> {
        crate::sys::create_new_file(path, mode)
    }

    #[cfg(any(unix, windows))]
    fn create_dir(&self, path: &Path, mode: Option<u32>) -> Result<(), PlatformError> {
        crate::sys::create_dir(path, mode)
    }

    #[cfg(any(unix, windows))]
    fn set_mode(&self, path: &Path, mode: u32) -> Result<(), PlatformError> {
        crate::sys::set_mode(path, mode)
    }

    #[cfg(any(unix, windows))]
    fn create_symlink(&self, target: &str, link: &Path) -> Result<(), PlatformError> {
        crate::sys::create_symlink(target, link)
    }

    #[cfg(any(unix, windows))]
    fn read_link(&self, path: &Path) -> Result<PathBuf, PlatformError> {
        crate::sys::read_link(path)
    }

    #[cfg(any(unix, windows))]
    fn rename_noreplace(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        if let Some(hook) = &self.hooks.hooks.on_rename {
            hook(from, to)?;
        }
        crate::sys::rename_noreplace(from, to)
    }

    #[cfg(any(unix, windows))]
    fn rename_replace(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        crate::sys::rename_replace(from, to)
    }

    #[cfg(any(unix, windows))]
    fn sync_dir(&self, path: &Path) -> Result<(), PlatformError> {
        self.hooks.count_dir_sync();
        if let Some(hook) = &self.hooks.hooks.on_sync_dir {
            hook(path)?;
        }
        crate::sys::sync_dir(path)
    }

    #[cfg(any(unix, windows))]
    fn remove_file(&self, path: &Path) -> Result<(), PlatformError> {
        crate::sys::remove_file(path)
    }

    #[cfg(any(unix, windows))]
    fn read_dir(&self, path: &Path) -> Result<Vec<crate::DirEntry>, PlatformError> {
        crate::sys::read_dir(path)
    }

    #[cfg(any(unix, windows))]
    fn remove_dir_all_confined(&self, path: &Path, within: &Path) -> Result<(), PlatformError> {
        crate::sys::remove_dir_all_confined(path, within)
    }

    #[cfg(any(unix, windows))]
    fn open_append_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        crate::sys::open_append_nofollow(path)
    }

    #[cfg(any(unix, windows))]
    fn lock_exclusive(&self, path: &Path) -> Result<crate::FileLock, PlatformError> {
        crate::sys::lock_exclusive(path)
    }

    #[cfg(any(unix, windows))]
    fn try_lock_exclusive(&self, path: &Path) -> Result<Option<crate::FileLock>, PlatformError> {
        crate::sys::try_lock_exclusive(path)
    }

    #[cfg(any(unix, windows))]
    fn open_rw_nofollow(&self, path: &Path) -> Result<std::fs::File, PlatformError> {
        crate::sys::open_rw_nofollow(path)
    }

    #[cfg(any(unix, windows))]
    fn fs_id(&self, path: &Path) -> Result<FsId, PlatformError> {
        match self.fake_fs(path) {
            Some(f) => Ok(f.id),
            None => crate::sys::fs_id(path),
        }
    }

    #[cfg(any(unix, windows))]
    fn sync_fs(&self, path: &Path) -> Result<(), PlatformError> {
        crate::sys::sync_fs(path)
    }

    #[cfg(any(unix, windows))]
    fn write_all_at(&self, file: &std::fs::File, buf: &[u8], offset: u64) -> std::io::Result<()> {
        crate::sys::write_all_at(file, buf, offset)
    }

    /// Real allocation, but more than the configured default free space
    /// fails with `StorageFull` (see [`FakePlatform::free_space_bytes`]).
    #[cfg(any(unix, windows))]
    fn preallocate(&self, file: &std::fs::File, len: u64) -> std::io::Result<crate::Allocation> {
        if len > self.free_space {
            return Err(std::io::Error::new(
                std::io::ErrorKind::StorageFull,
                "FakePlatform: allocation exceeds configured free space",
            ));
        }
        crate::sys::preallocate(file, len)
    }

    /// The configured name ([`FakePlatform::with_device_name`]), sanitised.
    fn device_name(&self) -> Option<String> {
        self.device_name
            .as_deref()
            .and_then(crate::device::sanitize_device_name)
    }

    /// [`Hooks::uid`](super::Hooks::uid), else the real effective uid: fake metadata is real,
    /// so files the test creates are owned by it.
    #[cfg(unix)]
    fn current_uid(&self) -> Option<u32> {
        self.hooks
            .hooks
            .uid
            .or_else(|| Some(crate::netops::current_uid()))
    }

    /// Real interfaces, like the native adapters (loopback tests need real
    /// sockets; discovery always also targets loopback).
    #[cfg(any(unix, windows))]
    fn lan_ipv4_interfaces(&self) -> Result<Vec<crate::LanInterface>, PlatformError> {
        crate::netops::lan_ipv4_interfaces()
    }

    /// Off when [`Hooks::off_local_network`](super::Hooks::off_local_network)
    /// says so, else the default: any LAN address.
    fn on_local_network(&self) -> Result<bool, PlatformError> {
        if self.hooks.hooks.off_local_network {
            return Ok(false);
        }
        Ok(!self.lan_ipv4_interfaces()?.is_empty())
    }

    fn neighbour_mac(&self, _addr: std::net::IpAddr) -> Option<[u8; 6]> {
        self.hooks.hooks.neighbour_mac
    }

    /// Records the packet without sending: tests must not broadcast onto a
    /// real LAN.
    fn send_magic_packet(&self, mac: [u8; 6]) -> Result<(), PlatformError> {
        self.hooks.record_magic_packet(mac);
        Ok(())
    }

    #[cfg(any(unix, windows))]
    fn bind_broadcast_udp(&self, port: u16) -> std::io::Result<std::net::UdpSocket> {
        crate::netops::bind_broadcast_udp(port)
    }

    #[cfg(any(unix, windows))]
    fn bind_udp(
        &self,
        port: u16,
        buffer: usize,
    ) -> std::io::Result<(std::net::UdpSocket, crate::SocketBuffers)> {
        crate::netops::bind_udp(port, buffer)
    }

    #[cfg(unix)]
    fn udp_buffer_hint(&self, wanted: usize) -> Option<String> {
        Some(crate::netops::udp_buffer_hint(wanted))
    }

    /// `<home root>/.gnupg`, like the Unix adapters.
    fn gnupg_home(&self) -> Result<PathBuf, PlatformError> {
        Ok(self.resolve_root(SemanticRoot::Home)?.join(".gnupg"))
    }

    /// Same minimal environment as the native adapter, with the configured
    /// home root and the test process's `PATH` (fake tool scripts need
    /// `mkdir` etc.).
    #[cfg(any(unix, windows))]
    fn tool_command(&self, bin: &Path) -> Result<std::process::Command, PlatformError> {
        let path = std::env::var_os("PATH");
        Ok(crate::sys::tool_command(
            bin,
            &self.resolve_root(SemanticRoot::Home)?,
            path.as_deref(),
        ))
    }

    fn wake_display(&self) -> Result<(), PlatformError> {
        self.hooks.count_wake();
        Ok(())
    }

    fn screen_lock(&self) -> crate::ScreenLock {
        self.hooks.screen_lock()
    }

    fn screen_encoders(&self) -> Vec<Codec> {
        self.screen.encoders()
    }

    fn start_screen_capture(
        &self,
        req: &CaptureRequest,
    ) -> Result<Box<dyn ScreenCapture>, PlatformError> {
        self.screen.start(req)
    }

    fn file_manager_status(&self) -> Result<FileManagerStatus, PlatformError> {
        let status = self
            .entries
            .as_ref()
            .map(|e| e.status())
            .unwrap_or_default();
        if let Some(hook) = &self.hooks.hooks.on_file_manager_status {
            hook();
        }
        Ok(status)
    }

    fn install_file_manager_entries(
        &self,
        _launcher: &Path,
    ) -> Result<FileManagerStatus, PlatformError> {
        let entries = self.entries.as_ref();
        let entries = entries.ok_or(PlatformError::Unsupported("install_file_manager_entries"))?;
        Ok(entries.write(EntriesWrite::Install))
    }

    fn remove_file_manager_entries(&self) -> Result<FileManagerStatus, PlatformError> {
        let entries = self.entries.as_ref();
        let entries = entries.ok_or(PlatformError::Unsupported("remove_file_manager_entries"))?;
        Ok(entries.write(EntriesWrite::Remove))
    }

    fn watch_dirs(
        &self,
        dirs: &[PathBuf],
        changed: Box<dyn Fn() + Send>,
    ) -> Result<crate::DirWatch, PlatformError> {
        self.watch(dirs, changed)
    }

    fn has_status_tray(&self) -> bool {
        self.background.tray()
    }

    fn autostart_status(&self) -> Result<bool, PlatformError> {
        Ok(self.background.autostart().is_some())
    }

    fn set_autostart(&self, launcher: &Path, on: bool) -> Result<bool, PlatformError> {
        Ok(self.background.set_autostart(launcher, on))
    }

    fn clipboard_read(&self) -> Result<Option<ClipContent>, PlatformError> {
        Ok(self.clip_read())
    }

    fn clipboard_write(&self, content: &ClipContent) -> Result<(), PlatformError> {
        self.clip_write(content);
        Ok(())
    }

    fn watch_clipboard(
        &self,
        on_change: Box<dyn Fn() + Send>,
    ) -> Result<ClipboardWatch, PlatformError> {
        Ok(self.clip_watch(on_change))
    }

    fn downloads_dir(&self) -> Result<PathBuf, PlatformError> {
        Ok(self.resolve_root(SemanticRoot::Home)?.join("Downloads"))
    }

    /// Real sockets, owned by [`Platform::current_uid`] (so
    /// [`Hooks::uid`](super::Hooks::uid) plays another user).
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn bind_local_socket(&self, path: &Path) -> Result<LocalListener, PlatformError> {
        let owner = self
            .current_uid()
            .ok_or(PlatformError::Unsupported("current_uid"))?;
        LocalListener::bind(path, owner)
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn connect_local_socket(&self, path: &Path) -> Result<LocalStream, PlatformError> {
        LocalStream::connect(path)
    }

    fn keep_running(&self, notice: Option<&LinkNotice>) -> Result<(), PlatformError> {
        self.links.keep_running(notice)
    }

    fn links_paused(&self) -> bool {
        self.links.paused()
    }
}
