mod login;
use minifb::{ScaleMode, Window, WindowOptions};
use phoenix_voice::{
    audio::{
        AudioControl,
        device::{AudioEngine, PlaybackSink},
    },
    codec::Codec,
    connection::{self, AudioOut, VideoOut, VideoView, VoiceConfig, VoiceConnection, VoiceEvent},
    gateway::VoiceConnectInfo,
    media::{
        AudioDecoder, AudioEncoder, VideoFrame,
        camera::{Camera, Input},
        desktop::Capture,
        ffmpeg::{self, FfmpegDecoder},
        opus::{OpusDecoder, OpusEncoder},
    },
};
use std::{
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

type Sink = Arc<Mutex<Option<PlaybackSink>>>;
#[test]
fn voice_tls_provider() {
    let _ = rustls::ClientConfig::builder();
}

#[test]
#[ignore = "opens a public TLS WebSocket without signing in"]
fn public_media_websocket() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let open = tokio_tungstenite::connect_async("wss://gateway.discord.gg/?v=10&encoding=json");
        let (mut socket, reply) = tokio::time::timeout(Duration::from_secs(10), open)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reply.status().as_u16(), 101);
        socket.close(None).await.unwrap();
    });
}
type Picture = Arc<Mutex<Option<VideoFrame>>>;

