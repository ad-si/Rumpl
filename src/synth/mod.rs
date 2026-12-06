pub mod bowed;
pub mod channel;
pub mod choir;
pub mod chorus;
pub mod cymbal;
pub mod drums;
pub mod env;
pub mod filter;
pub mod fx;
pub mod leslie;
pub mod modal;
pub mod osc;
pub mod patches;
pub mod perc;
pub mod piano;
pub mod reed;
pub mod reverb;
pub mod voice;
pub mod waveguide;
pub mod wind;

use channel::{Channel, Param, sc_time};
use chorus::Chorus;
use leslie::Leslie;
use patches::Patch;
use reverb::Reverb;
use voice::Voice;

const MAX_VOICES: usize = 64;

pub struct Synth {
  pub sr: f32,
  pub channels: [Channel; 16],
  voices: Vec<Voice>,
  sample_clock: u64,
  pub master_gain: f32,
  /// Master volume (universal SysEx / GS / XG), 0..1.
  master_volume: f32,
  /// Master balance (universal SysEx) / GS master pan, −1..1.
  master_balance: f32,
  /// Master fine / coarse tuning and key shift, semitones.
  master_fine: f32,
  master_coarse: f32,
  key_shift: f32,
  reverb: Reverb,
  chorus: Chorus,
  /// Per-channel dry mix, per-voice scratch, and the reverb and chorus send
  /// buses (interleaved stereo).
  channel_buf: Vec<f32>,
  voice_buf: Vec<f32>,
  send_buf: Vec<f32>,
  chorus_buf: Vec<f32>,
  /// Per-channel sends when voices carry their own send levels (drum NRPNs).
  rev_scratch: Vec<f32>,
  cho_scratch: Vec<f32>,
  /// Rotating-speaker cabinet per channel, created when an organ first plays.
  leslies: [Option<Leslie>; 16],
}

impl Synth {
  pub fn new(sr: f32) -> Self {
    let channels = std::array::from_fn(|i| Channel::new(i as u8));
    Self {
      sr,
      channels,
      voices: Vec::with_capacity(MAX_VOICES),
      sample_clock: 0,
      master_gain: 0.8,
      master_volume: 1.0,
      master_balance: 0.0,
      master_fine: 0.0,
      master_coarse: 0.0,
      key_shift: 0.0,
      reverb: Reverb::new(sr),
      chorus: Chorus::new(sr),
      channel_buf: Vec::new(),
      voice_buf: Vec::new(),
      send_buf: Vec::new(),
      chorus_buf: Vec::new(),
      rev_scratch: Vec::new(),
      cho_scratch: Vec::new(),
      leslies: std::array::from_fn(|_| None),
    }
  }

  pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8) {
    if velocity == 0 {
      // Note-on with velocity 0 is a note-off with velocity 64.
      self.note_off(channel, note);
      return;
    }
    let ch = &mut self.channels[channel as usize];
    if ch.mono && !ch.is_drums {
      ch.held_keys.retain(|&(k, _)| k != note);
      ch.held_keys.push((note, velocity));
    }
    self.start_note(channel, note, velocity);
  }

  /// Sound a note (mono mode bookkeeping is done by the caller).
  fn start_note(&mut self, channel: u8, note: u8, velocity: u8) {
    let ch_idx = channel as usize;
    let ch = &self.channels[ch_idx];
    // Soft pedal (una corda): notes struck while it is down are played
    // softer — quieter and, through velocity, darker.
    let vel = if ch.soft {
      velocity_curve(velocity) * SOFT_PEDAL * SOFT_PEDAL
    } else {
      velocity_curve(velocity)
    };
    if ch.is_drums {
      self.start_drum(channel, note, vel);
      return;
    }

    // Mono mode: the new note replaces whatever the channel is playing.
    if ch.mono {
      for v in self.voices.iter_mut() {
        if v.channel == channel && !v.released {
          v.key_up(false, 1.0);
        }
      }
    }

    // Portamento: glide from the CC84 source key, or the previous note.
    let ch = &mut self.channels[ch_idx];
    let from = ch.portamento_from.take().or(if ch.portamento {
      ch.last_note
    } else {
      None
    });
    ch.last_note = Some(note);
    let glide = from
      .map(|f| (f as f32 - note as f32).clamp(-24.0, 24.0))
      .filter(|&g| g != 0.0);
    let glide_rate = portamento_rate(ch.portamento_time);

    let ch = &self.channels[ch_idx];
    let p = shape_patch(patches::gm_patch(ch.program), ch);
    let bend = ch.bend_semitones() + glide.unwrap_or(0.0);
    let mut voice = if p.piano.is_some() {
      Voice::new_piano(self.sr, channel, note, vel, &p, bend, self.sample_clock)
    } else if p.bowed.is_some()
      || p.wind.is_some()
      || p.choir.is_some()
      || p.reed.is_some()
      || p.fx.is_some()
    {
      Voice::new_waveguide(self.sr, channel, note, vel, &p, self.sample_clock)
    } else if p.modal.is_some() {
      Voice::new_modal(self.sr, channel, note, vel, &p, bend, self.sample_clock)
    } else if p.pluck.is_some() {
      Voice::new_plucked(
        self.sr,
        channel,
        note,
        vel,
        &p,
        bend,
        self.sample_clock,
      )
    } else {
      Voice::new_tonal(self.sr, channel, note, vel, &p, bend, self.sample_clock)
    };
    if let Some(g) = glide {
      voice.set_glide(g, glide_rate);
    }
    self.add_voice(voice);
  }

  fn start_drum(&mut self, channel: u8, note: u8, vel: f32) {
    let ch = &self.channels[channel as usize];
    // Hi-hat pedal (CC4, electronic-kit convention): an open hat struck with
    // the pedal closed is a closed hat.
    let note = if note == OPEN_HAT && ch.foot >= 0.5 {
      CLOSED_HAT
    } else {
      note
    };
    let Some(mut dp) = drums::kit_patch(ch.program, note) else {
      return;
    };
    let dn = ch.drum_notes[note as usize];
    dp.gain *= dn.level;
    match dn.pan {
      Some(x) if x.is_nan() => {
        // GS "random" pan: deterministic per hit.
        let h = (self.sample_clock ^ (note as u64) << 40)
          .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        dp.pan = (h >> 40) as f32 / (1u64 << 23) as f32 - 1.0 - ch.pan;
      }
      Some(x) => dp.pan = x - ch.pan,
      None => {}
    }
    let ratio = 2f32.powf(dn.pitch / 12.0);
    // A cymbal still ringing is struck again rather than doubled (choked
    // ones — hi-hats — start fresh).
    if matches!(dp.sound, drums::DrumSound::Cymbal(_)) && dp.group == 0 {
      let clock = self.sample_clock;
      if self
        .voices
        .iter_mut()
        .any(|v| v.restrike(channel, note, vel, clock))
      {
        return;
      }
    }
    // Choke other voices in the same group on this channel.
    if dp.group != 0 {
      for v in self.voices.iter_mut() {
        if v.channel == channel && v.drum_group() == dp.group {
          v.note_off(false);
        }
      }
    }
    let mut voice = Voice::new_drum(
      self.sr,
      channel,
      note,
      vel,
      &dp,
      ratio,
      self.sample_clock,
    );
    voice.st.reverb_send = dn.reverb;
    voice.st.chorus_send = dn.chorus;
    self.add_voice(voice);
  }

  pub fn note_off(&mut self, channel: u8, note: u8) {
    self.note_off_velocity(channel, note, 64);
  }

  /// Note-off with release velocity: faster key releases shorten the
  /// release (×0.5 at 127, ×2 near 0), on top of CC72.
  pub fn note_off_velocity(&mut self, channel: u8, note: u8, velocity: u8) {
    let ch = &mut self.channels[channel as usize];
    if ch.mono && !ch.is_drums {
      let was_top = ch.held_keys.last().map(|&(k, _)| k) == Some(note);
      ch.held_keys.retain(|&(k, _)| k != note);
      if was_top && let Some(&(k, v)) = ch.held_keys.last() {
        // Mono: fall back to the most recent key still held (gliding there
        // from the released key if portamento is on).
        self.start_note(channel, k, v);
        return;
      }
    }
    let ch = &self.channels[channel as usize];
    let rel = sc_time(ch.release) * 2f32.powf((64.0 - velocity as f32) / 64.0);
    let (sustain, sostenuto) = (ch.sustain, ch.sostenuto);
    for v in self.voices.iter_mut() {
      if v.channel == channel && v.note == note && v.st.key_down && !v.released
      {
        let hold = sustain || (sostenuto && v.st.latched);
        v.key_up(hold, rel);
      }
    }
  }

  pub fn all_notes_off(&mut self, channel: u8) {
    self.channels[channel as usize].held_keys.clear();
    for v in self.voices.iter_mut() {
      if v.channel == channel {
        v.note_off(false);
      }
    }
  }

  pub fn all_sound_off(&mut self, channel: u8) {
    self.channels[channel as usize].held_keys.clear();
    self.voices.retain(|v| v.channel != channel);
  }

  pub fn reset_controllers(&mut self, channel: u8) {
    self.channels[channel as usize].reset_controllers();
    for v in self.voices.iter_mut().filter(|v| v.channel == channel) {
      v.st.pressure = 0.0;
      v.st.latched = false;
      // The pedals are up now.
      v.release_if_sustained();
    }
  }

  pub fn program_change(&mut self, channel: u8, program: u8) {
    let ch = &mut self.channels[channel as usize];
    ch.program = program;
    // Bank select takes effect here: GM2 rhythm (120) / XG drum (127) and
    // SFX-kit (126) banks make the channel a rhythm channel, GM2 melody (121)
    // a melodic one. Other banks (GS/XG variations) fall back to the GM
    // capital tone.
    match ch.bank_msb {
      120 | 127 => ch.is_drums = true,
      126 => {
        ch.is_drums = true;
        ch.program = SFX_KIT;
      }
      121 => ch.is_drums = false,
      _ => {}
    }
  }

  pub fn pitch_bend(&mut self, channel: u8, bend: f32) {
    // The voice render loop reads `Channel::pitch_bend` each block, so a
    // simple state update is sufficient.
    self.channels[channel as usize].pitch_bend = bend.clamp(-1.0, 1.0);
  }

  pub fn channel_pressure(&mut self, channel: u8, value: u8) {
    self.channels[channel as usize].pressure = value as f32 / 127.0;
  }

  pub fn poly_pressure(&mut self, channel: u8, note: u8, value: u8) {
    for v in self.voices.iter_mut() {
      if v.channel == channel && v.note == note && !v.released {
        v.st.pressure = value as f32 / 127.0;
      }
    }
  }

  pub fn control_change(&mut self, channel: u8, cc: u8, value: u8) {
    let v = value as f32 / 127.0;
    let on = value >= 64;
    let c = channel as usize;
    let ch = &mut self.channels[c];
    match cc {
      0 => ch.bank_msb = value,
      32 => ch.bank_lsb = value,
      1 => ch.mod_wheel = v,
      2 if (value > 0 || ch.breath.is_some()) => {
        ch.breath = Some(v);
      }
      4 => {
        let was_open = ch.foot < 0.5;
        ch.foot = v;
        // Closing the hi-hat pedal chokes a ringing open hat.
        if ch.is_drums && was_open && on {
          for voice in self.voices.iter_mut() {
            if voice.channel == channel && voice.note == OPEN_HAT {
              voice.note_off(false);
            }
          }
        }
      }
      5 => ch.portamento_time = value,
      6 => self.data_entry(channel, Some(value), None),
      38 => self.data_entry(channel, None, Some(value)),
      7 => ch.volume = v,
      10 => ch.pan = v * 2.0 - 1.0,
      11 => ch.expression = v,
      64 => {
        ch.sustain = on;
        if !on {
          let sostenuto = ch.sostenuto;
          for voice in self.voices.iter_mut() {
            if voice.channel == channel && !(sostenuto && voice.st.latched) {
              voice.release_if_sustained();
            }
          }
        }
      }
      65 => ch.portamento = on,
      66 => {
        if on && !ch.sostenuto {
          // Capture the notes whose keys are down right now.
          for voice in self.voices.iter_mut() {
            if voice.channel == channel && voice.st.key_down && !voice.released
            {
              voice.st.latched = true;
            }
          }
        } else if !on && ch.sostenuto {
          let sustain = ch.sustain;
          for voice in self.voices.iter_mut() {
            if voice.channel == channel && voice.st.latched {
              voice.st.latched = false;
              if !sustain {
                voice.release_if_sustained();
              }
            }
          }
        }
        ch.sostenuto = on;
      }
      67 => ch.soft = on,
      71 => ch.resonance = value,
      72 => ch.release = value,
      73 => ch.attack = value,
      74 => ch.brightness = value,
      75 => ch.decay = value,
      76 => ch.vibrato_rate = value,
      77 => ch.vibrato_depth = value,
      78 => ch.vibrato_delay = value,
      84 => ch.portamento_from = Some(value),
      91 => ch.reverb = v,
      93 => ch.chorus = v,
      96 => self.data_step(channel, 1),
      97 => self.data_step(channel, -1),
      98 => {
        ch.nrpn_lsb = value;
        ch.param = Param::Nrpn(ch.nrpn_msb, value);
      }
      99 => {
        ch.nrpn_msb = value;
        ch.param = Param::Nrpn(value, ch.nrpn_lsb);
      }
      100 => {
        ch.rpn_lsb = value;
        ch.param = rpn(ch.rpn_msb, value);
      }
      101 => {
        ch.rpn_msb = value;
        ch.param = rpn(value, ch.rpn_lsb);
      }
      120 => self.all_sound_off(channel),
      121 => self.reset_controllers(channel),
      123 => self.all_notes_off(channel),
      // Omni off/on: rumpl plays every channel of the file regardless, so
      // only the implied all-notes-off applies.
      124 | 125 => self.all_notes_off(channel),
      126 => {
        self.all_notes_off(channel);
        self.channels[c].mono = true;
      }
      127 => {
        self.all_notes_off(channel);
        self.channels[c].mono = false;
      }
      _ => {}
    }
  }

  /// Data entry (CC6 MSB / CC38 LSB) for the selected RPN or NRPN. An MSB
  /// alone clears the LSB.
  fn data_entry(&mut self, channel: u8, msb: Option<u8>, lsb: Option<u8>) {
    let ch = &mut self.channels[channel as usize];
    match ch.param {
      Param::None => {}
      Param::Rpn(pm, pl) => {
        let Some(raw) = rpn_value(ch, pm, pl) else {
          return;
        };
        *raw = match (msb, lsb) {
          (Some(m), _) => (m as u16) << 7,
          (None, Some(l)) => (*raw & !0x7F) | l as u16,
          (None, None) => *raw,
        };
      }
      Param::Nrpn(nm, nl) => {
        // GS/XG NRPNs take the MSB only.
        if let Some(m) = msb {
          self.nrpn(channel, nm, nl, m);
        }
      }
    }
  }

  /// Data increment / decrement (CC96 / CC97) for the selected RPN: one
  /// step of the parameter's coarse unit (a semitone), fine tuning by one
  /// LSB step.
  fn data_step(&mut self, channel: u8, dir: i32) {
    let ch = &mut self.channels[channel as usize];
    let Param::Rpn(pm, pl) = ch.param else {
      return;
    };
    let step = if (pm, pl) == (0, 1) { 1 } else { 128 };
    if let Some(raw) = rpn_value(ch, pm, pl) {
      *raw = (*raw as i32 + dir * step).clamp(0, 0x3FFF) as u16;
    }
  }

  /// GS / XG NRPNs: part sound controllers (MSB 1) and per-key drum
  /// parameters (MSB 24–30, LSB = key).
  fn nrpn(&mut self, channel: u8, msb: u8, lsb: u8, value: u8) {
    let ch = &mut self.channels[channel as usize];
    let dn = &mut ch.drum_notes[(lsb & 0x7F) as usize];
    match (msb, lsb) {
      (1, 8) => ch.vibrato_rate = value,
      (1, 9) => ch.vibrato_depth = value,
      (1, 10) => ch.vibrato_delay = value,
      (1, 32) => ch.brightness = value,
      (1, 33) => ch.resonance = value,
      (1, 99) => ch.attack = value,
      (1, 100) => ch.decay = value,
      (1, 102) => ch.release = value,
      // Drum instrument pitch coarse (semitones) and fine (XG, cents).
      (24, _) => dn.pitch = dn.pitch.fract() + (value as f32 - 64.0),
      (25, _) => dn.pitch = dn.pitch.trunc() + (value as f32 - 64.0) / 100.0,
      (26, _) => dn.level = value as f32 / 127.0,
      (28, _) => {
        dn.pan = Some(if value == 0 {
          f32::NAN
        } else {
          (value as f32 - 64.0) / 63.0
        })
      }
      (29, _) => dn.reverb = value as f32 / 127.0,
      (30, _) => dn.chorus = value as f32 / 127.0,
      _ => {}
    }
  }

  /// System-exclusive messages (without F0 / F7): GM/GM2 System On, GS
  /// reset and XG System On; universal master volume, balance, fine and
  /// coarse tuning; GS master volume, pan, tune, key shift and rhythm-part
  /// assignment; XG master volume, tune, transpose and drum part mode.
  pub fn sysex(&mut self, data: &[u8]) {
    match data {
      // Universal non-real-time: General MIDI 1 / 2 System On, GM off.
      [0x7E, _, 0x09, 0x01..=0x03, ..] => self.reset(),
      // Universal real-time device control.
      [0x7F, _, 0x04, 0x01, lsb, msb, ..] => {
        self.master_volume = u14(*lsb, *msb) as f32 / 16383.0;
      }
      [0x7F, _, 0x04, 0x02, lsb, msb, ..] => {
        self.master_balance = (u14(*lsb, *msb) as f32 - 8192.0) / 8192.0;
      }
      [0x7F, _, 0x04, 0x03, lsb, msb, ..] => {
        self.master_fine = (u14(*lsb, *msb) as f32 - 8192.0) / 8192.0;
        self.update_tuning();
      }
      [0x7F, _, 0x04, 0x04, _, msb, ..] => {
        self.master_coarse = *msb as f32 - 64.0;
        self.update_tuning();
      }
      // Roland GS (model 0x42), data set 1 (0x12): address, data, checksum.
      [0x41, _, 0x42, 0x12, a, b, c, rest @ ..] if !rest.is_empty() => {
        let body = &rest[..rest.len() - 1];
        self.gs(*a, *b, *c, body);
      }
      // Yamaha XG (model 0x4C), parameter change (0x1n).
      [0x43, dev, 0x4C, a, b, c, body @ ..] if dev & 0xF0 == 0x10 => {
        self.xg(*a, *b, *c, body);
      }
      _ => {}
    }
  }

  fn gs(&mut self, a: u8, b: u8, c: u8, body: &[u8]) {
    let first = body.first().copied();
    match (a, b, c, first) {
      // GS reset, and the SC-88 system mode set.
      (0x40, 0x00, 0x7F, _) | (0x00, 0x00, 0x7F, _) => self.reset(),
      (0x40, 0x00, 0x00, _) if body.len() >= 4 => {
        // Master tune, four nibbles, 0x0400 = A440, 0.1-cent steps.
        let v = body[..4]
          .iter()
          .fold(0u32, |acc, &n| acc << 4 | (n & 0xF) as u32);
        self.master_fine = (v as f32 - 1024.0) / 1000.0;
        self.update_tuning();
      }
      (0x40, 0x00, 0x04, Some(v)) => self.master_volume = v as f32 / 127.0,
      (0x40, 0x00, 0x05, Some(v)) => {
        self.key_shift = v as f32 - 64.0;
        self.update_tuning();
      }
      (0x40, 0x00, 0x06, Some(v)) => {
        self.master_balance = (v.max(1) as f32 - 64.0) / 63.0;
      }
      // Use for rhythm part: 0 = off, 1/2 = drum map 1/2.
      (0x40, p, 0x15, Some(v)) if p & 0xF0 == 0x10 => {
        let part = gs_part_channel(p & 0x0F);
        self.channels[part].is_drums = v != 0;
      }
      _ => {}
    }
  }

  fn xg(&mut self, a: u8, b: u8, c: u8, body: &[u8]) {
    let first = body.first().copied();
    match (a, b, c, first) {
      // XG System On / all parameter reset.
      (0x00, 0x00, 0x7E | 0x7F, _) => self.reset(),
      (0x00, 0x00, 0x00, _) if body.len() >= 4 => {
        let v = body[..4]
          .iter()
          .fold(0u32, |acc, &n| acc << 4 | (n & 0xF) as u32);
        self.master_fine = (v as f32 - 1024.0) / 1000.0;
        self.update_tuning();
      }
      (0x00, 0x00, 0x04, Some(v)) => self.master_volume = v as f32 / 127.0,
      (0x00, 0x00, 0x06, Some(v)) => {
        self.key_shift = v as f32 - 64.0;
        self.update_tuning();
      }
      // Multi part: part mode (0 normal, 1 drum, 2–5 drum setups).
      (0x08, p, 0x07, Some(v)) if (p as usize) < 16 => {
        self.channels[p as usize].is_drums = v != 0;
      }
      _ => {}
    }
  }

  /// GM / GM2 System On, GS reset, XG System On: every channel back to its
  /// power-on state.
  pub fn reset(&mut self) {
    for c in 0..16u8 {
      self.all_notes_off(c);
    }
    for v in self.voices.iter_mut() {
      v.st.latched = false;
      v.release_if_sustained();
    }
    self.channels = std::array::from_fn(|i| Channel::new(i as u8));
    self.master_volume = 1.0;
    self.master_balance = 0.0;
    self.master_fine = 0.0;
    self.master_coarse = 0.0;
    self.key_shift = 0.0;
    self.update_tuning();
  }

  fn update_tuning(&mut self) {
    let t = self.master_fine + self.master_coarse + self.key_shift;
    for ch in self.channels.iter_mut() {
      ch.master_tune = t;
    }
  }

  /// Render `frames` stereo frames into `out` (length `frames * 2`). Buffer is overwritten.
  pub fn render(&mut self, out: &mut [f32]) {
    out.fill(0.0);
    let len = out.len();
    self.send_buf.clear();
    self.send_buf.resize(len, 0.0);
    self.chorus_buf.clear();
    self.chorus_buf.resize(len, 0.0);
    self.channel_buf.resize(len, 0.0);
    self.voice_buf.resize(len, 0.0);
    self.rev_scratch.resize(len, 0.0);
    self.cho_scratch.resize(len, 0.0);
    // Render channel by channel so each channel's mix can be sent to the
    // effects at its own CC91 / CC93 level.
    for (c, ch) in self.channels.iter().enumerate() {
      if !self.voices.iter().any(|v| v.channel as usize == c) {
        continue;
      }
      let buf = &mut self.channel_buf;
      buf.fill(0.0);
      // Voices with their own send levels need their own send mix.
      let own_sends = self.voices.iter().any(|v| {
        v.channel as usize == c
          && (v.st.reverb_send != 1.0 || v.st.chorus_send != 1.0)
      });
      if own_sends {
        self.rev_scratch.fill(0.0);
        self.cho_scratch.fill(0.0);
      }
      for v in self.voices.iter_mut().filter(|v| v.channel as usize == c) {
        if !own_sends && !v.needs_post(ch) {
          v.render_add(buf, ch);
          continue;
        }
        let vb = &mut self.voice_buf;
        vb.fill(0.0);
        v.render_add(vb, ch);
        v.post(vb, ch);
        for (b, x) in buf.iter_mut().zip(vb.iter()) {
          *b += *x;
        }
        if own_sends {
          let (r, k) = (v.st.reverb_send, v.st.chorus_send);
          for ((sr, sc), x) in self
            .rev_scratch
            .iter_mut()
            .zip(self.cho_scratch.iter_mut())
            .zip(vb.iter())
          {
            *sr += *x * r;
            *sc += *x * k;
          }
        }
      }
      if !ch.is_drums
        && let Some(spec) = patches::gm_patch(ch.program).leslie
      {
        let (gl, gr) = voice::equal_power_pan(ch.pan);
        let fast = spec.fast || ch.mod_wheel >= 0.5;
        self.leslies[c]
          .get_or_insert_with(|| Leslie::new(spec, self.sr))
          .process(buf, fast, gl, gr);
      }
      let (rev_src, cho_src) = if own_sends {
        (&self.rev_scratch, &self.cho_scratch)
      } else {
        (&*buf, &*buf)
      };
      let send = ch.reverb;
      for ((o, s), (x, r)) in out
        .iter_mut()
        .zip(&mut self.send_buf)
        .zip(buf.iter().zip(rev_src.iter()))
      {
        *o += *x;
        *s += *r * send;
      }
      if ch.chorus > 0.0 {
        for (s, x) in self.chorus_buf.iter_mut().zip(cho_src.iter()) {
          *s += *x * ch.chorus;
        }
      }
    }
    // Without any send the chorus rings out, then skips itself.
    self.chorus.process(&self.chorus_buf, out);
    self.reverb.process(&self.send_buf, out);
    let mg = self.master_gain * self.master_volume;
    let (bl, br) = (
      (1.0 - self.master_balance).min(1.0),
      (1.0 + self.master_balance).min(1.0),
    );
    for frame in out.chunks_exact_mut(2) {
      // Soft clip to avoid harsh distortion on dense passages.
      frame[0] = soft_clip(frame[0] * mg * bl);
      frame[1] = soft_clip(frame[1] * mg * br);
    }
    let frames = len / 2;
    self.sample_clock = self.sample_clock.wrapping_add(frames as u64);
    self.voices.retain(|v| !v.is_idle());
  }

  fn add_voice(&mut self, v: Voice) {
    if self.voices.len() >= MAX_VOICES {
      self.steal_voice();
    }
    self.voices.push(v);
  }

  fn steal_voice(&mut self) {
    // Prefer the oldest released voice; otherwise the oldest voice overall.
    let mut best: Option<usize> = None;
    let mut best_released = false;
    let mut best_age = u64::MAX;
    for (i, v) in self.voices.iter().enumerate() {
      if v.released && !best_released {
        best = Some(i);
        best_released = true;
        best_age = v.started_at;
      } else if v.released == best_released && v.started_at < best_age {
        best = Some(i);
        best_age = v.started_at;
      }
    }
    if let Some(i) = best {
      self.voices.swap_remove(i);
    }
  }
}

