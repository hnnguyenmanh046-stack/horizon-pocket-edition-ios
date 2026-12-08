//! The sound card: the microphone feeds 48 kHz mono samples to the mic
//! thread, the speakers pull from the mixer. cpal's streams live on a thread
//! of their own, as they aren't `Send` everywhere.
use crate::mix::{Mixer, Resampler};
use crate::opus::SAMPLE_RATE;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Microphone samples waiting for the mic thread; a second at most.
#[derive(Default)]
pub struct MicQueue {
    pub samples: Mutex<VecDeque<f32>>,
    pub ready: Condvar,
}

impl MicQueue {
    pub fn push(&self, samples: &[f32]) {
        let mut q = self.samples.lock().unwrap();
        q.extend(samples);
        let excess = q.len().saturating_sub(SAMPLE_RATE as usize);
        q.drain(..excess);
        drop(q);
        self.ready.notify_one();
    }
}

/// What opened, for the HUD and `/vc status`.
#[derive(Clone, Debug)]
pub struct Devices {
    pub input: Result<String, String>,
    pub output: Result<String, String>,
}

impl Default for Devices {
    fn default() -> Self {
        Self { input: Err("not open".into()), output: Err("not open".into()) }
    }
}

pub struct AudioIo {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AudioIo {
    pub fn start(mixer: Arc<Mutex<Mixer>>, mic: Arc<MicQueue>, devices: Arc<Mutex<Devices>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("voicechat-audio".into())
            .spawn(move || {
                let host = cpal::default_host();
                eprintln!("voicechat: audio thread: opening the output");
                let (output, out_info) = match open_output(&host, mixer) {
                    Ok((s, name)) => {
                        eprintln!("voicechat: audio thread: output ok ({name})");
                        (Some(s), Ok(name))
                    }
                    Err(e) => {
                        eprintln!("voicechat: audio thread: output failed: {e}");
                        (None, Err(e))
                    }
                };
                eprintln!("voicechat: audio thread: opening the input (microphone)");
                let (mut input, mut in_info) = match open_input(&host, mic.clone()) {
                    Ok((s, name)) => {
                        eprintln!("voicechat: audio thread: input ok ({name})");
                        (Some(s), Ok(name))
                    }
                    Err(e) => {
                        eprintln!("voicechat: audio thread: input failed: {e}");
                        (None, Err(e))
                    }
                };
                eprintln!("voicechat: audio thread: streams settled");
                *devices.lock().unwrap() =
                    Devices { input: in_info.clone(), output: out_info.clone() };
                // A session that became ready after this thread started (the
                // switch flipped mid-join), or a permission answered late,
                // deserves more tries: the input is reopened up to five
                // times, two seconds apart, while it has no stream.
                let mut tries = 0;
                while !flag.load(Ordering::Relaxed) {
                    if input.is_none() && tries < 5 && session_ready() {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(2000));
                        if flag.load(Ordering::Relaxed) {
                            break;
                        }
                        eprintln!("voicechat: audio thread: retrying the input ({tries})");
                        match open_input(&host, mic.clone()) {
                            Ok((s, name)) => {
                                eprintln!("voicechat: audio thread: input ok ({name})");
                                in_info = Ok(name);
                                input = Some(s);
                            }
                            Err(e) => {
                                eprintln!("voicechat: audio thread: input failed: {e}");
                                in_info = Err(e);
                            }
                        }
                        *devices.lock().unwrap() =
                            Devices { input: in_info.clone(), output: out_info.clone() };
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                drop(input);
                drop(output);
            })
            .ok();
        Self { stop, thread }
    }
}

impl Drop for AudioIo {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The device's config at 48 kHz when it offers one, else its own rate (the
/// mixers resample either way): iOS names none of the desktop's rates, and
/// each device's microphone differs, so nothing is refused for its rate.
fn choose(
    configs: Vec<cpal::SupportedStreamConfigRange>,
    default: Option<SupportedStreamConfig>,
) -> Option<SupportedStreamConfig> {
    let usable = |f: SampleFormat| matches!(f, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32 | SampleFormat::U16);
    let mut best: Vec<_> = configs.into_iter().filter(|c| usable(c.sample_format())).collect();
    // Fewer channels and float samples first.
    best.sort_by_key(|c| (c.channels(), c.sample_format() != SampleFormat::F32));
    // A range holding 48 kHz first, else the best one there is; the rate
    // asked of the device stays inside the range it named.
    let nearest = |c: &cpal::SupportedStreamConfigRange| {
        cpal::SampleRate(SAMPLE_RATE.clamp(c.min_sample_rate().0, c.max_sample_rate().0))
    };
    let at_48k = best
        .iter()
        .position(|c| c.min_sample_rate().0 <= SAMPLE_RATE && SAMPLE_RATE <= c.max_sample_rate().0);
    at_48k
        .or_else(|| (!best.is_empty()).then_some(0))
        .map(|i| {
            let c = best.swap_remove(i);
            c.with_sample_rate(nearest(&c))
        })
        .or(default.filter(|d| usable(d.sample_format())))
}

// iOS: the audio session is set once, on the game's main thread, before
// any audio runs: then the input devices exist when a server's voice
// starts. Done once — success or a recorded failure is final, so the
// frame hook can call this every frame for free.
#[cfg(target_os = "ios")]
static SESSION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Whether the session has been configured: the input stream is worth
/// opening or retrying.
#[cfg(target_os = "ios")]
pub fn session_ready() -> bool {
    SESSION.load(std::sync::atomic::Ordering::Relaxed) == 1
}

// The microphone permission's answer, from the request's callback only.
#[cfg(target_os = "ios")]
static GRANTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(target_os = "ios")]
unsafe extern "C" {
    // The class object every global block literal's isa points at.
    static _NSConcreteGlobalBlock: std::ffi::c_void;
}

// The ask takes an Objective-C block, which the plain FFI has no syntax
// for: a global block literal is built here by hand — the five fields the
// runtime reads, its invoke storing the answer.
#[cfg(target_os = "ios")]
#[repr(C)]
struct Block {
    isa: *mut std::ffi::c_void,
    flags: i32,
    reserved: i32,
    invoke: extern "C" fn(*mut Block, i32),
    descriptor: *const BlockDescriptor,
}

// The global permission block: immutable, and it only holds the runtime's own
// addresses (the isa and the descriptor) with a plain function pointer, so the
// threads that share it can read it safely.
unsafe impl Sync for Block {}

#[cfg(target_os = "ios")]
#[repr(C)]
struct BlockDescriptor {
    reserved: usize,
    size: usize,
    copy: Option<unsafe extern "C" fn(*mut Block, *mut Block)>,
    dispose: Option<unsafe extern "C" fn(*mut Block)>,
}

#[cfg(target_os = "ios")]
extern "C" fn permission_invoke(_block: *mut Block, granted: i32) {
    let answer = if granted != 0 { 2 } else { 1 };
    eprintln!("voicechat: microphone permission callback: granted={granted}");
    GRANTED.store(answer, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(target_os = "ios")]
static PERMISSION_DESCRIPTOR: BlockDescriptor = BlockDescriptor {
    reserved: 0,
    size: std::mem::size_of::<Block>(),
    copy: None,
    dispose: None,
};

#[cfg(target_os = "ios")]
static PERMISSION_BLOCK: Block = Block {
    isa: std::ptr::addr_of!(_NSConcreteGlobalBlock).cast_mut(),
    flags: 1 << 28,
    reserved: 0,
    invoke: permission_invoke,
    descriptor: &PERMISSION_DESCRIPTOR,
};

#[cfg(target_os = "ios")]
pub fn ensure_session_on_main() {
    use std::sync::atomic::Ordering;
    match SESSION.load(Ordering::Relaxed) {
        1 | 2 => return,
        _ => {}
    }
    eprintln!("voicechat: session: preparing on the main thread");
    let result = std::panic::catch_unwind(prepare_session);
    match result {
        Ok(Ok(())) => {
            SESSION.store(1, Ordering::Relaxed);
            eprintln!("voicechat: session: ready");
        }
        Ok(Err(error)) => {
            SESSION.store(2, Ordering::Relaxed);
            eprintln!("voicechat: the audio session: {error}");
        }
        Err(_) => {
            SESSION.store(2, Ordering::Relaxed);
            eprintln!("voicechat: session: prepare panicked");
        }
    }
}

// iOS: the audio session must allow recording before any input device
// lists itself. Plain objc FFI — no new crates.
#[cfg(target_os = "ios")]
fn prepare_session() -> Result<(), String> {
    use std::ffi::{c_char, c_void};
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *const c_char;
        fn objc_msgSend(receiver: *mut c_void, sel: *const c_char, ...) -> *mut c_void;
    }
    let string = |text: &[u8]| unsafe {
        objc_msgSend(
            objc_getClass(b"NSString\0".as_ptr() as *const c_char),
            sel_registerName(b"stringWithUTF8String:\0".as_ptr() as *const c_char),
            text.as_ptr() as *const c_char,
        )
    };
    unsafe {
        let session = objc_msgSend(
            objc_getClass(b"AVAudioSession\0".as_ptr() as *const c_char),
            sel_registerName(b"sharedInstance\0".as_ptr() as *const c_char),
        );
        if session.is_null() {
            return Err("no audio session".into());
        }
        let mut err: *mut c_void = std::ptr::null_mut();
        // PlayAndRecord + VoiceChat FIRST: the category stands even before
        // the microphone is granted, and cpal lists an input only once a
        // recording-capable session is active.
        eprintln!("voicechat: session: setCategory playandrecord/videochat");
        objc_msgSend(
            session,
            sel_registerName(b"setCategory:mode:options:error:\0".as_ptr() as *const c_char),
            string(b"playandrecord\0"),
            string(b"videochat\0"),
            0usize,
            &mut err as *mut *mut c_void,
        );
        if !err.is_null() {
            return Err("the audio session refuses recording".into());
        }
        eprintln!("voicechat: session: activating");
        objc_msgSend(
            session,
            sel_registerName(b"setActive:error:\0".as_ptr() as *const c_char),
            1usize,
            &mut err as *mut *mut c_void,
        );
        if !err.is_null() {
            return Err("the audio session refuses to start".into());
        }
        // Ask for the microphone: iOS shows its prompt when the answer is
        // undetermined, and fires the callback at once when the player has
        // already answered. The callback's BOOL is what is read — the
        // recordPermission code's raw values are not a contract.
        eprintln!("voicechat: session: asking for the microphone permission");
        objc_msgSend(
            session,
            sel_registerName(b"requestRecordPermission:\0".as_ptr() as *const c_char),
            &PERMISSION_BLOCK as *const Block as *mut c_void,
        );
        Ok(())
    }
}

fn open_output(host: &cpal::Host, mixer: Arc<Mutex<Mixer>>) -> Result<(Stream, String), String> {
    let device = host.default_output_device().ok_or("no speakers")?;
    let name = device.name().unwrap_or_else(|_| "speakers".into());
    let configs = device.supported_output_configs().map(|c| c.collect()).unwrap_or_default();
    let supported = choose(configs, device.default_output_config().ok()).ok_or("no usable speaker format")?;
    let config: StreamConfig = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => output::<f32>(&device, &config, mixer, |v| v),
        SampleFormat::I16 => output::<i16>(&device, &config, mixer, |v| (v * 32767.0) as i16),
        SampleFormat::I32 => output::<i32>(&device, &config, mixer, |v| (v as f64 * 2147483647.0) as i32),
        SampleFormat::U16 => output::<u16>(&device, &config, mixer, |v| ((v + 1.0) * 32767.5) as u16),
        _ => return Err("no usable speaker format".into()),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, name))
}

