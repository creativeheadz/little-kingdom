//! A tiny audio engine: synthesised chimes plus looping CC0 music, mixed on a background thread
//! and piped to the system's PCM player (PipeWire, PulseAudio or ALSA). If no player is found
//! the game simply stays silent.

use bevy::prelude::*;
use lewton::inside_ogg::OggStreamReader;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::TAU;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SAMPLE_RATE: u32 = 44_100;
const CHUNK_FRAMES: usize = 1024;

/// Every sound the toy can make. `Note` plays one step of a pentatonic scale, so any run of
/// notes sounds pleasant however a small child taps.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Tap,
    Sparkle,
    Pop,
    Boop,
    Whinny,
    Munch,
    Fanfare,
    Bell,
    Twinkle,
    Splash,
    Quack,
    Squeak,
    Boing,
    Flutter,
    Toot,
    Whoosh,
    Note(u8),
}

struct Voice {
    samples: Arc<Vec<i16>>,
    cursor: usize,
    gain: f32,
}

struct Shared {
    queue: Mutex<VecDeque<Voice>>,
    night: AtomicBool,
    stop: AtomicBool,
}

#[derive(Resource)]
pub struct Audio {
    shared: Arc<Shared>,
    bank: HashMap<Sfx, Arc<Vec<i16>>>,
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Audio {
    pub fn start(sounds_dir: &Path) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(VecDeque::new()),
            night: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });

        let mut bank = HashMap::new();
        bank.insert(Sfx::Tap, Arc::new(bell(1320.0, 0.09, 30.0, 0.35)));
        bank.insert(Sfx::Sparkle, Arc::new(arpeggio(&[2093.0, 2637.0, 3136.0, 4186.0], 0.07, 0.45, 0.30)));
        bank.insert(Sfx::Pop, Arc::new(slide(380.0, 980.0, 0.09, 0.55)));
        bank.insert(Sfx::Boop, Arc::new(slide(260.0, 190.0, 0.22, 0.40)));
        bank.insert(Sfx::Whinny, Arc::new(whinny()));
        bank.insert(Sfx::Munch, Arc::new(munch()));
        bank.insert(Sfx::Fanfare, Arc::new(arpeggio(&[523.25, 659.25, 783.99, 1046.5, 1318.5], 0.13, 1.1, 0.42)));
        bank.insert(Sfx::Bell, Arc::new(church_bell()));
        bank.insert(Sfx::Twinkle, Arc::new(arpeggio(&[1568.0, 2093.0, 1760.0], 0.16, 0.9, 0.22)));
        bank.insert(Sfx::Splash, Arc::new(rain_patter()));
        bank.insert(Sfx::Quack, Arc::new(quack()));
        bank.insert(Sfx::Squeak, Arc::new(squeak()));
        bank.insert(Sfx::Boing, Arc::new(boing()));
        bank.insert(Sfx::Flutter, Arc::new(arpeggio(&[1760.0, 2349.0, 2637.0, 3520.0], 0.045, 0.35, 0.24)));
        bank.insert(Sfx::Toot, Arc::new(toot()));
        bank.insert(Sfx::Whoosh, Arc::new(whoosh()));
        // C major pentatonic across two octaves
        let scale = [523.25, 587.33, 659.25, 783.99, 880.0, 1046.5, 1174.7, 1318.5];
        for (i, f) in scale.iter().enumerate() {
            bank.insert(Sfx::Note(i as u8), Arc::new(bell(*f, 0.9, 4.2, 0.45)));
        }

        let thread_shared = Arc::clone(&shared);
        let dir = sounds_dir.to_path_buf();
        std::thread::spawn(move || run_mixer(dir, thread_shared));

        Self { shared, bank }
    }

    pub fn play(&self, sfx: Sfx) {
        self.play_gain(sfx, 1.0);
    }

    pub fn play_gain(&self, sfx: Sfx, gain: f32) {
        let key = match sfx {
            Sfx::Note(n) => Sfx::Note(n % 8),
            other => other,
        };
        let Some(samples) = self.bank.get(&key) else {
            return;
        };
        if let Ok(mut q) = self.shared.queue.lock() {
            if q.len() < 24 {
                q.push_back(Voice {
                    samples: Arc::clone(samples),
                    cursor: 0,
                    gain: gain.clamp(0.0, 1.5),
                });
            }
        }
    }

    /// Daytime plays the cheerful tunes, night-time the lullaby.
    pub fn set_night(&self, night: bool) {
        self.shared.night.store(night, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------------------------
// Synthesis: everything is stereo, interleaved, 16-bit, 44.1 kHz
// ---------------------------------------------------------------------------------------------

fn push(out: &mut Vec<i16>, v: f32) {
    let s = (v.clamp(-1.0, 1.0) * 30_000.0) as i16;
    out.push(s);
    out.push(s);
}

/// A soft bell: a sine with two quiet overtones and an exponential fade.
fn bell(freq: f32, secs: f32, decay: f32, level: f32) -> Vec<i16> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.004).min(1.0);
        let env = attack * (-t * decay).exp();
        let v = (TAU * freq * t).sin()
            + 0.32 * (TAU * freq * 2.0 * t).sin()
            + 0.12 * (TAU * freq * 3.01 * t).sin();
        push(&mut out, v * env * level * 0.7);
    }
    out
}

