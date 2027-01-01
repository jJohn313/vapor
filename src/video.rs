use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::Waker;

/// Fixed 480p widescreen trailer surface (exact 16:9 `854x480`, matching Steam's native 854x480
/// HLS stream with zero rescaling, crisp inside the Media pillar & lightbox while keeping total
/// GUI + isolated libmpv worker combined PSS strictly under 200 MB).
pub const VIDEO_W: u32 = 854;
pub const VIDEO_H: u32 = 480;

const PKT_STATUS: u8 = 1;
const PKT_FRAME: u8 = 2;
const PKT_ERROR: u8 = 3;

const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_DOUBLE: c_int = 5;
const MPV_RENDER_PARAM_INVALID: c_int = 0;
const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
const MPV_RENDER_PARAM_SW_SIZE: c_int = 17;
const MPV_RENDER_PARAM_SW_FORMAT: c_int = 18;
const MPV_RENDER_PARAM_SW_STRIDE: c_int = 19;
const MPV_RENDER_PARAM_SW_POINTER: c_int = 20;
const MPV_RENDER_UPDATE_FRAME: u64 = 1;

const RTLD_NOW: c_int = 2;
const RTLD_LOCAL: c_int = 0;
const LC_NUMERIC: c_int = 1;

#[repr(C)]
struct MpvHandle {
    _private: [u8; 0],
}

#[repr(C)]
struct MpvRenderContext {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MpvRenderParam {
    param_type: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

type MpvRenderUpdateFn = extern "C" fn(*mut c_void);

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
}

struct LibMpvApi {
    mpv_create: unsafe extern "C" fn() -> *mut MpvHandle,
    mpv_initialize: unsafe extern "C" fn(*mut MpvHandle) -> c_int,
    mpv_set_option_string:
        unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int,
    mpv_command: unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int,
    mpv_get_property:
        unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int,
    mpv_set_property:
        unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int,
    mpv_wait_event: unsafe extern "C" fn(*mut MpvHandle, f64) -> *const MpvEvent,
    mpv_terminate_destroy: unsafe extern "C" fn(*mut MpvHandle),
    mpv_render_context_create:
        unsafe extern "C" fn(*mut *mut MpvRenderContext, *mut MpvHandle, *mut MpvRenderParam) -> c_int,
    mpv_render_context_set_update_callback:
        unsafe extern "C" fn(*mut MpvRenderContext, MpvRenderUpdateFn, *mut c_void),
    mpv_render_context_update: unsafe extern "C" fn(*mut MpvRenderContext) -> u64,
    mpv_render_context_render:
        unsafe extern "C" fn(*mut MpvRenderContext, *mut MpvRenderParam) -> c_int,
    mpv_render_context_free: unsafe extern "C" fn(*mut MpvRenderContext),
}

// SAFETY: Function pointers loaded from libmpv.so.2 are process-global and thread-safe.
unsafe impl Send for LibMpvApi {}
unsafe impl Sync for LibMpvApi {}

static LIBMPV: OnceLock<Option<LibMpvApi>> = OnceLock::new();

#[cfg(target_os = "linux")]
fn load_libmpv() -> Option<&'static LibMpvApi> {
    LIBMPV
        .get_or_init(|| unsafe {
            let candidates = [c"libmpv.so.2", c"libmpv.so"];
            let mut handle = std::ptr::null_mut();
            for cand in candidates {
                handle = dlopen(cand.as_ptr(), RTLD_NOW | RTLD_LOCAL);
                if !handle.is_null() {
                    break;
                }
            }
            if handle.is_null() {
                return None;
            }
            macro_rules! load_sym {
                ($name:literal) => {{
                    let ptr = dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char);
                    if ptr.is_null() {
                        return None;
                    }
                    std::mem::transmute(ptr)
                }};
            }
            Some(LibMpvApi {
                mpv_create: load_sym!("mpv_create"),
                mpv_initialize: load_sym!("mpv_initialize"),
                mpv_set_option_string: load_sym!("mpv_set_option_string"),
                mpv_command: load_sym!("mpv_command"),
                mpv_get_property: load_sym!("mpv_get_property"),
                mpv_set_property: load_sym!("mpv_set_property"),
                mpv_wait_event: load_sym!("mpv_wait_event"),
                mpv_terminate_destroy: load_sym!("mpv_terminate_destroy"),
                mpv_render_context_create: load_sym!("mpv_render_context_create"),
                mpv_render_context_set_update_callback: load_sym!(
                    "mpv_render_context_set_update_callback"
                ),
                mpv_render_context_update: load_sym!("mpv_render_context_update"),
                mpv_render_context_render: load_sym!("mpv_render_context_render"),
                mpv_render_context_free: load_sym!("mpv_render_context_free"),
            })
        })
        .as_ref()
}

