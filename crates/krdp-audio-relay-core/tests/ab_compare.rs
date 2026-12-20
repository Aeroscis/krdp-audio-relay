//! A/B harness: the playout buffer as shipped at HEAD (LegacyPlayout, copied
//! verbatim from git) versus the current Playout, fed by identical input.
//!
//! `cargo test -p krdp-audio-relay-core --release --test ab_compare -- --nocapture`
//! runs the deterministic simulations; add `--include-ignored` to also run the
//! live-link test against the sender (env RELAY_HOST, RELAY_SECONDS).
use krdp_audio_relay_core::codec::AudioDecoder;
use krdp_audio_relay_core::config::Codec;
use krdp_audio_relay_core::protocol::*;
use krdp_audio_relay_core::receiver::Playout;
use std::collections::VecDeque;
use std::io::Read;
use std::net::TcpStream;
use std::time::{Duration, Instant};

mod legacy {
    use super::*;
    include!("support/legacy_playout.rs");
}
use legacy::LegacyPlayout;

const TICK: Duration = Duration::from_millis(10);

trait Engine {
    fn push(&mut self, frame: &[i16]);
    /// Consume one 10 ms tick. Returns (underruns_so_far, drops_so_far).
    fn tick(&mut self) -> (u64, u64);
}

struct Old {
    p: LegacyPlayout,
    buf: Vec<f32>,
}
impl Engine for Old {
    fn push(&mut self, frame: &[i16]) {
        self.p.push(frame.to_vec());
    }
    fn tick(&mut self) -> (u64, u64) {
        self.p.fill_f32(&mut self.buf);
        let s = self.p.stats();
        (s.underruns, s.dropped)
    }
}

struct New {
    p: Playout,
    buf: [i16; FRAME_I16_SAMPLES],
}
impl Engine for New {
    fn push(&mut self, frame: &[i16]) {
        self.p.push(frame.to_vec());
    }
    fn tick(&mut self) -> (u64, u64) {
        self.p.render(&mut self.buf);
        let s = self.p.stats();
        (s.underruns, s.dropped)
    }
}

/// Arrival model: producer clock runs at `1 + drift`, delivery times get an
/// extra random delay in `0..=jitter_ms` (LCG for reproducibility), and a
/// `stall_ms` hole opens at `stall_at_s`.
#[derive(Clone)]
struct Arrival {
    drift: f64,
    jitter_ms: u32,
    stall_at_s: Option<f64>,
    stall_ms: u32,
    rnd: u64,
}

impl Arrival {
    fn next(&mut self) -> u32 {
        self.rnd = self.rnd.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.rnd >> 33) % (self.jitter_ms as u64 + 1)) as u32
    }
    /// Returns delivery times (in ticks) for frames produced during this tick.
    fn during_tick(&mut self, t: u64, acc: &mut f64) -> Vec<u64> {
        *acc += 1.0 + self.drift / 1e6;
        let mut out = vec![];
        while *acc >= 1.0 {
            *acc -= 1.0;
            let in_stall = self
                .stall_at_s
                .map(|s| (t as f64) >= s * 100.0 && (t as f64) < s * 100.0 + self.stall_ms as f64 / 10.0)
                .unwrap_or(false);
            let delay = if in_stall {
                self.stall_at_s.unwrap() * 100.0 + self.stall_ms as f64 / 10.0 - t as f64
            } else {
                self.next() as f64 / 10.0
            };
            out.push(t + delay as u64);
        }
        out
    }
}