/// Bell notes one after another, each ringing on over the next.
fn arpeggio(freqs: &[f32], step: f32, tail: f32, level: f32) -> Vec<i16> {
    let total = step * freqs.len() as f32 + tail;
    let n = (total * SAMPLE_RATE as f32) as usize;
    let mut mix = vec![0.0_f32; n];
    for (k, f) in freqs.iter().enumerate() {
        let start = (k as f32 * step * SAMPLE_RATE as f32) as usize;
        for i in start..n {
            let t = (i - start) as f32 / SAMPLE_RATE as f32;
            let env = (t / 0.004).min(1.0) * (-t * 5.0).exp();
            mix[i] += ((TAU * f * t).sin() + 0.3 * (TAU * f * 2.0 * t).sin()) * env;
        }
    }
    let mut out = Vec::with_capacity(n * 2);
    for v in mix {
        push(&mut out, v * level * 0.6);
    }
    out
}

/// A sine that glides from one pitch to another: pops and boops.
fn slide(from: f32, to: f32, secs: f32, level: f32) -> Vec<i16> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let f = from + (to - from) * k;
        phase += TAU * f / SAMPLE_RATE as f32;
        let env = (k / 0.05).min(1.0) * (1.0 - k).powf(1.4);
        push(&mut out, phase.sin() * env * level);
    }
    out
}

/// A friendly little whinny: a wobbling note that rises and falls.
fn whinny() -> Vec<i16> {
    let secs = 0.62_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let t = i as f32 / SAMPLE_RATE as f32;
        let contour = 760.0 + 520.0 * (k * std::f32::consts::PI).sin() - 260.0 * k;
        let wobble = 1.0 + 0.055 * (TAU * 17.0 * t).sin();
        phase += TAU * contour * wobble / SAMPLE_RATE as f32;
        let env = (k / 0.06).min(1.0) * (1.0 - k).powf(0.8);
        let v = phase.sin() + 0.35 * (phase * 2.0).sin() + 0.15 * (phase * 3.0).sin();
        push(&mut out, v * env * 0.30);
    }
    out
}

/// Two soft crunches.
fn munch() -> Vec<i16> {
    let secs = 0.42_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut seed = 0x2545_F491_u32;
    let mut low = 0.0_f32;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 9) as f32 / 4_194_304.0 - 1.0;
        low += (noise - low) * 0.18;
        let bite = |start: f32| {
            let d = t - start;
            if (0.0..0.13).contains(&d) { (1.0 - d / 0.13).powf(2.0) } else { 0.0 }
        };
        push(&mut out, low * (bite(0.0) + bite(0.2)) * 0.9);
    }
    out
}

/// The castle bell: a low note with slightly out-of-tune overtones and a long ring.
fn church_bell() -> Vec<i16> {
    let secs = 1.9_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.003).min(1.0) * (-t * 2.1).exp();
        let v = (TAU * 392.0 * t).sin()
            + 0.55 * (TAU * 392.0 * 2.01 * t).sin()
            + 0.30 * (TAU * 392.0 * 2.76 * t).sin()
            + 0.18 * (TAU * 392.0 * 5.4 * t).sin() * (-t * 6.0).exp();
        push(&mut out, v * env * 0.26);
    }
    out
}

/// A second of light rain: many tiny high plinks.
fn rain_patter() -> Vec<i16> {
    let secs = 1.6_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut mix = vec![0.0_f32; n];
    let mut seed = 0x9E37_79B9_u32;
    for _ in 0..46 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let start = ((seed >> 8) as usize) % (n - 3000);
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let f = 1500.0 + ((seed >> 10) % 2400) as f32;
        for i in 0..2600 {
            let t = i as f32 / SAMPLE_RATE as f32;
            mix[start + i] += (TAU * f * t).sin() * (-t * 70.0).exp() * 0.16;
        }
    }
    let mut out = Vec::with_capacity(n * 2);
    for v in mix {
        push(&mut out, v);
    }
    out
}

