//! Sound made on the spot: weather, birds, crickets, and slow plucked music.
//! Talks to PulseAudio/PipeWire through libpulse-simple, loaded when the game starts, to a Mac's
//! AudioToolbox, or to Windows' waveOut.
use crate::util::Rng;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Mix {
    pub wind: f32,
    pub rain: f32,
    pub birds: f32,
    pub crickets: f32,
    pub sea: f32,
    pub fire: f32,
    pub music: f32,
    pub effects: f32,
    pub calls: [f32; 5], // how close to a wolf at night, an owl, a gull, a crow, a duck
    pub winter: bool,
    pub bell: u32,
    pub stop: bool,
}

const RATE: f32 = 44100.0;

pub fn start() -> Arc<Mutex<Mix>> {
    let mix = Arc::new(Mutex::new(Mix::default()));
    let m = mix.clone();
    std::thread::spawn(move || {
        if let Err(e) = play(m) {
            eprintln!("no sound: {e}");
        }
    });
    mix
}

#[cfg(not(any(target_os = "macos", windows)))]
use pulse::play;
#[cfg(target_os = "macos")]
use mac::play;
#[cfg(windows)]
use wave::play;

#[cfg(not(any(target_os = "macos", windows)))]
mod pulse {
    use super::*;
    use std::ffi::{CString, c_char, c_int, c_void};

    #[repr(C)]
    struct Spec {
        format: c_int,
        rate: u32,
        channels: u8,
    }
    type New = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Spec, *const c_void, *const c_void, *mut c_int) -> *mut c_void;
    type Write = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;

    pub fn play(mix: Arc<Mutex<Mix>>) -> Result<(), Box<dyn std::error::Error>> {
        // SAFETY: the signatures match pulse/simple.h, and the library outlives every call.
        unsafe {
            let lib = libloading::Library::new("libpulse-simple.so.0")?;
            let new: libloading::Symbol<New> = lib.get(b"pa_simple_new")?;
            let write: libloading::Symbol<Write> = lib.get(b"pa_simple_write")?;
            let spec = Spec { format: 5, rate: RATE as u32, channels: 2 }; // 32-bit float, little endian
            let (app, name) = (CString::new("Warlords")?, CString::new("Game")?);
            let mut err = 0;
            let s = new(std::ptr::null(), app.as_ptr(), 1, std::ptr::null(), name.as_ptr(), &spec, std::ptr::null(), std::ptr::null(), &mut err);
            if s.is_null() {
                return Err(format!("could not reach the sound server ({err})").into());
            }
            let mut syn = Synth::new();
            let mut buf = vec![0f32; 1024 * 2];
            loop {
                let m = mix.lock().unwrap().clone();
                if m.stop {
                    return Ok(());
                }
                syn.fill(&m, &mut buf);
                if write(s, buf.as_ptr().cast(), buf.len() * 4, &mut err) < 0 {
                    return Err("the sound server went away".into());
                }
            }
        }
    }
}

#[cfg(windows)]
mod wave {
    use super::*;
    use std::ffi::c_void;