fn run(mut a: Arrival, seconds: u64, e: &mut dyn Engine, post_stall: Option<f64>) -> (u64, u64, u64, u64) {
    let frame = vec![0i16; FRAME_I16_SAMPLES];
    let mut pending: VecDeque<(u64, usize)> = VecDeque::new();
    let mut acc = 0.0f64;
    let (mut und0, mut drp0) = (0, 0);
    let mut post = (0, 0);
    for t in 0..seconds * 100 {
        for d in a.during_tick(t, &mut acc) {
            let pos = pending.iter().position(|(dt, _)| *dt > d).unwrap_or(pending.len());
            pending.insert(pos, (d, 0));
        }
        while let Some(&(dt, _)) = pending.front() {
            if dt <= t {
                pending.pop_front();
                e.push(&frame);
            } else {
                break;
            }
        }
        let (u, d) = e.tick();
        if let Some(s) = post_stall {
            if t as f64 >= (s + 1.0) * 100.0 && post == (0, 0) {
                post = (u, d);
            }
        }
        und0 = u;
        drp0 = d;
    }
    if let Some(_) = post_stall {
        (und0, drp0, und0 - post.0, drp0 - post.1)
    } else {
        (und0, drp0, 0, 0)
    }
}

fn both(a: Arrival, seconds: u64) -> [(u64, u64, u64, u64); 2] {
    let mut o = Old { p: LegacyPlayout::new(40), buf: vec![0.0; FRAME_I16_SAMPLES] };
    let mut n = New { p: Playout::new(40), buf: [0; FRAME_I16_SAMPLES] };
    let st = a.stall_at_s;
    [run(a.clone(), seconds, &mut o, st), run(a, seconds, &mut n, st)]
}

