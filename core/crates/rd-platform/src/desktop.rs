//! Desktop [`AppLauncher`]: starts emulators as child processes and reports when a
//! session's processes have all exited (design 04 §4.5 and §4.7).
//!
//! - **Windows:** the emulator is created suspended, put in a **Job Object** and then
//!   resumed, so every process it starts is tracked too (some emulators start a child
//!   and exit). [`SessionSignal::ProcessExited`] is published when the job has no
//!   process left. RommDeck calls `AllowSetForegroundWindow` so the emulator can take
//!   focus, and when [`LaunchSpec::Process::target_monitor`] is set it moves the
//!   emulator's top-level windows onto that monitor as they appear.
//! - **macOS and Linux:** the emulator runs in its own process group. The exit of the
//!   root process ends the session (for Flatpak players that is the `flatpak run`
//!   wrapper). Moving another app's window is not done here: macOS needs the opt-in
//!   Accessibility permission and Wayland does not allow it, so RommDeck relies on the
//!   emulator's own options.
//!
//! [`AppLauncher::request_quit`] asks politely first (Windows: `WM_CLOSE` to the
//! session's windows; Unix: `SIGTERM` to the process group) and only kills when
//! `force` is set (Windows: `TerminateJobObject`; Unix: `SIGKILL`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::bail;

use crate::{AppLauncher, LaunchHandle, LaunchSpec, MonitorRect, SessionSignal, signals};

/// Running sessions, keyed by the root process id.
type Sessions = Arc<Mutex<HashMap<u32, Arc<imp::Session>>>>;

/// Starts emulators as desktop processes and publishes
/// [`SessionSignal::ProcessExited`] through [`signals`] when a session ends.
#[derive(Clone, Default)]
pub struct DesktopLauncher {
    sessions: Sessions,
}

impl DesktopLauncher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Root process ids of the sessions still running.
    pub fn running(&self) -> Vec<u32> {
        let mut pids: Vec<u32> = lock(&self.sessions).keys().copied().collect();
        pids.sort_unstable();
        pids
    }
}

/// What [`imp::spawn`] needs from a [`LaunchSpec::Process`].
struct ProcessRequest<'a> {
    program: &'a PathBuf,
    args: &'a [String],
    cwd: Option<&'a PathBuf>,
    env: &'a [(String, String)],
    target_monitor: Option<MonitorRect>,
}

impl AppLauncher for DesktopLauncher {
    fn launch(&self, spec: &LaunchSpec) -> anyhow::Result<LaunchHandle> {
        let LaunchSpec::Process {
            program,
            args,
            cwd,
            env,
            target_monitor,
        } = spec
        else {
            bail!("the desktop launcher cannot start an Android intent");
        };
        let request = ProcessRequest {
            program,
            args,
            cwd: cwd.as_ref(),
            env,
            target_monitor: *target_monitor,
        };
        let pid = imp::spawn(&self.sessions, &request)?;
        tracing::info!(pid, program = %program.display(), "started emulator");
        Ok(LaunchHandle::Process { pid })
    }