/// GS / GM2 drum-set program of the SFX kit.
const SFX_KIT: u8 = 56;

const OPEN_HAT: u8 = 46;
const CLOSED_HAT: u8 = 42;

/// Velocity factor of notes struck with the soft pedal down (before the
/// squared velocity curve: about −5 dB, and darker).
const SOFT_PEDAL: f32 = 0.75;

fn rpn(msb: u8, lsb: u8) -> Param {
  if msb == 0x7F && lsb == 0x7F {
    Param::None // RPN null
  } else {
    Param::Rpn(msb, lsb)
  }
}

/// The stored 14-bit value of a supported RPN.
fn rpn_value(ch: &mut Channel, msb: u8, lsb: u8) -> Option<&mut u16> {
  match (msb, lsb) {
    (0, 0) => Some(&mut ch.bend_range_raw),
    (0, 1) => Some(&mut ch.fine_tune_raw),
    (0, 2) => Some(&mut ch.coarse_tune_raw),
    (0, 5) => Some(&mut ch.mod_depth_raw),
    _ => None,
  }
}

fn u14(lsb: u8, msb: u8) -> u16 {
  ((msb as u16 & 0x7F) << 7) | (lsb as u16 & 0x7F)
}

/// GS part number (low nibble of the part address) → MIDI channel index:
/// 0 is part 10, 1–9 are parts 1–9, 10–15 are parts 11–16.
fn gs_part_channel(p: u8) -> usize {
  match p {
    0 => 9,
    1..=9 => p as usize - 1,
    _ => p as usize,
  }
}