#[test]
fn simulated_old_vs_new() {
    eprintln!("\n{:<44} {:>26} {:>26}", "scenario (600 s, buffer 40 ms)", "OLD underrun/drop", "NEW underrun/drop");
    let cases: Vec<(&str, Arrival)> = vec![
        ("drift +200 ppm, no jitter", Arrival { drift: 200.0, jitter_ms: 0, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift -200 ppm, no jitter", Arrival { drift: -200.0, jitter_ms: 0, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift +1000 ppm, no jitter", Arrival { drift: 1000.0, jitter_ms: 0, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift -1000 ppm, no jitter", Arrival { drift: -1000.0, jitter_ms: 0, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift +200 ppm, jitter 0-20 ms", Arrival { drift: 200.0, jitter_ms: 20, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift -200 ppm, jitter 0-20 ms", Arrival { drift: -200.0, jitter_ms: 20, stall_at_s: None, stall_ms: 0, rnd: 1 }),
        ("drift +200, jitter 0-20, stall 100 ms @100 s", Arrival { drift: 200.0, jitter_ms: 20, stall_at_s: Some(100.0), stall_ms: 100, rnd: 1 }),
        ("drift -200, jitter 0-20, stall 100 ms @100 s", Arrival { drift: -200.0, jitter_ms: 20, stall_at_s: Some(100.0), stall_ms: 100, rnd: 1 }),
        ("drift +200, jitter 0-30, stall 100 ms @100 s", Arrival { drift: 200.0, jitter_ms: 30, stall_at_s: Some(100.0), stall_ms: 100, rnd: 1 }),
        ("drift -200, jitter 0-30, stall 100 ms @100 s", Arrival { drift: -200.0, jitter_ms: 30, stall_at_s: Some(100.0), stall_ms: 100, rnd: 1 }),
    ];
    for (name, a) in cases {
        let stall = a.stall_at_s;
        let [o, n] = both(a, 600);
        if stall.is_some() {
            eprintln!("{:<44} {:>13}/{:<12} {:>13}/{:<12}   (after the stall: old {} / new {} underruns)", name, o.0, o.1, n.0, n.1, o.2, n.2);
        } else {
            eprintln!("{:<44} {:>13}/{:<12} {:>13}/{:<12}", name, o.0, o.1, n.0, n.1);
        }
    }
}

/// One extra connection to the live sender; every frame is fed to both
/// engines, one pacing thread renders both. Nothing is played.
#[test]
#[ignore]
fn live_link_old_vs_new() {
    let host = std::env::var("RELAY_HOST").unwrap_or_else(|_| "192.168.1.100".into());
    let seconds: u64 = std::env::var("RELAY_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(240);
    let mut stream = TcpStream::connect((host.as_str(), std::env::var("RELAY_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(47800))).expect("connect");
    stream.set_nodelay(true).unwrap();
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut tmp = [0u8; 65536];
    let mut decoder = None;
    let mut last_arrival = None;
    let (mut max_gap, mut late) = (0u32, 0u64);
    let mut o = Old { p: LegacyPlayout::new(40), buf: vec![0.0; FRAME_I16_SAMPLES] };
    let mut n = New { p: Playout::new(40), buf: [0; FRAME_I16_SAMPLES] };
    let start = Instant::now();
    let mut next_tick = start + TICK;
    let (mut late_ticks, mut max_late_ms) = (0u64, 0u128);
    let (mut lo, mut hi, mut sum, mut samples) = (u32::MAX, 0u32, 0u128, 0u128);
    let mut last_report = start;
    // set_nonblocking + periodic read keeps the loop simple
    stream.set_nonblocking(true).unwrap();
    loop {
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => panic!("sender closed the connection"),
                Ok(k) => buf.extend_from_slice(&tmp[..k]),
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => panic!("read: {e}"),
            }
            while let Some(frame) = try_parse_frame(&mut buf).unwrap() {
                if frame.kind == KIND_HELLO {
                    let codec = Codec::from_id(frame.codec).unwrap();
                    eprintln!("HELLO codec={codec:?} {:?}", Hello::from_bytes(&frame.payload).map(|h| (h.sample_rate, h.channels, h.frame_ms, h.bitrate)));
                    decoder = Some(AudioDecoder::new(codec).unwrap());
                    continue;
                }
                if frame.kind != KIND_AUDIO {
                    continue;
                }
                let samples = decoder.as_mut().unwrap().decode(&frame.payload).unwrap();
                let now = Instant::now();
                if let Some(p) = last_arrival {
                    let gap = now.duration_since(p).as_millis() as u32;
                    max_gap = max_gap.max(gap);
                    if gap > 30 {
                        late += 1;
                    }
                }
                last_arrival = Some(now);
                o.push(&samples);
                n.push(&samples);
            }
        }
        let now = Instant::now();
        if now >= next_tick {
            if now - next_tick > TICK {
                late_ticks += 1;
                max_late_ms = max_late_ms.max((now - next_tick).as_millis());
            }
            o.tick();
            n.tick();
            let ms = n.p.queued_ms();
            if ms > 0 {
                lo = lo.min(ms);
                hi = hi.max(ms);
                sum += ms as u128;
                samples += 1;
            }
            next_tick += TICK;
            if now - last_report >= Duration::from_secs(30) {
                last_report = now;
                let (ou, od) = o.tick();
                let _ = (ou, od);
                let os = o.p.stats();
                let ns = n.p.stats();
                eprintln!(
                    "[{:5.0}s] arrivals max_gap={max_gap:>4} ms late={late:<4} | OLD underruns={:<4} drops={:<4} | NEW underruns={:<3} drops={:<3} slips={:<5} queue now={} ms | pacing late ticks={late_ticks} (max {max_late_ms} ms)",
                    (now - start).as_secs_f64(), os.underruns, os.dropped, ns.underruns, ns.dropped, ns.slips, n.p.queued_ms()
                );
            }
        }
        if now - start >= Duration::from_secs(seconds) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let os = o.p.stats();
    let ns = n.p.stats();
    eprintln!("RESULT over {seconds} s: OLD underruns={} drops={} | NEW underruns={} drops={} slips={} | new queue min/avg/max = {}/{}/{} ms | arrivals max_gap={max_gap} ms late={late} | pacing late ticks={late_ticks} (max {max_late_ms} ms)", os.underruns, os.dropped, ns.underruns, ns.dropped, ns.slips, lo, if samples > 0 { sum / samples } else { 0 }, hi);
}