    fn request_quit(&self, handle: &LaunchHandle, force: bool) -> anyhow::Result<()> {
        let LaunchHandle::Process { pid } = handle else {
            bail!("the desktop launcher cannot quit an Android package");
        };
        let session = lock(&self.sessions).get(pid).cloned();
        match session {
            // Already exited: nothing left to quit.
            None => Ok(()),
            Some(session) => imp::quit(&session, force),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Removes a finished session and tells subscribers.
fn finish(sessions: &Sessions, pid: u32, code: Option<i32>) {
    lock(sessions).remove(&pid);
    tracing::info!(pid, ?code, "emulator session ended");
    signals::publish(SessionSignal::ProcessExited { pid, code });
}

/// Where to put a window so it sits on `monitor`: centred, and no larger than the
/// monitor. `None` when the window's centre is already on that monitor.
/// `window` is `(x, y, width, height)` in virtual-screen coordinates.
#[cfg_attr(not(windows), allow(dead_code))]
fn placement(window: (i32, i32, i32, i32), monitor: MonitorRect) -> Option<(i32, i32, i32, i32)> {
    let (x, y, w, h) = window;
    let (mw, mh) = (monitor.width as i32, monitor.height as i32);
    let (cx, cy) = (x + w / 2, y + h / 2);
    let inside = cx >= monitor.x && cx < monitor.x + mw && cy >= monitor.y && cy < monitor.y + mh;
    if inside {
        return None;
    }
    let (w, h) = (w.clamp(1, mw.max(1)), h.clamp(1, mh.max(1)));
    Some((monitor.x + (mw - w) / 2, monitor.y + (mh - h) / 2, w, h))
}

/// A Windows command line for `program` and `args`, quoted so that the C runtime's
/// argument parser (and `CommandLineToArgvW`) gives back exactly `args`.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_command_line(program: &str, args: &[String]) -> String {
    let mut line = String::new();
    // The program name is parsed by different rules: no escapes, only quotes.
    line.push('"');
    line.push_str(program);
    line.push('"');
    for arg in args {
        line.push(' ');
        quote_windows_arg(arg, &mut line);
    }
    line
}

#[cfg_attr(not(windows), allow(dead_code))]
fn quote_windows_arg(arg: &str, out: &mut String) {
    let needs_quotes = arg.is_empty() || arg.contains([' ', '\t', '\n', '\u{0b}', '"']);
    if !needs_quotes {
        out.push_str(arg);
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                // Backslashes before a quote are escaped, then the quote itself.
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    // Backslashes before the closing quote are escaped.
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
}

#[cfg(unix)]
mod imp {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    use anyhow::Context;

    use super::{ProcessRequest, Sessions, finish, lock};

    pub(super) struct Session {
        pid: u32,
    }

    pub(super) fn spawn(sessions: &Sessions, req: &ProcessRequest<'_>) -> anyhow::Result<u32> {
        let mut cmd = Command::new(req.program);
        cmd.args(req.args)
            .envs(req.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            // Its own process group, so a quit reaches every process it started.
            .process_group(0);
        if let Some(dir) = req.cwd {
            cmd.current_dir(dir);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("could not start {}", req.program.display()))?;
        let pid = child.id();
        if req.target_monitor.is_some() {
            tracing::debug!(
                pid,
                "moving another app's window is not supported here; relying on the emulator's own placement"
            );
        }
        lock(sessions).insert(pid, std::sync::Arc::new(Session { pid }));
        let sessions = sessions.clone();
        std::thread::Builder::new()
            .name(format!("rd-session-{pid}"))
            .spawn(move || {
                let code = match child.wait() {
                    Ok(status) => status.code(),
                    Err(e) => {
                        tracing::warn!(pid, error = %e, "could not wait for the emulator");
                        None
                    }
                };
                finish(&sessions, pid, code);
            })
            .context("could not start the session watcher thread")?;
        Ok(pid)
    }

    pub(super) fn quit(session: &Session, force: bool) -> anyhow::Result<()> {
        let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
        let pid = session.pid as libc::pid_t;
        // The process group first (its id is the root pid), then the root process alone
        // in case it left the group.
        for target in [-pid, pid] {
            // SAFETY: `kill` has no memory-safety preconditions.
            if unsafe { libc::kill(target, signal) } == 0 {
                return Ok(());
            }
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(libc::ESRCH) {
                return Err(err).with_context(|| format!("could not signal process {pid}"));
            }
        }
        // Neither exists any more: it has already exited.
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::{BTreeMap, HashSet};
    use std::ffi::{OsStr, OsString, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use anyhow::Context;
    use windows::Win32::Foundation::{
        CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT, WPARAM,
    };
    use windows::Win32::System::IO::{
        CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_ASSOCIATE_COMPLETION_PORT,
        JobObjectAssociateCompletionPortInformation, JobObjectBasicProcessIdList,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows::Win32::System::Threading::{
        CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess, INFINITE,
        PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, EnumWindows, GW_OWNER, GetWindow, GetWindowRect,
        GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SWP_NOACTIVATE, SWP_NOZORDER,
        SetWindowPos, WM_CLOSE,
    };
    use windows::core::{BOOL, PCWSTR, PWSTR};

    use super::{ProcessRequest, Sessions, finish, lock, placement, windows_command_line};
    use crate::MonitorRect;

    /// `JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO` (winnt.h): the job has no process left.
    const JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO: u32 = 4;
    /// How long to keep looking for the emulator's windows to move.
    const PLACEMENT_PERIOD: Duration = Duration::from_secs(15);
    const PLACEMENT_POLL: Duration = Duration::from_millis(100);

    /// The kernel objects of one session. Closed when the last reference goes.
    pub(super) struct Session {
        job: HANDLE,
        port: HANDLE,
        process: HANDLE,
    }

    // SAFETY: kernel handles may be used and closed from any thread.
    unsafe impl Send for Session {}
    unsafe impl Sync for Session {}

    impl Drop for Session {
        fn drop(&mut self) {
            for handle in [self.process, self.port, self.job] {
                if !handle.is_invalid() {
                    // SAFETY: each handle is owned by this session and closed once.
                    let _ = unsafe { CloseHandle(handle) };
                }
            }
        }
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    /// A Unicode environment block: the current environment with `overrides` applied.
    fn environment_block(overrides: &[(String, String)]) -> Vec<u16> {
        // Names compare case-insensitively on Windows; the block is sorted by name.
        let mut vars: BTreeMap<String, (OsString, OsString)> = std::env::vars_os()
            .map(|(k, v)| (k.to_string_lossy().to_uppercase(), (k, v)))
            .collect();
        for (k, v) in overrides {
            vars.insert(k.to_uppercase(), (k.into(), v.into()));
        }
        let mut block = Vec::new();
        for (k, v) in vars.into_values() {
            block.extend(k.encode_wide());
            block.push(u16::from(b'='));
            block.extend(v.encode_wide());
            block.push(0);
        }
        block.push(0);
        block
    }

    pub(super) fn spawn(sessions: &Sessions, req: &ProcessRequest<'_>) -> anyhow::Result<u32> {
        // SAFETY: plain Win32 calls; every pointer passed lives until the call returns.
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).context("CreateJobObjectW")?;
            let mut session = Session {
                job,
                port: HANDLE::default(),
                process: HANDLE::default(),
            };
            session.port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, None, 0, 1)
                .context("CreateIoCompletionPort")?;
            let assoc = JOBOBJECT_ASSOCIATE_COMPLETION_PORT {
                CompletionKey: job.0,
                CompletionPort: session.port,
            };
            SetInformationJobObject(
                job,
                JobObjectAssociateCompletionPortInformation,
                &assoc as *const _ as *const c_void,
                size_of::<JOBOBJECT_ASSOCIATE_COMPLETION_PORT>() as u32,
            )
            .context("associating the job with its completion port")?;

            let program = req.program.as_os_str();
            let mut command_line: Vec<u16> = wide(OsStr::new(&windows_command_line(
                &program.to_string_lossy(),
                req.args,
            )));
            let application = wide(program);
            let cwd = req.cwd.map(|dir| wide(dir.as_os_str()));
            let env = (!req.env.is_empty()).then(|| environment_block(req.env));
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            let mut info = PROCESS_INFORMATION::default();
            CreateProcessW(
                // An absolute program is run as is; a bare name is searched for.
                if req.program.is_absolute() {
                    PCWSTR(application.as_ptr())
                } else {
                    PCWSTR::null()
                },
                Some(PWSTR(command_line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT,
                env.as_ref().map(|block| block.as_ptr() as *const c_void),
                cwd.as_ref()
                    .map_or(PCWSTR::null(), |dir| PCWSTR(dir.as_ptr())),
                &startup,
                &mut info,
            )
            .with_context(|| format!("could not start {}", req.program.display()))?;
            session.process = info.hProcess;
            let pid = info.dwProcessId;

            if let Err(e) = AssignProcessToJobObject(job, info.hProcess) {
                let _ = TerminateProcess(info.hProcess, 1);
                let _ = CloseHandle(info.hThread);
                return Err(e).context("AssignProcessToJobObject");
            }
            ResumeThread(info.hThread);
            let _ = CloseHandle(info.hThread);
            if let Err(e) = AllowSetForegroundWindow(pid) {
                tracing::debug!(pid, error = %e, "AllowSetForegroundWindow failed");
            }

            let session = Arc::new(session);
            lock(sessions).insert(pid, session.clone());
            if let Some(monitor) = req.target_monitor {
                let session = session.clone();
                std::thread::Builder::new()
                    .name(format!("rd-place-{pid}"))
                    .spawn(move || place_windows(&session, monitor))
                    .context("could not start the window placement thread")?;
            }
            let sessions = sessions.clone();
            std::thread::Builder::new()
                .name(format!("rd-session-{pid}"))
                .spawn(move || {
                    wait_until_empty(&session);
                    let mut code = 0u32;
                    let code = GetExitCodeProcess(session.process, &mut code)
                        .ok()
                        .map(|()| code as i32);
                    drop(session);
                    finish(&sessions, pid, code);
                })
                .context("could not start the session watcher thread")?;
            Ok(pid)
        }
    }

    /// Blocks until every process in the session's job has exited.
    fn wait_until_empty(session: &Session) {
        loop {
            let mut message = 0u32;
            let mut key = 0usize;
            let mut overlapped: *mut OVERLAPPED = std::ptr::null_mut();
            // SAFETY: the out-pointers are valid locals; the port lives as long as `session`.
            let got = unsafe {
                GetQueuedCompletionStatus(
                    session.port,
                    &mut message,
                    &mut key,
                    &mut overlapped,
                    INFINITE,
                )
            };
            match got {
                Ok(())
                    if key == session.job.0 as usize
                        && message == JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO =>
                {
                    return;
                }
                Ok(()) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "job notifications failed; waiting for the root process instead");
                    // SAFETY: the process handle lives as long as `session`.
                    unsafe { WaitForSingleObject(session.process, INFINITE) };
                    return;
                }
            }
        }
    }

    /// Process ids currently in the job.
    fn job_process_ids(job: HANDLE) -> Vec<u32> {
        #[repr(C)]
        struct IdList {
            assigned: u32,
            listed: u32,
            ids: [usize; 256],
        }
        let mut list = IdList {
            assigned: 0,
            listed: 0,
            ids: [0; 256],
        };
        // SAFETY: `list` has the layout of JOBOBJECT_BASIC_PROCESS_ID_LIST with room for 256 ids.
        let ok = unsafe {
            QueryInformationJobObject(
                Some(job),
                JobObjectBasicProcessIdList,
                &mut list as *mut IdList as *mut c_void,
                size_of::<IdList>() as u32,
                None,
            )
        };
        if ok.is_err() {
            return Vec::new();
        }
        let listed = (list.listed as usize).min(list.ids.len());
        list.ids[..listed].iter().map(|&id| id as u32).collect()
    }

    /// Visible, unowned top-level windows belonging to `pids`.
    fn top_level_windows(pids: &[u32]) -> Vec<HWND> {
        struct Search<'a> {
            pids: &'a [u32],
            found: Vec<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` is the `Search` passed to EnumWindows below.
            let search = unsafe { &mut *(lparam.0 as *mut Search<'_>) };
            let mut pid = 0u32;
            // SAFETY: `hwnd` comes from EnumWindows; `pid` is a valid out-pointer.
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            let wanted = search.pids.contains(&pid)
                // SAFETY: as above.
                && unsafe { IsWindowVisible(hwnd) }.as_bool()
                && unsafe { GetWindow(hwnd, GW_OWNER) }.is_err();
            if wanted {
                search.found.push(hwnd);
            }
            BOOL::from(true)
        }
        let mut search = Search {
            pids,
            found: Vec::new(),
        };
        // SAFETY: `search` outlives the enumeration.
        let _ =
            unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search<'_> as isize)) };
        search.found
    }

    /// Moves the session's windows onto `monitor` as they appear, each once.
    fn place_windows(session: &Arc<Session>, monitor: MonitorRect) {
        let deadline = Instant::now() + PLACEMENT_PERIOD;
        let mut handled: HashSet<isize> = HashSet::new();
        while Instant::now() < deadline {
            let pids = job_process_ids(session.job);
            if pids.is_empty() {
                return;
            }
            for hwnd in top_level_windows(&pids) {
                if handled.insert(hwnd.0 as isize) {
                    move_onto(hwnd, monitor);
                }
            }
            std::thread::sleep(PLACEMENT_POLL);
        }
    }

    fn move_onto(hwnd: HWND, monitor: MonitorRect) {
        let mut rect = RECT::default();
        // SAFETY: `hwnd` is a live top-level window; `rect` is a valid out-pointer.
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return;
        }
        let window = (
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        );
        if let Some((x, y, w, h)) = placement(window, monitor) {
            // SAFETY: as above.
            let moved =
                unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
            if let Err(e) = moved {
                tracing::debug!(error = %e, "could not move the emulator window");
            }
        }
    }

    pub(super) fn quit(session: &Session, force: bool) -> anyhow::Result<()> {
        if force {
            // SAFETY: the job handle lives as long as `session`.
            unsafe { TerminateJobObject(session.job, 1) }.context("TerminateJobObject")?;
            return Ok(());
        }
        let windows = top_level_windows(&job_process_ids(session.job));
        if windows.is_empty() {
            tracing::info!("the emulator has no window to close; force quitting is needed");
        }
        for hwnd in windows {
            // SAFETY: posting a message to a window has no memory-safety preconditions.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: MonitorRect = MonitorRect {
        x: 1920,
        y: 0,
        width: 1280,
        height: 720,
    };

    #[test]
    fn a_window_already_on_the_monitor_stays() {
        assert_eq!(placement((2000, 100, 640, 480), MONITOR), None);
    }

    #[test]
    fn a_window_elsewhere_is_centred_on_the_monitor() {
        assert_eq!(
            placement((100, 100, 640, 480), MONITOR),
            Some((1920 + 320, 120, 640, 480))
        );
    }

    #[test]
    fn a_window_larger_than_the_monitor_is_shrunk_to_fit() {
        assert_eq!(
            placement((0, 0, 1920, 1080), MONITOR),
            Some((1920, 0, 1280, 720))
        );
    }

    #[test]
    fn windows_arguments_are_quoted_like_the_c_runtime_expects() {
        let args = [
            "-L".to_owned(),
            r"C:\RetroArch\cores\snes9x_libretro.dll".to_owned(),
            r"C:\Games\Super Game (USA).sfc".to_owned(),
            String::new(),
            r#"say "hi""#.to_owned(),
            r"ends with slash\".to_owned(),
            r"C:\dir with space\".to_owned(),
        ];
        assert_eq!(
            windows_command_line(r"C:\RetroArch\retroarch.exe", &args),
            r#""C:\RetroArch\retroarch.exe" -L C:\RetroArch\cores\snes9x_libretro.dll "C:\Games\Super Game (USA).sfc" "" "say \"hi\"" "ends with slash\\" "C:\dir with space\\""#
        );
    }

    #[test]
    fn an_android_intent_is_refused() {
        let spec = LaunchSpec::AndroidIntent {
            package: "com.retroarch".into(),
            activity: None,
            action: None,
            data_uri: None,
            mime_type: None,
            extras: vec![],
            flags: vec![],
            display_id: None,
        };
        assert!(DesktopLauncher::new().launch(&spec).is_err());
    }

    #[test]
    fn quitting_an_unknown_session_is_a_no_op() {
        DesktopLauncher::new()
            .request_quit(&LaunchHandle::Process { pid: u32::MAX }, false)
            .unwrap();
    }

    #[cfg(unix)]
    mod unix {
        use std::sync::mpsc::Receiver;
        use std::time::{Duration, Instant};

        use super::*;

        fn sh(script: &str) -> LaunchSpec {
            LaunchSpec::Process {
                program: "/bin/sh".into(),
                args: vec!["-c".into(), script.into()],
                cwd: None,
                env: vec![("RD_TEST_CODE".into(), "7".into())],
                target_monitor: None,
            }
        }

        fn wait_exit(rx: &Receiver<SessionSignal>, pid: u32) -> Option<i32> {
            let deadline = Instant::now() + Duration::from_secs(10);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                match rx.recv_timeout(left) {
                    Ok(SessionSignal::ProcessExited { pid: p, code }) if p == pid => return code,
                    Ok(_) => {}
                    Err(e) => panic!("no exit signal for {pid}: {e}"),
                }
            }
            panic!("no exit signal for {pid}");
        }

        #[test]
        fn exit_is_published_with_the_exit_code() {
            let rx = signals::subscribe();
            let launcher = DesktopLauncher::new();
            let LaunchHandle::Process { pid } = launcher.launch(&sh("exit $RD_TEST_CODE")).unwrap()
            else {
                unreachable!()
            };
            assert_eq!(wait_exit(&rx, pid), Some(7));
            assert!(!launcher.running().contains(&pid));
        }

        #[test]
        fn graceful_quit_ends_the_whole_process_group() {
            let rx = signals::subscribe();
            let launcher = DesktopLauncher::new();
            let handle = launcher.launch(&sh("sleep 30 & wait")).unwrap();
            let LaunchHandle::Process { pid } = handle else {
                unreachable!()
            };
            assert!(launcher.running().contains(&pid));
            launcher.request_quit(&handle, false).unwrap();
            // Killed by SIGTERM: no exit code.
            assert_eq!(wait_exit(&rx, pid), None);
        }

        #[test]
        fn a_missing_program_is_an_error() {
            let spec = LaunchSpec::Process {
                program: "/nonexistent/emulator".into(),
                args: vec![],
                cwd: None,
                env: vec![],
                target_monitor: None,
            };
            assert!(DesktopLauncher::new().launch(&spec).is_err());
        }
    }
}