// Synchronous FFI. Blood owns both buffers for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bm_avatar(
    data: *const u8,
    len: usize,
    out: *mut u8,
    capacity: usize,
) -> u32 {
    if data.is_null() || out.is_null() || !(24..=524288).contains(&len) || capacity != 64 * 64 * 4 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return 0;
    }
    for pos in [16, 20] {
        let dim = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap());
        if !(1..=512).contains(&dim) {
            return 0;
        }
    }
    let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) else {
        return 0;
    };
    let mut rgba = img
        .resize_exact(64, 64, image::imageops::FilterType::Triangle)
        .into_rgba8();
    for (x, y, p) in rgba.enumerate_pixels_mut() {
        let d = ((x as f32 - 31.5).powi(2) + (y as f32 - 31.5).powi(2)).sqrt();
        p[3] = (p[3] as f32 * (32.0 - d).clamp(0.0, 1.0)) as u8;
    }
    unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), out, capacity) };
    1
}
struct Call {
    conn: VoiceConnection,
    events: UnboundedReceiver<VoiceEvent>,
    owner: u64,
    tx: UnboundedSender<AudioOut>,
    ctl: Arc<AudioControl>,
    engine: Option<AudioEngine>,
    sink: Sink,
    connected: bool,
    encrypted: bool,
    cam: Option<Camera>,
    decoder: Option<(Codec, FfmpegDecoder)>,
    closed: Arc<AtomicBool>,
    view: Option<Arc<Mutex<Picture>>>,
    started: Instant,
}
static CALLS: Mutex<[Option<Call>; 3]> = Mutex::new([None, None, None]);
static LAST_FAILURE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
pub extern "C" fn bm_error() -> u32 {
    LAST_FAILURE.load(SeqCst)
}
// Keep only a category or a Discord close code. Never publish raw server text.
fn failure_code(reason: &str) -> u32 {
    if let Some(value) = reason
        .strip_prefix("gateway closed (code Some(")
        .and_then(|tail| tail.split_once(')'))
        .and_then(|(code, _)| code.parse::<u32>().ok())
        .filter(|n| (4000..5000).contains(n))
    {
        return value;
    }
    match reason.split(':').next().unwrap_or("") {
        "websocket" => 1,
        "timed out" => 2,
        "io" => 3,
        "crypto failure" | "mls" => 4,
        _ if reason.ends_with("gateway task ended") => 5,
        _ => 0,
    }
}
static WAKE: Condvar = Condvar::new();
static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
impl Drop for Call {
    fn drop(&mut self) {
        self.closed.store(true, SeqCst);
        self.ctl.set_muted(true);
        self.conn.video(VideoOut::Stop);
        self.conn.close();
        if let Some(cam) = self.cam.take() {
            cam.stop()
        }
        if let Some(audio) = self.engine.take() {
            audio.stop()
        }
    }
}
fn viewer(source: Arc<Mutex<Picture>>, closed: Arc<AtomicBool>) -> u64 {
    let Ok(mut win) = Window::new(
        "BloodCord • Live",
        960,
        540,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..Default::default()
        },
    ) else {
        return 0;
    };
    win.set_target_fps(30);
    let mut rendered = 0;
    let mut pixels = Vec::new();
    while !closed.load(SeqCst) && win.is_open() {
        let frame = source.lock().unwrap().lock().unwrap().take();
        if let Some(f) = frame {
            pixels.clear();
            pixels.extend(
                f.data
                    .chunks_exact(4)
                    .map(|p| u32::from_le_bytes(p.try_into().unwrap())),
            );
            if win
                .update_with_buffer(&pixels, f.width as usize, f.height as usize)
                .is_err()
            {
                break;
            }
            rendered += 1;
        } else {
            win.update()
        }
    }
    rendered
}
impl Call {
    fn audio(&mut self, mute: bool, deaf: bool) -> bool {
        if self.engine.is_none() || self.ctl.muted() != mute {
            self.ctl.set_muted(true);
            if let Some(old) = self.engine.take() {
                old.stop()
            }
            self.ctl.set_input_detected(None);
            let input = mute.then(|| "bloody:listen-only".to_owned());
            let Ok(audio) = AudioEngine::start(self.ctl.clone(), input, None, self.tx.clone())
            else {
                return false;
            };
            *self.sink.lock().unwrap() = Some(audio.sink());
            self.engine = Some(audio);
            if !mute && self.ctl.input_detected() == Some(false) {
                return false;
            }
        }
        self.ctl.set_muted(mute);
        self.ctl.set_deafened(deaf);
        true
    }
    fn pump(&mut self, i: usize) -> bool {
        if self.closed.load(SeqCst) || self.cam.as_ref().is_some_and(Camera::finished) {
            return false;
        }
        for _ in 0..96 {
            let e = match self.events.try_recv() {
                Ok(e) => e,
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(_) => {
                    if i == 0 {
                        LAST_FAILURE.store(5, SeqCst);
                    }
                    return false;
                }
            };
            match e {
                VoiceEvent::Connected { .. } => {
                    self.connected = true;
                    if i == 2 {
                        self.conn.set_view(VideoView::Stream {
                            width: 1280,
                            height: 720,
                            zoom: 1.0,
                        });
                        self.conn.request_keyframe(self.owner);
                    }
                }
                VoiceEvent::Encryption { e2ee, .. } => {
                    if !e2ee {
                        if i == 0 {
                            LAST_FAILURE.store(4, SeqCst);
                        }
                        return false;
                    }
                    self.encrypted = true
                }
                VoiceEvent::Reconnecting => {
                    if i == 0 {
                        LAST_FAILURE.store(6, SeqCst);
                    }
                    return false;
                }
                VoiceEvent::Disconnected { reason, .. } => {
                    if i == 0 {
                        LAST_FAILURE.store(failure_code(&reason), SeqCst);
                    }
                    return false;
                }
                VoiceEvent::Video {
                    user_id,
                    codec,
                    keyframe,
                    frame,
                    ..
                } if i == 2 && user_id == self.owner => {
                    if self.decoder.as_ref().is_none_or(|(c, _)| *c != codec) {
                        if !keyframe {
                            self.conn.request_keyframe(user_id);
                            continue;
                        }
                        let Ok(dec) = FfmpegDecoder::spawn_with(codec, (1280, 720), None) else {
                            return false;
                        };
                        if let Some(source) = &self.view {
                            *source.lock().unwrap() = dec.latest.clone()
                        } else {
                            let source = Arc::new(Mutex::new(dec.latest.clone()));
                            self.view = Some(source.clone());
                            let closed = self.closed.clone();
                            thread::spawn(move || {
                                viewer(source, closed.clone());
                                closed.store(true, SeqCst)
                            });
                        }
                        self.decoder = Some((codec, dec));
                    }
                    if self.decoder.as_mut().unwrap().1.try_push(&frame).is_err() {
                        return false;
                    }
                }
                _ => (),
            }
        }
        if !self.connected {
            return self.started.elapsed() < Duration::from_secs(30);
        }
        // Expire consent if no encrypted stream forms shortly after confirmation.
        if i == 1 && self.cam.is_none() && self.started.elapsed() > Duration::from_secs(30) {
            return false;
        }
        if i == 1 && self.encrypted && self.cam.is_none() {
            let Some((id, _, _)) = Capture::list(false).ok().and_then(|list| {
                list.into_iter().find(
                    |(_, _, c)| matches!(c,Capture::Monitor(m) if m.is_primary().unwrap_or(false)),
                )
            }) else {
                return false;
            };
            let out = self.conn.clone();
            self.conn.video(VideoOut::Start {
                width: 1280,
                height: 720,
                fps: 20,
                bitrate: 2000000,
            });
            let Ok(cam) = Camera::start_with(
                Input::Selected(id),
                1280,
                720,
                20,
                2000000,
                true,
                move |f| out.video(VideoOut::Frame(f)),
            ) else {
                return false;
            };
            self.conn.forward_keyframe_requests(cam.keyframe_flag());
            self.cam = Some(cam)
        }
        true
    }
}
fn worker() {
    loop {
        thread::sleep(Duration::from_millis(16));
        let mut calls = CALLS.lock().unwrap();
        while calls[0].is_none() {
            calls = WAKE.wait(calls).unwrap();
        }
        for i in 0..3 {
            if calls[i].as_mut().is_some_and(|c| !c.pump(i)) {
                calls[i] = None;
                if i == 0 {
                    calls[1] = None;
                    calls[2] = None;
                }
            }
        }
    }
}
unsafe fn string(p: *const u8, n: usize) -> Option<String> {
    if n == 0 || n > 8192 || p.is_null() {
        return None;
    }
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, n) })
        .ok()
        .map(str::to_owned)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bm_start(
    slot: u32,
    channel: u64,
    server: u64,
    me: u64,
    owner: u64,
    ep: *const u8,
    ne: usize,
    sp: *const u8,
    ns: usize,
    tp: *const u8,
    nt: usize,
) -> u32 {
    let i = slot as usize;
    if i == 0 {
        LAST_FAILURE.store(0, SeqCst);
    }
    if i > 3 || channel == 0 || server == 0 || me == 0 || owner == 0 {
        return 0;
    }
    let (Some(endpoint), Some(session_id), Some(token)) = (
        unsafe { string(ep, ne) },
        unsafe { string(sp, ns) },
        unsafe { string(tp, nt) },
    ) else {
        return 0;
    };
    let Some(endpoint) = voice_authority(&endpoint) else {
        if i == 0 {
            LAST_FAILURE.store(
                if endpoint.contains('@') { 11 }
                else if endpoint.contains("://") && !endpoint.to_ascii_lowercase().starts_with("wss://") && !endpoint.to_ascii_lowercase().starts_with("https://") { 12 }
                else if endpoint.trim_end_matches('/').split_once("://").map_or(endpoint.as_str(), |(_,tail)| tail).split('?').next().unwrap_or("").trim_end_matches('/').contains('/') {
                    9
                } else if endpoint.contains(".discord.media") || endpoint.contains(".discord.gg") {
                    10
                } else {
                    7
                },
                SeqCst,
            );
        }
        return 0;
    };
    // Slot 3 exercises the full ABI with fixture data, without opening a socket or device.
    if i == 3 {
        return (session_id == "test-session" && token == "test-token") as u32;
    }
    let mut calls = CALLS.lock().unwrap();
    if calls[i].is_some() || i != 0 && !calls[0].as_ref().is_some_and(|c| c.connected) {
        return 0;
    }
    let rt = RT.get_or_init(|| {
        thread::spawn(worker);
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
    });
    let _guard = rt.enter();
    let (tx, rx) = mpsc::unbounded_channel();
    let sink: Sink = if i == 0 {
        Default::default()
    } else {
        calls[0].as_ref().unwrap().sink.clone()
    };
    let output = sink.clone();
    let info = VoiceConnectInfo {
        endpoint,
        server_id: server.to_string(),
        user_id: me.to_string(),
        session_id,
        token,
        max_dave_protocol_version: phoenix_voice::dave::MAX_PROTOCOL_VERSION,
        stream: i != 0,
    };
    let (conn, events) = connection::connect(
        VoiceConfig {
            info,
            channel_id: channel,
            user_id: me,
            persistent_key: None,
        },
        rx,
        Box::new(move |mut a| {
            if i == 1 {
                return;
            }
            if i == 2 {
                a.user_id = owner | (1 << 63)
            }
            if let Some(s) = output.lock().unwrap().as_ref() {
                s.push(a)
            }
        }),
    );
    let mut call = Call {
        conn,
        events,
        owner,
        tx,
        ctl: Default::default(),
        engine: None,
        sink,
        connected: false,
        encrypted: false,
        cam: None,
        decoder: None,
        closed: Default::default(),
        view: None,
        started: Instant::now(),
    };
    if i == 0 && !call.audio(true, false) {
        LAST_FAILURE.store(8, SeqCst);
        return 0;
    }
    calls[i] = Some(call);
    WAKE.notify_one();
    1
}
fn voice_authority(raw: &str) -> Option<String> {
    let text = raw.trim().to_ascii_lowercase();
    let text = text.strip_prefix("wss://").or_else(|| text.strip_prefix("https://")).or_else(|| text.strip_prefix("//")).unwrap_or(&text);
    // Phoenix constructs its own versioned root path. Only accept root URLs.
    let bare = text.split_once("/?").map_or(text, |(left, _)| left);
    let bare = bare.split_once('?').map_or(bare, |(left, _)| left);
    let authority = bare.trim_end_matches('/').to_owned();
    let authority = if let Some((name, port)) = authority.split_once(':') {
        format!("{}:{}", name.trim_end_matches('.'), port)
    } else {
        authority.trim_end_matches('.').to_owned()
    };
    let host = if let Some((host, port)) = authority.split_once(':') {
        if !port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<u16>().ok()? == 0 {
            return None;
        }
        host
    } else {
        authority.as_str()
    };
    if !(host.ends_with(".discord.media") || host.ends_with(".discord.gg"))
        || !host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(authority)
}
#[test]
fn voice_endpoint_formats() {
    assert_eq!(
        voice_authority("wss://a.discord.media:443/").as_deref(),
        Some("a.discord.media:443")
    );
    assert!(voice_authority("a.discord.media:8443").is_some());
    assert_eq!(
        voice_authority(" WSS://TEST.discord.media.:443/?v=8 ").as_deref(),
        Some("test.discord.media:443")
    );
    assert_eq!(voice_authority("https://a.discord.media:443/").as_deref(), Some("a.discord.media:443"));
    for bad in [
        "a.discord.media:0",
        "a.discord.media:443@other.com",
        "a.discord.media.example.com",
        "a.discord.gg/redirect",
        "ws://a.discord.gg",
    ] {
        assert!(voice_authority(bad).is_none());
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn bm_stop(i: u32) -> u32 {
    let mut calls = CALLS.lock().unwrap();
    if i == 0 {
        *calls = [None, None, None]
    } else if i < 3 {
        calls[i as usize] = None
    }
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn bm_status(i: u32) -> u32 {
    let calls = CALLS.lock().unwrap();
    let Some(Some(c)) = calls.get(i as usize) else {
        return 0;
    };
    if !c.connected {
        1
    } else if !c.encrypted {
        2
    } else if i == 2 && c.view.is_none() {
        3
    } else {
        4
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn bm_audio(mute: u32, deaf: u32) -> u32 {
    let mut calls = CALLS.lock().unwrap();
    let Some(c) = calls[0].as_mut() else { return 0 };
    if !c.connected || !c.encrypted && mute == 0 {
        return 0;
    }
    c.audio(mute != 0 || deaf != 0, deaf != 0) as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn bm_check() -> u32 {
    let Ok(mut enc) = OpusEncoder::new(false, 64000) else {
        return 1;
    };
    let Ok(mut dec) = OpusDecoder::new(false) else {
        return 2;
    };
    let Ok(pkt) = enc.encode(&[0; 960]) else {
        return 3;
    };
    if dec.decode(Some(&pkt)).map(|p| p.len()).ok() != Some(960) {
        return 4;
    }
    let Some(frames) = ffmpeg::synthetic_frames(Codec::H264, "testsrc2=size=160x90:rate=15", 40)
    else {
        return 5;
    };
    let Ok(mut d) = FfmpegDecoder::spawn_with(Codec::H264, (1280, 720), None) else {
        return 6;
    };
    for f in frames {
        let _ = d.try_push(&f);
        thread::sleep(Duration::from_millis(15));
    }
    for _ in 0..100 {
        if d.latest
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|f| f.data.len() == (f.width * f.height * 4) as usize && f.width > 0)
        {
            return check_encoder();
        }
        thread::sleep(Duration::from_millis(25));
    }
    7
}

// No desktop enumeration, device, network, or viewer is used in this test.
fn check_encoder() -> u32 {
    let Ok(mut decoder) = FfmpegDecoder::spawn_with(Codec::H264, (1280, 720), None) else {
        return 8;
    };
    let latest = decoder.latest.clone();
    let Ok(camera) = Camera::start_with(
        Input::TestPattern,
        640,
        360,
        20,
        900000,
        true,
        move |packet| {
            let _ = decoder.try_push(&packet.data);
        },
    ) else {
        return 9;
    };
    let until = Instant::now() + Duration::from_secs(6);
    while Instant::now() < until {
        if latest
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|f| f.data.windows(2).any(|p| p[0] != p[1]))
        {
            camera.stop();
            return 0;
        }
        thread::sleep(Duration::from_millis(30));
    }
    camera.stop();
    10
}

// Run explicitly from a test executable placed alongside media/bin.
#[test]
#[ignore = "opens a native window for four seconds"]
fn live_pattern_viewer() {
    let mut decoder = FfmpegDecoder::spawn_with(Codec::H264, (1280, 720), None).unwrap();
    let source = Arc::new(Mutex::new(decoder.latest.clone()));
    let camera = Camera::start_with(
        Input::TestPattern,
        640,
        360,
        20,
        900000,
        true,
        move |packet| {
            let _ = decoder.try_push(&packet.data);
        },
    )
    .unwrap();
    let closed = Arc::new(AtomicBool::new(false));
    let signal = closed.clone();
    let timer = thread::spawn(move || {
        thread::sleep(Duration::from_secs(4));
        signal.store(true, SeqCst);
    });
    let frames = viewer(source, closed);
    camera.stop();
    timer.join().unwrap();
    println!("Rendered {frames} generated frames");
    assert!(frames >= 10);
}