    /// WAVEFORMATEX, which mmsystem packs to one byte
    #[repr(C, packed)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_a_second: u32,
        frame_bytes: u16,
        bits: u16,
        extra: u16,
    }
    /// WAVEHDR
    #[repr(C)]
    struct Header {
        data: *mut c_void,
        bytes: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut Header,
        reserved: usize,
    }
    const DONE: u32 = 1;

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveOutOpen(out: *mut *mut c_void, device: u32, format: *const Format, callback: usize, user: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(out: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutWrite(out: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutUnprepareHeader(out: *mut c_void, h: *mut Header, size: u32) -> u32;
        fn waveOutReset(out: *mut c_void) -> u32;
        fn waveOutClose(out: *mut c_void) -> u32;
    }

    pub fn play(mix: Arc<Mutex<Mix>>) -> Result<(), Box<dyn std::error::Error>> {
        const SIZE: u32 = size_of::<Header>() as u32;
        let ok = |what: &str, code: u32| if code == 0 { Ok(()) } else { Err(format!("{what} failed ({code})")) };
        // 32-bit float (3) in stereo
        let f = Format { tag: 3, channels: 2, rate: RATE as u32, bytes_a_second: RATE as u32 * 8, frame_bytes: 8, bits: 32, extra: 0 };
        let mut syn = Synth::new();
        let mut bufs = vec![vec![0f32; 1024 * 2]; 5];
        // SAFETY: the declarations match mmeapi.h. Buffers and headers stay in place until the device
        // has been reset, and one is only written to when the device is done with it.
        unsafe {
            let mut out = std::ptr::null_mut();
            ok("opening the sound output", waveOutOpen(&mut out, u32::MAX, &f, 0, 0, 0))?; // -1: whichever is the usual one
            let mut heads: Vec<Header> = bufs.iter_mut().map(|b| Header { data: b.as_mut_ptr().cast(), bytes: b.len() as u32 * 4, recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 }).collect();
            let heads = heads.as_mut_ptr();
            let mut run = || -> Result<(), String> {
                for k in 0..bufs.len() {
                    ok("making a sound buffer", waveOutPrepareHeader(out, heads.add(k), SIZE))?;
                    (*heads.add(k)).flags |= DONE;
                }
                loop {
                    for k in 0..bufs.len() {
                        let h = heads.add(k);
                        if std::ptr::read_volatile(&raw const (*h).flags) & DONE == 0 {
                            continue;
                        }
                        let m = mix.lock().unwrap().clone();
                        if m.stop {
                            return Ok(());
                        }
                        syn.fill(&m, std::slice::from_raw_parts_mut((*h).data.cast::<f32>(), (*h).bytes as usize / 4));
                        ok("playing sound", waveOutWrite(out, h, SIZE))?;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            let r = run();
            waveOutReset(out);
            for k in 0..bufs.len() {
                waveOutUnprepareHeader(out, heads.add(k), SIZE);
            }
            waveOutClose(out);
            Ok(r?)
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::c_void;

    /// AudioStreamBasicDescription
    #[repr(C)]
    struct Format {
        rate: f64,
        id: u32,
        flags: u32,
        packet_bytes: u32,
        packet_frames: u32,
        frame_bytes: u32,
        channels: u32,
        bits: u32,
        reserved: u32,
    }
    /// The start of an AudioQueueBuffer, which is all that is used here.
    #[repr(C)]
    struct Buffer {
        room: u32,
        data: *mut c_void,
        used: u32,
    }
    type Queue = *mut c_void;
    type Fill = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioQueueNewOutput(format: *const Format, fill: Fill, user: *mut c_void, run_loop: *const c_void, mode: *const c_void, flags: u32, out: *mut Queue) -> i32;
        fn AudioQueueAllocateBuffer(q: Queue, bytes: u32, out: *mut *mut Buffer) -> i32;
        fn AudioQueueEnqueueBuffer(q: Queue, b: *mut Buffer, packets: u32, desc: *const c_void) -> i32;
        fn AudioQueueStart(q: Queue, at: *const c_void) -> i32;
        fn AudioQueueDispose(q: Queue, now: u8) -> i32;
    }

    struct Player {
        syn: Synth,
        mix: Arc<Mutex<Mix>>,
    }

    /// Called by the system whenever a buffer has been played, one at a time.
    unsafe extern "C" fn fill(user: *mut c_void, q: Queue, b: *mut Buffer) {
        // SAFETY: `user` is the Player that outlives the queue, and the buffer has room for `room` bytes.
        unsafe {
            let p = &mut *user.cast::<Player>();
            let Ok(m) = p.mix.lock().map(|m| m.clone()) else { return };
            let out = std::slice::from_raw_parts_mut((*b).data.cast::<f32>(), (*b).room as usize / 4);
            p.syn.fill(&m, out);
            (*b).used = (*b).room;
            AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null());
        }
    }

    pub fn play(mix: Arc<Mutex<Mix>>) -> Result<(), Box<dyn std::error::Error>> {
        let ok = |what: &str, code: i32| if code == 0 { Ok(()) } else { Err(format!("{what} failed ({code})")) };
        let p = Box::into_raw(Box::new(Player { syn: Synth::new(), mix: mix.clone() }));
        // SAFETY: the declarations match AudioQueue.h. The player is freed only after the queue is gone.
        unsafe {
            // 32-bit float (1) and packed (8)
            let f = Format { rate: RATE as f64, id: u32::from_be_bytes(*b"lpcm"), flags: 1 | 8, packet_bytes: 8, packet_frames: 1, frame_bytes: 8, channels: 2, bits: 32, reserved: 0 };
            let mut q: Queue = std::ptr::null_mut();
            let mut run = || -> Result<(), String> {
                ok("opening the sound output", AudioQueueNewOutput(&f, fill, p.cast(), std::ptr::null(), std::ptr::null(), 0, &mut q))?;
                for _ in 0..3 {
                    let mut b = std::ptr::null_mut();
                    ok("making a sound buffer", AudioQueueAllocateBuffer(q, 1024 * 8, &mut b))?;
                    fill(p.cast(), q, b);
                }
                ok("starting the sound", AudioQueueStart(q, std::ptr::null()))?;
                while !mix.lock().unwrap().stop {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Ok(())
            };
            let r = run();
            if !q.is_null() {
                AudioQueueDispose(q, 1);
            }
            drop(Box::from_raw(p));
            Ok(r?)
        }
    }
}

struct Pluck {
    d: Vec<f32>,
    i: usize,
    pan: f32,
    left: i32,
    damp: f32,
}
struct Chirp {
    t: f32,
    len: f32,
    f: f32,
    sweep: f32,
    pan: f32,
    amp: f32,
    trill: f32,
    rough: f32, // hoarseness
}

pub struct Synth {
    r: Rng,
    now: Mix,
    t: f64,
    lp: [f32; 6],
    plucks: Vec<Pluck>,
    chirps: Vec<Chirp>,
    next_note: f32,
    step: i32,
    phrase: u32,
    bell: u32,
    ring: f32,
    echo: Vec<[f32; 2]>,
    ei: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every call can be heard, and none of them is loud enough to startle.
    #[test]
    fn animal_calls_are_audible_but_gentle() {
        for k in 0..5 {
            let mut m = Mix::default();
            m.calls[k] = 1.0;
            let mut s = Synth::new();
            let mut out = vec![0f32; 2048];
            let mut top = 0f32;
            for _ in 0..3000 {
                s.fill(&m, &mut out);
                top = out.iter().fold(top, |a, b| a.max(b.abs()));
            }
            assert!(top > 0.004 && top < 0.12, "call {k}: {top}");
        }
    }
}

impl Synth {
    pub fn new() -> Synth {
        Synth { r: Rng::new(77), now: Mix::default(), t: 0.0, lp: [0.0; 6], plucks: vec![], chirps: vec![], next_note: 2.0, step: 4, phrase: 0, bell: 0, ring: 9.0, echo: vec![[0.0; 2]; 26000], ei: 0 }
    }
    fn pluck(&mut self, f: f32, amp: f32) {
        let n = (RATE / f) as usize;
        let mut last = 0.0;
        let d = (0..n)
            .map(|_| {
                last = last * 0.62 + self.r.range(-1.0, 1.0) * 0.38;
                last * amp
            })
            .collect();
        let pan = self.r.range(0.3, 0.7);
        self.plucks.push(Pluck { d, i: 0, pan, left: (RATE * 5.0) as i32, damp: 0.9965 });
    }
    pub fn fill(&mut self, m: &Mix, out: &mut [f32]) {
        let dt = 1.0 / RATE;
        let block = out.len() as f32 / 2.0 * dt;
        let ease = 0.05;
        let n = &mut self.now;
        for (a, b) in [(&mut n.wind, m.wind), (&mut n.rain, m.rain), (&mut n.birds, m.birds), (&mut n.crickets, m.crickets), (&mut n.sea, m.sea), (&mut n.fire, m.fire), (&mut n.music, m.music), (&mut n.effects, m.effects)] {
            *a += (b - *a) * ease;
        }
        // Slow wandering tune on a five-note scale, darker in winter.
        self.next_note -= block;
        if self.next_note <= 0.0 && m.music > 0.01 {
            let scale: [f32; 5] = if m.winter { [0.0, 3.0, 5.0, 7.0, 10.0] } else { [0.0, 2.0, 4.0, 7.0, 9.0] };
            let note = |k: i32| 146.83 * 2f32.powf((scale[k.rem_euclid(5) as usize] + 12.0 * k.div_euclid(5) as f32) / 12.0);
            self.step = (self.step + self.r.below(5) as i32 - 2).clamp(0, 12);
            let amp = self.r.range(0.22, 0.40);
            self.pluck(note(self.step), amp);
            if self.phrase % 4 == 0 {
                let low = [-5, -3, -2, -5][(self.phrase as usize / 4) % 4];
                self.pluck(note(low), 0.42);
            }
            if self.r.chance(0.22) {
                self.pluck(note(self.step + 2), amp * 0.7);
            }
            self.phrase += 1;
            self.next_note = if self.phrase % 16 == 0 { self.r.range(6.0, 16.0) } else { *self.r.pick(&[0.55, 0.55, 1.1, 1.1, 1.65]) };
        }
        if self.r.chance(m.birds * block * 1.1) {
            let (f, pan) = (self.r.range(2300.0, 4600.0), self.r.range(0.05, 0.95));
            let amp = self.r.range(0.01, 0.035);
            let k = 2 + self.r.below(5);
            let (sweep, trill) = (self.r.range(-900.0, 1300.0), if self.r.chance(0.4) { 28.0 } else { 0.0 });
            for i in 0..k {
                self.chirps.push(Chirp { t: -(i as f32) * self.r.range(0.10, 0.17), len: self.r.range(0.05, 0.12), f: f + self.r.range(-200.0, 200.0), sweep, pan, amp, trill, rough: 0.0 });
            }
        }
        for (k, near) in m.calls.iter().enumerate() {
            // Calls a minute, each made of a few notes.
            if !self.r.chance(near.min(1.0) * block * [4.0, 5.0, 16.0, 9.0, 8.0][k] / 60.0) {
                continue;
            }
            let pan = self.r.range(0.15, 0.85);
            let v = 0.35 + 0.65 * near.min(1.0);
            let r = &mut self.r;
            let mut note = |t: f32, len: f32, f: f32, sweep: f32, amp: f32, trill: f32, rough: f32| self.chirps.push(Chirp { t: -t, len, f, sweep, pan, amp: amp * v, trill, rough });
            match k {
                0 => {
                    let f = r.range(330.0, 420.0);
                    note(0.0, 0.7, f * 0.75, 260.0, 0.02, 0.0, 0.4);
                    note(0.55, r.range(2.2, 3.4), f, -70.0, 0.034, 0.0, 0.4);
                    if r.chance(0.6) { note(1.7, r.range(2.0, 3.0), f * 1.22, -90.0, 0.018, 0.0, 0.4) }
                }
                1 => {
                    let f = r.range(350.0, 410.0);
                    for (t, len) in [(0.0, 0.5), (1.3, 0.16), (1.55, 0.16), (1.85, 0.75)] {
                        note(t, len, f, -30.0, 0.03, 0.0, 0.0);
                    }
                }
                2 => {
                    let f = r.range(1150.0, 1450.0);
                    for i in 0..2 + r.below(4) {
                        note(i as f32 * 0.34, 0.27, f, -620.0, 0.018, 0.0, 2.0);
                    }
                }
                3 => {
                    let f = r.range(620.0, 760.0);
                    for i in 0..2 + r.below(2) {
                        note(i as f32 * 0.42, 0.24, f, -160.0, 0.022, 74.0, 5.0);
                    }
                }
                _ => {
                    let f = r.range(420.0, 520.0);
                    for i in 0..2 + r.below(4) {
                        note(i as f32 * 0.21, 0.13, f, -140.0, 0.018 / (1.0 + i as f32 * 0.25), 46.0, 6.0);
                    }
                }
            }
        }
        if self.bell != m.bell {
            self.bell = m.bell;
            self.ring = 0.0;
        }
        for fr in out.chunks_mut(2) {
            self.t += dt as f64;
            let t = self.t as f32;
            let n = self.r.f() * 2.0 - 1.0;
            let n2 = self.r.f() * 2.0 - 1.0;
            let (mut l, mut r) = (0.0, 0.0);
            let gust = 0.55 + 0.3 * (t * 0.23).sin() + 0.15 * (t * 0.61 + 1.0).sin();
            self.lp[0] += (n - self.lp[0]) * (0.012 + 0.02 * gust);
            self.lp[1] += (n2 - self.lp[1]) * (0.012 + 0.02 * gust);
            let w = self.now.wind * gust * 0.35;
            l += self.lp[0] * w;
            r += self.lp[1] * w;
            let surf = (0.5 + 0.5 * (t * 0.55).sin()).powi(2);
            self.lp[2] += (n - self.lp[2]) * (0.03 + 0.10 * surf);
            let s = self.lp[2] * self.now.sea * (0.06 + 0.20 * surf);
            l += s;
            r += s * 0.8;
            self.lp[3] += (n2 - self.lp[3]) * 0.45;
            let rain = (n - self.lp[3]) * self.now.rain * 0.045;
            l += rain;
            r += (n2 - self.lp[3] * 0.5) * self.now.rain * 0.04;
            let cr = (t * 4300.0 * 6.283).sin() * ((t * 31.0).sin().max(0.0)) * ((t * 1.35).sin() > 0.2) as u8 as f32;
            let cr2 = (t * 3900.0 * 6.283).sin() * ((t * 27.0).sin().max(0.0)) * ((t * 0.97 + 2.0).sin() > 0.1) as u8 as f32;
            l += cr * self.now.crickets * 0.008;
            r += cr2 * self.now.crickets * 0.008;
            if self.now.fire > 0.01 {
                if self.r.chance(0.00035) {
                    self.lp[4] = self.r.range(0.2, 1.0);
                }
                self.lp[4] *= 0.992;
                let c = n * self.lp[4] * self.now.fire * 0.10 + self.lp[0] * self.now.fire * 0.25;
                l += c;
                r += c * 0.9;
            }
            for c in &mut self.chirps {
                c.t += dt;
                if c.t > 0.0 && c.t < c.len {
                    let k = c.t / c.len;
                    let v = ((c.f + c.sweep * k * 0.5) * c.t * 6.283 + (c.trill * c.t * 6.283).sin() * 2.0).sin();
                    let v = if c.rough > 0.0 { (v * (1.0 + c.rough) + c.rough * 0.12).tanh() } else { v } * (k * 3.1416).sin() * c.amp;
                    l += v * (1.0 - c.pan);
                    r += v * c.pan;
                }
            }
            let (mut ml, mut mr) = (0.0, 0.0);
            for p in &mut self.plucks {
                let j = (p.i + 1) % p.d.len();
                let v = p.d[p.i];
                p.d[p.i] = (v + p.d[j]) * 0.5 * p.damp;
                p.i = j;
                p.left -= 1;
                ml += v * (1.0 - p.pan);
                mr += v * p.pan;
            }
            if self.ring < 6.0 {
                self.ring += dt;
                let b: f32 = [(1.0, 1.0), (2.0, 0.6), (2.4, 0.4), (3.0, 0.25), (4.5, 0.15)].iter().map(|(h, a)| (self.ring * 392.0 * h * 6.283).sin() * a * (-self.ring * (0.7 + h * 0.5)).exp()).sum();
                l += b * 0.05 * self.now.effects;
                r += b * 0.05 * self.now.effects;
            }
            let e = self.echo[self.ei];
            let k = (self.ei + 9100) % self.echo.len();
            let e2 = self.echo[k];
            let wet = [e[1] * 0.42 + e2[0] * 0.18, e[0] * 0.42 + e2[1] * 0.18];
            self.lp[5] += (wet[0] - self.lp[5]) * 0.4;
            self.echo[self.ei] = [ml * 0.6 + self.lp[5] * 0.8, mr * 0.6 + wet[1] * 0.75];
            self.ei = (self.ei + 1) % self.echo.len();
            l += (ml + wet[0]) * self.now.music;
            r += (mr + wet[1]) * self.now.music;
            fr[0] = (l * 1.2).tanh();
            fr[1] = (r * 1.2).tanh();
        }
        self.plucks.retain(|p| p.left > 0);
        self.chirps.retain(|c| c.t < c.len);
    }
}