/// Portamento (CC5) as an exponential glide rate (1/s): about 99% of the
/// way in 3 ms at 0, ~100 ms at 64 and 3 s at 127.
fn portamento_rate(time: u8) -> f32 {
  let t = 0.003 * 1000f32.powf(time as f32 / 127.0);
  4.6 / t
}

/// Apply the note-on sound controllers (CC73 attack, CC75 decay, CC78
/// vibrato delay) to a patch. Neutral values leave it untouched.
fn shape_patch(mut p: Patch, ch: &Channel) -> Patch {
  if ch.attack != 64 {
    let k = sc_time(ch.attack);
    p.env.attack *= k;
    if let Some(s) = p.bowed.as_mut() {
      s.attack *= k;
    }
    if let Some(s) = p.wind.as_mut() {
      s.attack *= k;
    }
    if let Some(s) = p.choir.as_mut() {
      s.attack *= k;
    }
    if let Some(s) = p.reed.as_mut() {
      s.attack *= k;
    }
    if let Some(s) = p.modal.as_mut() {
      s.onset *= k;
    }
  }
  if ch.decay != 64 {
    let k = sc_time(ch.decay);
    p.env.decay *= k;
    if let Some(s) = p.pluck.as_mut() {
      s.decay *= k;
    }
    if let Some(s) = p.piano.as_mut() {
      s.decay *= k;
    }
    if let Some(s) = p.modal.as_mut() {
      s.decay *= k;
    }
  }
  if ch.vibrato_delay != 64 {
    let k = sc_time(ch.vibrato_delay);
    if let Some(l) = p.lfo.as_mut() {
      l.delay *= k;
    }
    if let Some(s) = p.bowed.as_mut() {
      s.vibrato_delay *= k;
    }
    if let Some(s) = p.wind.as_mut() {
      s.vibrato_delay *= k;
    }
    if let Some(s) = p.choir.as_mut() {
      s.vibrato_delay *= k;
    }
  }
  p
}