/// Two cheerful little duck quacks.
fn quack() -> Vec<i16> {
    let secs = 0.44_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let pulse = |start: f32| {
            let d = t - start;
            if (0.0..0.15).contains(&d) {
                let k = d / 0.15;
                ((k / 0.12).min(1.0) * (1.0 - k).powf(0.8), 620.0 - 180.0 * k + 90.0 * (k * std::f32::consts::PI).sin())
            } else {
                (0.0, 500.0)
            }
        };
        let (e1, f1) = pulse(0.0);
        let (e2, f2) = pulse(0.20);
        let (env, freq) = if e1 >= e2 { (e1, f1) } else { (e2, f2) };
        phase += TAU * freq / SAMPLE_RATE as f32;
        // Nasal duck harmonics
        let v = 0.55 * phase.sin() + 0.55 * (phase * 2.0).sin() + 0.35 * (phase * 3.0).sin() + 0.20 * (phase * 4.0).sin();
        push(&mut out, v * env * 0.24);
    }
    out
}

/// A tiny happy bunny squeak-chirp.
fn squeak() -> Vec<i16> {
    let secs = 0.22_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let f = 1050.0 + 950.0 * (k * std::f32::consts::PI).sin();
        phase += TAU * f / SAMPLE_RATE as f32;
        let env = (k / 0.10).min(1.0) * (1.0 - k).powf(1.1);
        let v = phase.sin() + 0.25 * (phase * 2.0).sin();
        push(&mut out, v * env * 0.34);
    }
    out
}

/// A springy mushroom boing.
fn boing() -> Vec<i16> {
    let secs = 0.48_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let t = i as f32 / SAMPLE_RATE as f32;
        let f = 220.0 + 340.0 * k + 85.0 * (TAU * 13.0 * t).sin() * (1.0 - k);
        phase += TAU * f / SAMPLE_RATE as f32;
        let env = (k / 0.04).min(1.0) * (1.0 - k).powf(1.2);
        let v = phase.sin() + 0.22 * (phase * 2.0).sin();
        push(&mut out, v * env * 0.42);
    }
    out
}

/// A friendly toy boat horn toot-toot.
fn toot() -> Vec<i16> {
    let secs = 0.56_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let note = |start: f32, dur: f32| {
            let d = t - start;
            if (0.0..dur).contains(&d) {
                (d / 0.02).min(1.0) * ((dur - d) / 0.04).min(1.0)
            } else {
                0.0
            }
        };
        let env = note(0.0, 0.17).max(note(0.24, 0.28));
        let f = 392.0; // warm G4
        let v = (TAU * f * t).sin()
            + 0.45 * (TAU * f * 2.0 * t).sin()
            + 0.25 * (TAU * f * 3.0 * t).sin()
            + 0.35 * (TAU * f * 1.25 * t).sin();
        push(&mut out, v * env * 0.24);
    }
    out
}

/// A soft breezy pinwheel whoosh with chimes.
fn whoosh() -> Vec<i16> {
    let secs = 0.45_f32;
    let n = (secs * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n * 2);
    let mut seed = 0x51A7_1234_u32;
    let mut low = 0.0_f32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let t = i as f32 / SAMPLE_RATE as f32;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 9) as f32 / 4_194_304.0 - 1.0;
        low += (noise - low) * 0.10;
        let env = (k * std::f32::consts::PI).sin().powf(1.2);
        let chime = (TAU * (784.0 + 520.0 * k) * t).sin() * 0.25;
        push(&mut out, (low * 0.55 + chime) * env * 0.55);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Mixer thread
// ---------------------------------------------------------------------------------------------

fn command_exists(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn spawn_pcm_sink() -> Option<Child> {
    let attempts: [(&str, Vec<&str>); 3] = [
        (
            "pw-cat",
            vec![
                "--playback", "--media-category", "Playback", "--media-role", "Game", "--rate",
                "44100", "--channels", "2", "--format", "s16", "--latency", "60ms", "-",
            ],
        ),
        (
            "pacat",
            vec![
                "--playback", "--client-name=Little Kingdom", "--rate=44100", "--channels=2",
                "--format=s16le", "--latency-msec=60",
            ],
        ),
        ("aplay", vec!["-q", "-f", "S16_LE", "-c", "2", "-r", "44100", "-"]),
    ];
    for (cmd, args) in attempts {
        if !command_exists(cmd) {
            continue;
        }
        if let Ok(child) = Command::new(cmd)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Some(child);
        }
    }
    None
}