fn output<T: SizedSample + Send + 'static>(
    device: &cpal::Device,
    config: &StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    convert: fn(f32) -> T,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let rate = config.sample_rate.0;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let mut m = mixer.lock().unwrap();
                for frame in data.chunks_mut(channels) {
                    let [l, r] = m.sample(rate);
                    match frame.len() {
                        1 => frame[0] = convert((l + r) * 0.5),
                        _ => {
                            frame[0] = convert(l);
                            frame[1] = convert(r);
                            for s in &mut frame[2..] {
                                *s = convert(0.0);
                            }
                        }
                    }
                }
            },
            |e| eprintln!("voicechat: speaker error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

fn open_input(host: &cpal::Host, mic: Arc<MicQueue>) -> Result<(Stream, String), String> {
    // iOS keeps its microphone closed until the app's audio session says it
    // records. That session is set once on the game's main thread
    // (`ensure_session_on_main`, from the frame hook) — doing it here, on the
    // audio thread as a server's voice starts, took the app down.
    let device = host.default_input_device().ok_or("no microphone")?;
    eprintln!("voicechat: input: device found");
    let name = device.name().unwrap_or_else(|_| "microphone".into());
    let configs = device.supported_input_configs().map(|c| c.collect()).unwrap_or_default();
    let supported = choose(configs, device.default_input_config().ok()).ok_or("no usable microphone format")?;
    let config: StreamConfig = supported.config();
    eprintln!(
        "voicechat: input: format {} at {} Hz, {} channels",
        supported.sample_format(),
        config.sample_rate.0,
        config.channels,
    );
    let stream = match supported.sample_format() {
        SampleFormat::F32 => input::<f32>(&device, &config, mic, |v| v),
        SampleFormat::I16 => input::<i16>(&device, &config, mic, |v| v as f32 / 32768.0),
        SampleFormat::I32 => input::<i32>(&device, &config, mic, |v| (v as f64 / 2147483648.0) as f32),
        SampleFormat::U16 => input::<u16>(&device, &config, mic, |v| v as f32 / 32768.0 - 1.0),
        _ => return Err("no usable microphone format".into()),
    }?;
    eprintln!("voicechat: input: stream built");
    stream.play().map_err(|e| e.to_string())?;
    eprintln!("voicechat: input: playing");
    Ok((stream, name))
}

fn input<T: SizedSample + Send + 'static>(
    device: &cpal::Device,
    config: &StreamConfig,
    mic: Arc<MicQueue>,
    convert: fn(T) -> f32,
) -> Result<Stream, String> {
    let channels = config.channels as usize;
    let mut resampler = Resampler::new(config.sample_rate.0);
    let mut mono = Vec::new();
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                mono.clear();
                for frame in data.chunks(channels) {
                    let sum: f32 = frame.iter().map(|s| convert(*s)).sum();
                    resampler.push(sum / frame.len() as f32, &mut mono);
                }
                mic.push(&mono);
            },
            |e| eprintln!("voicechat: microphone error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