#[cfg(not(target_os = "linux"))]
fn load_libmpv() -> Option<&'static LibMpvApi> {
    None
}

/// Returns true if `libmpv.so.2` is present on disk (0 MB loaded in main process).
pub fn is_libmpv_available_on_disk() -> bool {
    #[cfg(target_os = "linux")]
    {
        for p in [
            "/usr/lib/libmpv.so.2",
            "/usr/lib64/libmpv.so.2",
            "/lib64/libmpv.so.2",
            "/usr/lib/x86_64-linux-gnu/libmpv.so.2",
            "/lib/x86_64-linux-gnu/libmpv.so.2",
            "/usr/local/lib/libmpv.so.2",
        ] {
            if std::path::Path::new(p).exists() {
                return true;
            }
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[derive(Clone, Debug, Default)]
pub struct VideoStatus {
    pub has_frame: bool,
    pub paused: bool,
    pub muted: bool,
    pub time_pos: f64,
    pub duration: f64,
    pub failed: Option<String>,
}

struct ParentMailbox {
    latest_frame: Mutex<Option<Vec<u8>>>,
    recycled_frame: Mutex<Option<Vec<u8>>>,
    status: Mutex<VideoStatus>,
}

/// Isolated out-of-process `libmpv` video player (`steam-rust --video-worker`).
///
/// Running `libmpv` in a self-re-exec'd child process prevents `libmpv.so.2` + `libavcodec` +
/// `libplacebo` (~50 MB of `.so` pages) from ever staying permanently mapped in the main GUI
/// process. Dropping this handle terminates the child so the OS reclaims **100%** of video RAM
/// immediately when leaving a Dossier tab.
pub struct EmbeddedVideoPlayer {
    pub appid: u32,
    child_pid: u32,
    child: Option<Child>,
    stdin: Mutex<Option<ChildStdin>>,
    mailbox: Arc<ParentMailbox>,
    reader: Option<JoinHandle<()>>,
}

impl EmbeddedVideoPlayer {
    pub fn start(
        appid: u32,
        url: String,
        start_muted: bool,
        waker: Arc<Mutex<Option<Waker>>>,
    ) -> Result<Self, String> {
        let exe = resolve_worker_exe()?;
        Self::start_with_exe(appid, &exe, url, start_muted, waker)
    }

    pub fn start_with_exe(
        appid: u32,
        exe: &std::path::Path,
        url: String,
        start_muted: bool,
        waker: Arc<Mutex<Option<Waker>>>,
    ) -> Result<Self, String> {
        if !is_libmpv_available_on_disk() {
            return Err("libmpv.so.2 not installed".into());
        }
        let mut child = Command::new(exe)
            .args(["--video-worker", &url, if start_muted { "1" } else { "0" }])
            .env("MALLOC_ARENA_MAX", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn video worker: {e}"))?;

        let child_pid = child.id();
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "missing video worker stdout".to_string())?;

        let mailbox = Arc::new(ParentMailbox {
            latest_frame: Mutex::new(None),
            recycled_frame: Mutex::new(None),
            status: Mutex::new(VideoStatus {
                muted: start_muted,
                ..Default::default()
            }),
        });
        let reader_mb = Arc::clone(&mailbox);
        let reader = thread::Builder::new()
            .name("steam-video-rx".into())
            .spawn(move || read_worker_stream(stdout, reader_mb, waker))
            .map_err(|e| format!("failed to spawn video reader: {e}"))?;

        Ok(Self {
            appid,
            child_pid,
            child: Some(child),
            stdin: Mutex::new(stdin),
            mailbox,
            reader: Some(reader),
        })
    }

    #[cfg(test)]
    pub fn worker_pid(&self) -> u32 {
        self.child_pid
    }

    pub fn take_latest_frame(&self) -> Option<Vec<u8>> {
        self.mailbox
            .latest_frame
            .lock()
            .ok()
            .and_then(|mut g| g.take())
    }

    pub fn status(&self) -> VideoStatus {
        self.mailbox
            .status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn toggle_pause(&self) {
        self.send_line("pause\n");
    }

    pub fn toggle_mute(&self) {
        self.send_line("mute\n");
    }

    pub fn seek_delta(&self, secs: f64) {
        self.send_line(&format!("seek {secs:.1}\n"));
    }

    fn send_line(&self, line: &str) {
        if let Ok(mut g) = self.stdin.lock() {
            if let Some(ref mut w) = *g {
                let _ = w.write_all(line.as_bytes());
                let _ = w.flush();
            }
        }
    }
}

impl Drop for EmbeddedVideoPlayer {
    fn drop(&mut self) {
        self.send_line("stop\n");
        if let Ok(mut g) = self.stdin.lock() {
            *g = None; // close stdin EOF so worker exits immediately even if blocked
        }
        if let Ok(mut f) = self.mailbox.latest_frame.lock() {
            *f = None;
        }
        if let Ok(mut r) = self.mailbox.recycled_frame.lock() {
            *r = None;
        }
        let child = self.child.take();
        let reader = self.reader.take();
        let _ = self.child_pid;
        if child.is_some() || reader.is_some() {
            // Reap off the UI thread so trailer switches/navigation never stall up to 250ms+.
            let _ = thread::Builder::new()
                .name("vapor-mpv-reap".into())
                .spawn(move || {
                    if let Some(mut ch) = child {
                        let deadline = Instant::now() + Duration::from_millis(250);
                        loop {
                            match ch.try_wait() {
                                Ok(Some(_)) => break,
                                Ok(None) if Instant::now() < deadline => {
                                    thread::sleep(Duration::from_millis(10));
                                }
                                _ => {
                                    let _ = ch.kill();
                                    let _ = ch.wait();
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(r) = reader {
                        let _ = r.join();
                    }
                    crate::art::release_freed_heap_to_os();
                });
        }
    }
}

fn resolve_worker_exe() -> Result<std::path::PathBuf, String> {
    #[cfg(test)]
    {
        if let Some(bin) = option_env!("CARGO_BIN_EXE_vapor") {
            let p = std::path::PathBuf::from(bin);
            if p.is_file() {
                return Ok(p);
            }
        }
        if let Ok(tdir) = std::env::var("CARGO_TARGET_DIR") {
            for sub in ["release/vapor", "debug/vapor"] {
                let p = std::path::Path::new(&tdir).join(sub);
                if p.is_file() {
                    return Ok(p);
                }
            }
        }
        let rel = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/release/vapor");
        if rel.is_file() {
            return Ok(rel);
        }
        let dbg = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/debug/vapor");
        if dbg.is_file() {
            return Ok(dbg);
        }
    }
    std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))
}

fn read_worker_stream<R: Read>(
    mut rx: R,
    mailbox: Arc<ParentMailbox>,
    waker: Arc<Mutex<Option<Waker>>>,
) {
    let wake_ui = || {
        if let Ok(guard) = waker.lock() {
            if let Some(ref w) = *guard {
                w();
            }
        }
    };
    let expected_frame = (VIDEO_W as usize) * (VIDEO_H as usize) * 4;
    let mut hdr = [0u8; 24];

    while rx.read_exact(&mut hdr).is_ok() {
        let tag = hdr[0];
        let flags = hdr[1];
        let payload_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let time_pos = f64::from_le_bytes(hdr[8..16].try_into().unwrap());
        let duration = f64::from_le_bytes(hdr[16..24].try_into().unwrap());

        match tag {
            PKT_STATUS => {
                if let Ok(mut st) = mailbox.status.lock() {
                    st.has_frame = (flags & 1) != 0;
                    st.paused = (flags & 2) != 0;
                    st.muted = (flags & 4) != 0;
                    st.time_pos = time_pos;
                    st.duration = duration;
                }
                wake_ui();
            }
            PKT_FRAME => {
                if payload_len != expected_frame {
                    break;
                }
                let mut buf = mailbox
                    .recycled_frame
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take())
                    .filter(|b| b.len() == payload_len)
                    .unwrap_or_else(|| vec![0u8; payload_len]);
                if rx.read_exact(&mut buf).is_err() {
                    break;
                }
                let evicted = mailbox
                    .latest_frame
                    .lock()
                    .ok()
                    .and_then(|mut slot| slot.replace(buf));
                if let Some(old) = evicted {
                    if let Ok(mut rec) = mailbox.recycled_frame.lock() {
                        *rec = Some(old);
                    }
                }
                if let Ok(mut st) = mailbox.status.lock() {
                    st.has_frame = true;
                    st.paused = (flags & 2) != 0;
                    st.muted = (flags & 4) != 0;
                    st.time_pos = time_pos;
                    st.duration = duration;
                }
                wake_ui();
            }
            PKT_ERROR => {
                let len = payload_len.min(512);
                let mut msg = vec![0u8; len];
                let _ = rx.read_exact(&mut msg);
                let text = String::from_utf8_lossy(&msg).into_owned();
                if let Ok(mut st) = mailbox.status.lock() {
                    st.failed = Some(text);
                }
                wake_ui();
                break;
            }
            _ => break,
        }
    }
}

// =========================================================================
// Isolated `--video-worker` subprocess entrypoint (runs ONLY libmpv, 0 GUI)
// =========================================================================

struct WorkerWake {
    frame_dirty: AtomicBool,
    cmd_pending: AtomicBool,
    stop: AtomicBool,
    cmds: Mutex<Vec<String>>,
    lock: Mutex<()>,
    cv: Condvar,
}

extern "C" fn on_worker_mpv_update(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: ctx points to Arc<WorkerWake> kept alive until after mpv_render_context_free.
    let w = unsafe { &*(ctx as *const WorkerWake) };
    w.frame_dirty.store(true, Ordering::Release);
    if let Ok(_g) = w.lock.lock() {
        w.cv.notify_one();
    }
}

fn write_packet(
    out: &mut impl Write,
    tag: u8,
    flags: u8,
    time_pos: f64,
    duration: f64,
    payload: &[u8],
) -> bool {
    let mut hdr = [0u8; 24];
    hdr[0] = tag;
    hdr[1] = flags;
    hdr[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    hdr[8..16].copy_from_slice(&time_pos.to_le_bytes());
    hdr[16..24].copy_from_slice(&duration.to_le_bytes());
    if out.write_all(&hdr).is_err() {
        return false;
    }
    if !payload.is_empty() && out.write_all(payload).is_err() {
        return false;
    }
    out.flush().is_ok()
}

fn set_opt(api: &LibMpvApi, mpv: *mut MpvHandle, key: &CStr, val: &CStr) {
    unsafe {
        let _ = (api.mpv_set_option_string)(mpv, key.as_ptr(), val.as_ptr());
    }
}

/// Entrypoint invoked by `steam-rust --video-worker <url> <muted_0_or_1>`.
pub fn run_video_worker_process(url: &str, start_muted: bool) {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    let Some(api) = load_libmpv() else {
        let _ = write_packet(&mut out, PKT_ERROR, 0, 0.0, 0.0, b"libmpv.so.2 not found");
        return;
    };

    // libmpv mandates LC_NUMERIC="C" before mpv_create() (essential on European locales like de_CH)
    #[cfg(target_os = "linux")]
    unsafe {
        let _ = setlocale(LC_NUMERIC, c"C".as_ptr());
    }

    let mpv = unsafe { (api.mpv_create)() };
    if mpv.is_null() {
        let _ = write_packet(&mut out, PKT_ERROR, 0, 0.0, 0.0, b"mpv_create failed");
        return;
    }

    // Ultra-lean streaming profile (~70-76 MB isolated PSS; 0 MB left when process exits)
    set_opt(api, mpv, c"vo", c"libmpv");
    set_opt(api, mpv, c"hwdec", c"no");
    set_opt(api, mpv, c"vd-lavc-threads", c"1");
    set_opt(api, mpv, c"vd-lavc-dr", c"no");
    set_opt(api, mpv, c"cache", c"no");
    set_opt(api, mpv, c"demuxer-max-bytes", c"512KiB");
    set_opt(api, mpv, c"demuxer-max-back-bytes", c"128KiB");
    set_opt(api, mpv, c"demuxer-readahead-secs", c"1");
    set_opt(api, mpv, c"hls-bitrate", c"1500000");
    set_opt(api, mpv, c"audio-buffer", c"0.1");
    set_opt(api, mpv, c"audio-channels", c"stereo");
    set_opt(api, mpv, c"sub", c"no");
    set_opt(api, mpv, c"config", c"no");
    set_opt(api, mpv, c"load-scripts", c"no");
    set_opt(api, mpv, c"osc", c"no");
    set_opt(api, mpv, c"osd-level", c"0");
    set_opt(api, mpv, c"terminal", c"no");
    set_opt(api, mpv, c"ytdl", c"no");
    set_opt(api, mpv, c"audio-display", c"no");
    set_opt(api, mpv, c"sws-fast", c"yes");
    set_opt(api, mpv, c"loop-file", c"inf");
    set_opt(
        api,
        mpv,
        c"mute",
        if start_muted { c"yes" } else { c"no" },
    );
    set_opt(api, mpv, c"user-agent", c"vapor/0.2");

    let init_rc = unsafe { (api.mpv_initialize)(mpv) };
    if init_rc < 0 {
        unsafe { (api.mpv_terminate_destroy)(mpv) };
        let msg = format!("mpv_initialize failed ({init_rc})");
        let _ = write_packet(&mut out, PKT_ERROR, 0, 0.0, 0.0, msg.as_bytes());
        return;
    }

    let mut render_ctx: *mut MpvRenderContext = std::ptr::null_mut();
    let api_sw = c"sw";
    let mut init_params = [
        MpvRenderParam {
            param_type: MPV_RENDER_PARAM_API_TYPE,
            data: api_sw.as_ptr() as *mut c_void,
        },
        MpvRenderParam {
            param_type: MPV_RENDER_PARAM_INVALID,
            data: std::ptr::null_mut(),
        },
    ];
    let rc = unsafe { (api.mpv_render_context_create)(&mut render_ctx, mpv, init_params.as_mut_ptr()) };
    if rc < 0 || render_ctx.is_null() {
        unsafe { (api.mpv_terminate_destroy)(mpv) };
        let msg = format!("mpv_render_context_create failed ({rc})");
        let _ = write_packet(&mut out, PKT_ERROR, 0, 0.0, 0.0, msg.as_bytes());
        return;
    }

    let wake = Arc::new(WorkerWake {
        frame_dirty: AtomicBool::new(false),
        cmd_pending: AtomicBool::new(false),
        stop: AtomicBool::new(false),
        cmds: Mutex::new(Vec::new()),
        lock: Mutex::new(()),
        cv: Condvar::new(),
    });

    // Dedicated stdin command reader: EOF on parent death immediately sets `stop`!
    let stdin_wake = Arc::clone(&wake);
    let _ = thread::Builder::new().name("mpv-cmd-in".into()).spawn(move || {
        let stdin = std::io::stdin();
        for line in BufReader::new(stdin.lock()).lines().map_while(Result::ok) {
            let trimmed = line.trim().to_string();
            if trimmed == "stop" {
                stdin_wake.stop.store(true, Ordering::Release);
                if let Ok(_g) = stdin_wake.lock.lock() {
                    stdin_wake.cv.notify_one();
                }
                return;
            }
            if !trimmed.is_empty() {
                if let Ok(mut q) = stdin_wake.cmds.lock() {
                    q.push(trimmed);
                    stdin_wake.cmd_pending.store(true, Ordering::Release);
                }
                if let Ok(_g) = stdin_wake.lock.lock() {
                    stdin_wake.cv.notify_one();
                }
            }
        }
        stdin_wake.stop.store(true, Ordering::Release);
        if let Ok(_g) = stdin_wake.lock.lock() {
            stdin_wake.cv.notify_one();
        }
    });

    let cb_ptr = Arc::as_ptr(&wake) as *mut c_void;
    unsafe {
        (api.mpv_render_context_set_update_callback)(render_ctx, on_worker_mpv_update, cb_ptr);
    }

    if let Ok(c_url) = CString::new(url) {
        let cmd_ptrs = [c"loadfile".as_ptr(), c_url.as_ptr(), std::ptr::null()];
        unsafe {
            let _ = (api.mpv_command)(mpv, cmd_ptrs.as_ptr());
        }
    }

    let mut sw_size: [c_int; 2] = [VIDEO_W as c_int, VIDEO_H as c_int];
    let sw_fmt = c"rgba";
    let mut sw_stride: usize = (VIDEO_W as usize) * 4;
    let mut non_block: c_int = 0;
    let mut frame_buf = vec![0u8; (VIDEO_W as usize) * (VIDEO_H as usize) * 4];
    let mut has_frame = false;
    let mut time_pos: f64 = 0.0;
    let mut duration: f64 = 0.0;
    let mut paused: c_int = 0;
    let mut muted: c_int = if start_muted { 1 } else { 0 };
    let mut last_render = Instant::now() - Duration::from_millis(40);
    let mut last_status = Instant::now() - Duration::from_millis(250);

    while !wake.stop.load(Ordering::Acquire) {
        let cmds: Vec<String> = wake
            .cmds
            .lock()
            .map(|mut q| {
                let out = std::mem::take(&mut *q);
                wake.cmd_pending.store(false, Ordering::Release);
                out
            })
            .unwrap_or_default();
        for c in cmds {
            if c == "pause" {
                let mut p: c_int = 0;
                unsafe {
                    let _ = (api.mpv_get_property)(
                        mpv,
                        c"pause".as_ptr(),
                        MPV_FORMAT_FLAG,
                        (&mut p as *mut c_int).cast(),
                    );
                    let mut next: c_int = if p == 0 { 1 } else { 0 };
                    let _ = (api.mpv_set_property)(
                        mpv,
                        c"pause".as_ptr(),
                        MPV_FORMAT_FLAG,
                        (&mut next as *mut c_int).cast(),
                    );
                    paused = next;
                }
            } else if c == "mute" {
                let mut m: c_int = 0;
                unsafe {
                    let _ = (api.mpv_get_property)(
                        mpv,
                        c"mute".as_ptr(),
                        MPV_FORMAT_FLAG,
                        (&mut m as *mut c_int).cast(),
                    );
                    let mut next: c_int = if m == 0 { 1 } else { 0 };
                    let _ = (api.mpv_set_property)(
                        mpv,
                        c"mute".as_ptr(),
                        MPV_FORMAT_FLAG,
                        (&mut next as *mut c_int).cast(),
                    );
                    muted = next;
                }
            } else if let Some(rest) = c.strip_prefix("seek ") {
                if let Ok(d_str) = CString::new(rest.trim()) {
                    let cmd_ptrs = [
                        c"seek".as_ptr(),
                        d_str.as_ptr(),
                        c"relative".as_ptr(),
                        std::ptr::null(),
                    ];
                    unsafe {
                        let _ = (api.mpv_command)(mpv, cmd_ptrs.as_ptr());
                    }
                }
            }
        }

        loop {
            let ev = unsafe { (api.mpv_wait_event)(mpv, 0.0) };
            if ev.is_null() {
                break;
            }
            let ev_id = unsafe { (*ev).event_id };
            if ev_id == 0 {
                break;
            }
            if ev_id == 1 {
                wake.stop.store(true, Ordering::Release);
                break;
            }
        }
        if wake.stop.load(Ordering::Acquire) {
            break;
        }

        if last_status.elapsed() >= Duration::from_millis(200) {
            unsafe {
                let _ = (api.mpv_get_property)(
                    mpv,
                    c"time-pos".as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    (&mut time_pos as *mut f64).cast(),
                );
                let _ = (api.mpv_get_property)(
                    mpv,
                    c"duration".as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    (&mut duration as *mut f64).cast(),
                );
                let _ = (api.mpv_get_property)(
                    mpv,
                    c"pause".as_ptr(),
                    MPV_FORMAT_FLAG,
                    (&mut paused as *mut c_int).cast(),
                );
                let _ = (api.mpv_get_property)(
                    mpv,
                    c"mute".as_ptr(),
                    MPV_FORMAT_FLAG,
                    (&mut muted as *mut c_int).cast(),
                );
            }
            let flags = (if has_frame { 1 } else { 0 })
                | (if paused != 0 { 2 } else { 0 })
                | (if muted != 0 { 4 } else { 0 });
            if !write_packet(&mut out, PKT_STATUS, flags, time_pos.max(0.0), duration.max(0.0), &[]) {
                break;
            }
            last_status = Instant::now();
        }

        if last_render.elapsed() >= Duration::from_millis(30)
            && wake.frame_dirty.swap(false, Ordering::AcqRel)
        {
            let uflags = unsafe { (api.mpv_render_context_update)(render_ctx) };
            if (uflags & MPV_RENDER_UPDATE_FRAME) != 0 {
                let mut render_params = [
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_SW_SIZE,
                        data: sw_size.as_mut_ptr().cast(),
                    },
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_SW_FORMAT,
                        data: sw_fmt.as_ptr() as *mut c_void,
                    },
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_SW_STRIDE,
                        data: (&mut sw_stride as *mut usize).cast(),
                    },
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_SW_POINTER,
                        data: frame_buf.as_mut_ptr().cast(),
                    },
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                        data: (&mut non_block as *mut c_int).cast(),
                    },
                    MpvRenderParam {
                        param_type: MPV_RENDER_PARAM_INVALID,
                        data: std::ptr::null_mut(),
                    },
                ];
                let rrc = unsafe {
                    (api.mpv_render_context_render)(render_ctx, render_params.as_mut_ptr())
                };
                if rrc >= 0 {
                    if !has_frame {
                        has_frame = true;
                        crate::art::release_freed_heap_to_os();
                    }
                    let flags = 1
                        | (if paused != 0 { 2 } else { 0 })
                        | (if muted != 0 { 4 } else { 0 });
                    if !write_packet(
                        &mut out,
                        PKT_FRAME,
                        flags,
                        time_pos.max(0.0),
                        duration.max(0.0),
                        &frame_buf,
                    ) {
                        break;
                    }
                    last_render = Instant::now();
                }
            }
        }

        if let Ok(g) = wake.lock.lock() {
            if !wake.stop.load(Ordering::Acquire)
                && !wake.frame_dirty.load(Ordering::Acquire)
                && !wake.cmd_pending.load(Ordering::Acquire)
            {
                let _ = wake.cv.wait_timeout(g, Duration::from_millis(40));
            }
        }
    }

    unsafe {
        (api.mpv_render_context_free)(render_ctx);
        (api.mpv_terminate_destroy)(mpv);
    }
}