fn decode_ogg(path: &Path) -> Option<Arc<Vec<i16>>> {
    let file = File::open(path).ok()?;
    let mut reader = OggStreamReader::new(file).ok()?;
    let channels = reader.ident_hdr.audio_channels as usize;
    if reader.ident_hdr.audio_sample_rate != SAMPLE_RATE || channels == 0 {
        return None;
    }
    let mut out: Vec<i16> = Vec::new();
    while let Ok(Some(pkt)) = reader.read_dec_packet_itl() {
        if channels == 2 {
            out.extend_from_slice(&pkt);
        } else {
            for frame in pkt.chunks_exact(channels) {
                out.push(frame[0]);
                out.push(frame[0]);
            }
        }
    }
    (out.len() >= 2).then(|| Arc::new(out))
}

fn run_mixer(sounds_dir: PathBuf, shared: Arc<Shared>) {
    let Some(mut sink) = spawn_pcm_sink() else {
        return;
    };
    let Some(mut stdin) = sink.stdin.take() else {
        return;
    };

    // Music is decoded here, off the main thread; the chimes work straight away.
    let day_files = ["music_minstrel_dance.ogg", "music_rejoicing.ogg", "music_market_day.ogg"];
    let mut day_tracks: Vec<Arc<Vec<i16>>> = Vec::new();
    let mut night_track: Option<Arc<Vec<i16>>> = None;
    let mut next_to_decode = 0usize;

    let mut voices: Vec<Voice> = Vec::new();
    let mut track_idx = 0usize;
    let mut cursor = 0usize;
    let mut night_cursor = 0usize;
    let mut night_mix = 0.0_f32;
    let mut bytes = vec![0u8; CHUNK_FRAMES * 4];
    let chunk = Duration::from_secs_f64(CHUNK_FRAMES as f64 / SAMPLE_RATE as f64);
    let mut deadline = Instant::now();

    while !shared.stop.load(Ordering::Relaxed) {
        // Decode one more file between chunks until all are loaded.
        if next_to_decode < day_files.len() {
            if let Some(t) = decode_ogg(&sounds_dir.join(day_files[next_to_decode])) {
                day_tracks.push(t);
            }
            next_to_decode += 1;
            deadline = Instant::now();
        } else if next_to_decode == day_files.len() {
            night_track = decode_ogg(&sounds_dir.join("music_rising_moon.ogg"));
            next_to_decode += 1;
            deadline = Instant::now();
        }

        if let Ok(mut q) = shared.queue.lock() {
            while let Some(v) = q.pop_front() {
                voices.push(v);
            }
        }
        let night_target = if shared.night.load(Ordering::Relaxed) { 1.0 } else { 0.0 };

        for frame in 0..CHUNK_FRAMES {
            night_mix += (night_target - night_mix) * 0.000_02;
            let mut l = 0.0_f32;
            let mut r = 0.0_f32;

            if let Some(track) = day_tracks.get(track_idx) {
                let g = 0.20 * (1.0 - night_mix);
                l += track[cursor] as f32 * g;
                r += track[cursor + 1] as f32 * g;
                cursor += 2;
                if cursor + 1 >= track.len() {
                    cursor = 0;
                    track_idx = (track_idx + 1) % day_tracks.len().max(1);
                }
            }
            if let Some(track) = &night_track {
                if night_mix > 0.001 {
                    let g = 0.22 * night_mix;
                    l += track[night_cursor] as f32 * g;
                    r += track[night_cursor + 1] as f32 * g;
                    night_cursor += 2;
                    if night_cursor + 1 >= track.len() {
                        night_cursor = 0;
                    }
                }
            }
            for v in &mut voices {
                if v.cursor + 1 < v.samples.len() {
                    l += v.samples[v.cursor] as f32 * v.gain;
                    r += v.samples[v.cursor + 1] as f32 * v.gain;
                    v.cursor += 2;
                }
            }

            let li = l.clamp(-32_767.0, 32_767.0) as i16;
            let ri = r.clamp(-32_767.0, 32_767.0) as i16;
            bytes[frame * 4..frame * 4 + 2].copy_from_slice(&li.to_le_bytes());
            bytes[frame * 4 + 2..frame * 4 + 4].copy_from_slice(&ri.to_le_bytes());
        }
        voices.retain(|v| v.cursor + 1 < v.samples.len());

        if stdin.write_all(&bytes).is_err() {
            break;
        }
        // Feed the player in real time so taps are heard at once instead of queueing up.
        deadline += chunk;
        let now = Instant::now();
        if deadline > now {
            std::thread::sleep(deadline - now);
        } else if now > deadline + chunk * 6 {
            deadline = now;
        }
    }
    drop(stdin);
    let _ = sink.kill();
    let _ = sink.wait();
}