/// Standard MIDI velocity → linear-amplitude curve (squared).
fn velocity_curve(velocity: u8) -> f32 {
  let v = velocity as f32 / 127.0;
  v * v
}

#[inline]
fn soft_clip(x: f32) -> f32 {
  x.tanh()
}

#[cfg(test)]
mod tests {
  use super::*;

  const SR: f32 = 44_100.0;

  /// Render `secs` of stereo audio in 256-frame blocks.
  fn run(s: &mut Synth, secs: f32) -> Vec<f32> {
    let frames = (secs * SR) as usize;
    let mut out = vec![0.0; frames * 2];
    for chunk in out.chunks_mut(512) {
      s.render(chunk);
    }
    out
  }

  fn left(x: &[f32]) -> Vec<f32> {
    x.iter().step_by(2).copied().collect()
  }

  fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
  }

  /// Fundamental from positive-going zero crossings (mono signal).
  fn freq(x: &[f32]) -> f32 {
    let mut t = Vec::new();
    for i in 1..x.len() {
      if x[i - 1] < 0.0 && x[i] >= 0.0 {
        t.push((i - 1) as f32 + x[i - 1] / (x[i - 1] - x[i]));
      }
    }
    (t.len() - 1) as f32 * SR / (t[t.len() - 1] - t[0])
  }

  /// A synth with `program` on channel 0.
  fn synth(program: u8) -> Synth {
    let mut s = Synth::new(SR);
    s.program_change(0, program);
    s.control_change(0, 91, 0); // dry, for clean measurements
    s
  }

  fn sounding(s: &Synth, note: u8) -> bool {
    s.voices.iter().any(|v| v.note == note && !v.released)
  }

  #[test]
  fn sostenuto_holds_only_the_notes_down_when_pressed() {
    let mut s = synth(0);
    s.note_on(0, 60, 100);
    s.control_change(0, 66, 127);
    s.note_on(0, 64, 100);
    s.note_off(0, 60);
    s.note_off(0, 64);
    assert!(sounding(&s, 60), "sostenuto releases the captured note");
    assert!(!sounding(&s, 64), "a later note is held too");
    // Sustain on top: released only when both pedals are up.
    s.control_change(0, 64, 127);
    s.control_change(0, 66, 0);
    assert!(sounding(&s, 60));
    s.control_change(0, 64, 0);
    assert!(!sounding(&s, 60));
  }

  #[test]
  fn soft_pedal_plays_softer() {
    let level = |soft: bool| {
      let mut s = synth(0);
      s.control_change(0, 67, if soft { 127 } else { 0 });
      s.note_on(0, 60, 100);
      rms(&run(&mut s, 0.5))
    };
    let ratio = level(true) / level(false);
    assert!(ratio < 0.8 && ratio > 0.3, "soft/normal = {ratio}");
  }

  #[test]
  fn pressure_swells_a_sustained_note() {
    for (name, prog) in [("lead", 80), ("strings", 48), ("sax", 65)] {
      let mut s = synth(prog);
      s.note_on(0, 60, 80);
      let before = rms(&run(&mut s, 0.6)[(0.4 * SR) as usize * 2..]);
      s.channel_pressure(0, 127);
      let after = rms(&run(&mut s, 0.4)[(0.2 * SR) as usize * 2..]);
      assert!(after > before * 1.15, "{name}: {before} → {after}");
    }
  }

  #[test]
  fn full_pressure_does_not_overblow_the_saxes() {
    // Pressure blows harder, but must not push a sax off pitch or into an
    // upper register (the checks of `self_oscillating_instruments_speak_in_tune`).
    use patches::sound_tests::{harmonics_db, pitch_near};
    for (prog, notes) in [
      (64, [57, 87]),
      (65, [49, 81]),
      (66, [44, 76]),
      (67, [36, 69]),
    ] {
      for note in notes {
        let mut s = synth(prog);
        s.channel_pressure(0, 127);
        s.note_on(0, note, 120);
        let x = left(&run(&mut s, 1.0));
        let seg = &x[(0.35 * SR) as usize..(0.95 * SR) as usize];
        let f = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        let tag = format!("program {prog} note {note}");
        let cents = 1200.0 * (pitch_near(seg, f) / f).log2();
        assert!(cents.abs() < 12.0, "{tag}: {cents:+.1} cents");
        let h = harmonics_db(seg, f, 6);
        assert!(h[0].max(h[2]).max(h[4]) > -15.0, "{tag}: octave up ({h:?})");
        assert!(h[0].max(h[1]) > -15.0, "{tag}: twelfth up ({h:?})");
      }
    }
  }

  #[test]
  fn poly_pressure_targets_one_note() {
    let mut s = synth(80);
    s.note_on(0, 60, 80);
    s.note_on(0, 67, 80);
    s.poly_pressure(0, 67, 100);
    for v in &s.voices {
      let want = if v.note == 67 { 100.0 / 127.0 } else { 0.0 };
      assert_eq!(v.st.pressure, want, "note {}", v.note);
    }
  }

  #[test]
  fn portamento_glides_to_the_new_note() {
    let mut s = synth(80);
    s.control_change(0, 65, 127);
    s.control_change(0, 5, 70);
    s.note_on(0, 60, 100);
    run(&mut s, 0.3);
    s.note_off(0, 60);
    s.note_on(0, 72, 100);
    let out = left(&run(&mut s, 1.5));
    let early = freq(&out[(0.02 * SR) as usize..(0.06 * SR) as usize]);
    let late = freq(&out[(1.2 * SR) as usize..]);
    let c5 = 523.25;
    assert!(early < c5 * 0.85, "starts near the old note: {early} Hz");
    assert!((late / c5 - 1.0).abs() < 0.01, "arrives: {late} Hz");
  }

  #[test]
  fn rpn_tuning_and_bend_range() {
    let pitch = |setup: &dyn Fn(&mut Synth)| {
      let mut s = synth(80);
      setup(&mut s);
      s.note_on(0, 69, 100);
      freq(&left(&run(&mut s, 0.5))[(0.2 * SR) as usize..])
    };
    let rpn = |s: &mut Synth, lsb: u8, msb_val: u8, lsb_val: Option<u8>| {
      s.control_change(0, 101, 0);
      s.control_change(0, 100, lsb);
      s.control_change(0, 6, msb_val);
      if let Some(l) = lsb_val {
        s.control_change(0, 38, l);
      }
    };
    let a = pitch(&|_| {});
    assert!((a / 440.0 - 1.0).abs() < 0.005, "A4 = {a}");
    let up = pitch(&|s| rpn(s, 2, 64 + 12, None));
    assert!((up / 880.0 - 1.0).abs() < 0.005, "coarse +12: {up}");
    let fine = pitch(&|s| rpn(s, 1, 96, Some(0))); // +50 cents
    let cents = 1200.0 * (fine / 440.0).log2();
    assert!((cents - 50.0).abs() < 3.0, "fine: {cents} cents");
    let bent = pitch(&|s| {
      rpn(s, 0, 12, None);
      s.pitch_bend(0, -1.0);
    });
    assert!((bent / 220.0 - 1.0).abs() < 0.005, "bend −12: {bent}");
    // Data increment adds a semitone to the bend range.
    let mut s = synth(80);
    rpn(&mut s, 0, 2, None);
    s.control_change(0, 96, 0);
    assert_eq!(s.channels[0].bend_range(), 3.0);
    // RPN null, and CC121, deselect the parameter.
    s.control_change(0, 101, 127);
    s.control_change(0, 100, 127);
    s.control_change(0, 6, 24);
    assert_eq!(s.channels[0].bend_range(), 3.0);
    rpn(&mut s, 0, 5, None);
    s.control_change(0, 121, 0);
    s.control_change(0, 6, 24);
    assert_eq!(s.channels[0].bend_range(), 5.0);
  }

  #[test]
  fn mono_mode_plays_one_note_and_falls_back() {
    let mut s = synth(80);
    s.control_change(0, 126, 1);
    s.note_on(0, 60, 100);
    s.note_on(0, 64, 100);
    assert!(!sounding(&s, 60) && sounding(&s, 64));
    s.note_off(0, 64);
    assert!(sounding(&s, 60), "returns to the key still held");
    // Mode messages imply all notes off.
    s.control_change(0, 127, 0);
    assert!(!sounding(&s, 60));
    s.note_on(0, 67, 100);
    s.note_on(0, 71, 100);
    assert!(sounding(&s, 67) && sounding(&s, 71), "poly again");
  }

  #[test]
  fn bank_select_switches_rhythm_channels() {
    let mut s = synth(0);
    s.control_change(0, 0, 120);
    s.program_change(0, 0);
    assert!(s.channels[0].is_drums);
    s.control_change(9, 0, 121);
    s.program_change(9, 0);
    assert!(!s.channels[9].is_drums);
  }

  #[test]
  fn sysex_resets_and_master_controls() {
    let mut s = synth(40);
    s.control_change(0, 7, 20);
    s.sysex(&[0x7E, 0x7F, 0x09, 0x01]); // GM System On
    assert_eq!(s.channels[0].program, 0);
    assert_eq!(s.channels[0].volume, 100.0 / 127.0);
    // GS: part 1 (channel 0) as a rhythm part, then GS reset.
    s.sysex(&[0x41, 0x10, 0x42, 0x12, 0x40, 0x11, 0x15, 0x01, 0x19]);
    assert!(s.channels[0].is_drums);
    s.sysex(&[0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, 0x41]);
    assert!(!s.channels[0].is_drums);
    // XG drum part mode.
    s.sysex(&[0x43, 0x10, 0x4C, 0x08, 0x02, 0x07, 0x01]);
    assert!(s.channels[2].is_drums);
    // Universal master volume at half.
    let level = |sx: &[u8]| {
      let mut s = synth(80);
      s.sysex(sx);
      s.note_on(0, 60, 60);
      rms(&run(&mut s, 0.3))
    };
    let full = level(&[]);
    let half = level(&[0x7F, 0x7F, 0x04, 0x01, 0x7F, 0x3F]);
    assert!((half / full - 0.5).abs() < 0.05, "{half} / {full}");
    // Universal master coarse tuning: +12 semitones.
    let mut s = synth(80);
    s.sysex(&[0x7F, 0x7F, 0x04, 0x04, 0x00, 64 + 12]);
    s.note_on(0, 69, 100);
    let f = freq(&left(&run(&mut s, 0.5))[(0.2 * SR) as usize..]);
    assert!((f / 880.0 - 1.0).abs() < 0.005, "master coarse: {f}");
  }

  #[test]
  fn release_controls_shorten_and_lengthen_release() {
    // Warm pad, 1.2 s release: energy 0.3–0.6 s after key-up.
    let tail = |setup: &dyn Fn(&mut Synth), rel_vel: u8| {
      let mut s = synth(89);
      setup(&mut s);
      s.note_on(0, 60, 100);
      run(&mut s, 1.0);
      s.note_off_velocity(0, 60, rel_vel);
      rms(&run(&mut s, 0.6)[(0.3 * SR) as usize * 2..])
    };
    let base = tail(&|_| {}, 64);
    assert!(tail(&|_| {}, 127) < base * 0.8, "fast key release");
    assert!(tail(&|_| {}, 1) > base * 1.1, "slow key release");
    assert!(
      tail(&|s| s.control_change(0, 72, 0), 64) < base * 0.5,
      "CC72 0"
    );
    assert!(
      tail(&|s| s.control_change(0, 72, 127), 64) > base * 1.2,
      "CC72 127"
    );
  }

  #[test]
  fn attack_and_decay_controllers() {
    let onset = |attack: u8| {
      let mut s = synth(80);
      s.control_change(0, 73, attack);
      s.note_on(0, 60, 100);
      rms(&run(&mut s, 0.02))
    };
    assert!(onset(127) < onset(64) * 0.6, "slow attack");
    let ring = |decay: u8| {
      let mut s = synth(0);
      s.control_change(0, 75, decay);
      s.note_on(0, 48, 100);
      let out = run(&mut s, 3.0);
      rms(&out[(2.5 * SR) as usize * 2..])
        / rms(&out[..(0.5 * SR) as usize * 2])
    };
    assert!(ring(0) < ring(64) * 0.5, "short decay");
  }

  /// Brightness: RMS of the first difference over RMS (a +6 dB/oct tilt;
  /// in Hz-like units, ≈ the RMS frequency × 2π/sr).
  fn tilt(x: &[f32]) -> f32 {
    let d: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&d) / rms(x)
  }

  #[test]
  fn brightness_darkens_and_brightens() {
    // Lead (own filter), piano and strings (tone stage), well above the
    // fundamental so the centroid can move.
    for prog in [80, 0, 48] {
      let c = |b: u8| {
        let mut s = synth(prog);
        s.control_change(0, 74, b);
        s.note_on(0, 72, 100);
        let out = left(&run(&mut s, 0.4));
        tilt(&out[(0.2 * SR) as usize..])
      };
      let (dark, mid, bright) = (c(10), c(64), c(127));
      assert!(dark < mid * 0.85, "program {prog}: {dark} vs {mid}");
      assert!(bright > mid * 1.03, "program {prog}: {bright} vs {mid}");
    }
  }

  #[test]
  fn vibrato_controllers_and_modulation_depth() {
    // Pitch spread over a held lead note (zero-crossing periods).
    let wobble = |setup: &dyn Fn(&mut Synth)| {
      let mut s = synth(80);
      setup(&mut s);
      s.note_on(0, 69, 100);
      let out = left(&run(&mut s, 1.5));
      let seg = &out[(0.5 * SR) as usize..];
      let w = (0.05 * SR) as usize;
      let f: Vec<f32> =
        seg.chunks(w).filter(|c| c.len() == w).map(freq).collect();
      let max = f.iter().cloned().fold(f32::MIN, f32::max);
      let min = f.iter().cloned().fold(f32::MAX, f32::min);
      1200.0 * (max / min).log2()
    };
    let none = wobble(&|_| {});
    let depth = wobble(&|s| s.control_change(0, 77, 127));
    let wheel = wobble(&|s| s.control_change(0, 1, 127));
    let deeper = wobble(&|s| {
      s.control_change(0, 1, 127);
      s.control_change(0, 101, 0);
      s.control_change(0, 100, 5);
      s.control_change(0, 6, 1); // 100 cents
    });
    assert!(none < 3.0, "no vibrato: {none} cents");
    assert!(depth > 15.0, "CC77: {depth} cents");
    assert!(wheel > 15.0, "mod wheel: {wheel} cents");
    assert!(deeper > wheel * 1.5, "RPN 5: {deeper} vs {wheel}");
  }

  #[test]
  fn chorus_widens_a_centred_voice() {
    let side = |chorus: u8| {
      let mut s = synth(80);
      s.control_change(0, 93, chorus);
      s.note_on(0, 60, 100);
      let out = run(&mut s, 0.5);
      let d: Vec<f32> = out.chunks(2).map(|f| f[0] - f[1]).collect();
      rms(&d)
    };
    assert!(side(0) < 1e-6);
    assert!(side(127) > 0.01, "{}", side(127));
  }

  #[test]
  fn drum_nrpns_and_hi_hat_pedal() {
    let kick = |level: Option<u8>| {
      let mut s = Synth::new(SR);
      if let Some(l) = level {
        s.control_change(9, 99, 26);
        s.control_change(9, 98, 36);
        s.control_change(9, 6, l);
      }
      s.note_on(9, 36, 100);
      rms(&run(&mut s, 0.3))
    };
    assert!(kick(Some(32)) < kick(None) * 0.35);
    // Reverb send NRPN: a dry kick has no reverb tail.
    let mut s = Synth::new(SR);
    s.control_change(9, 99, 29);
    s.control_change(9, 98, 36);
    s.control_change(9, 6, 0);
    s.note_on(9, 36, 100);
    run(&mut s, 0.1);
    assert_eq!(s.voices[0].st.reverb_send, 0.0);
    // Pedal closed: the open hat plays closed.
    let mut s = Synth::new(SR);
    s.control_change(9, 4, 127);
    s.note_on(9, 46, 100);
    assert_eq!(s.voices[0].note, 42);
  }

  #[test]
  fn drum_kits_and_drum_pitch() {
    let hit = |setup: &dyn Fn(&mut Synth), key: u8| {
      let mut s = Synth::new(SR);
      s.control_change(9, 91, 0);
      setup(&mut s);
      s.note_on(9, key, 100);
      left(&run(&mut s, 0.4))
    };
    // TR-808 kit: a different kick.
    let std_kick = hit(&|_| {}, 36);
    let tr808 = hit(&|s| s.program_change(9, 25), 36);
    let diff: f32 = std_kick
      .iter()
      .zip(&tr808)
      .map(|(a, b)| (a - b).abs())
      .sum();
    assert!(diff > 1.0, "808 kick equals the standard kick");
    // SFX kit: a key with no sound is silent.
    assert_eq!(rms(&hit(&|s| s.program_change(9, 56), 52)), 0.0);
    // Drum pitch NRPN: a tom an octave up is brighter.
    let tom = hit(&|_| {}, 45);
    let up = hit(
      &|s| {
        s.control_change(9, 99, 24);
        s.control_change(9, 98, 45);
        s.control_change(9, 6, 76);
      },
      45,
    );
    assert!(
      tilt(&up) > tilt(&tom) * 1.4,
      "{} vs {}",
      tilt(&up),
      tilt(&tom)
    );
    // A melodic channel switched to drums by bank select plays the kit.
    let ch0 = {
      let mut s = Synth::new(SR);
      s.control_change(0, 91, 0);
      s.control_change(0, 0, 127);
      s.program_change(0, 25);
      s.note_on(0, 36, 100);
      left(&run(&mut s, 0.4))
    };
    assert_eq!(ch0, tr808);
  }

  #[test]
  fn breath_controller_shapes_winds_but_a_stray_zero_does_not_mute() {
    let mut s = synth(73); // flute
    s.control_change(0, 2, 0);
    s.note_on(0, 72, 100);
    let on = rms(&run(&mut s, 0.6)[(0.3 * SR) as usize * 2..]);
    assert!(on > 1e-3, "a zero before any breath must not mute");
    s.control_change(0, 2, 127);
    s.control_change(0, 2, 0);
    let off = rms(&run(&mut s, 0.4)[(0.2 * SR) as usize * 2..]);
    assert!(off < on * 0.05, "breath 0 silences: {off} vs {on}");
  }
}
