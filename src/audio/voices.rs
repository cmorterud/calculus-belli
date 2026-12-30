//! Sounds that play once: the fighting, and the two great explosions, a commander's and a
//! strategic missile's. Each is struck softly, never switched on, so that nothing clicks; the
//! fighting is low-passed and soft, a battle heard rather than a barrage. Only the commander's
//! explosion and the strategic missile's are loud, and they dip everything else while they last.

use super::{advance, arms, sine, LowPass, Noise};
use crate::render::instances::Gunnery;

/// A sound that plays once.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum OneShot {
    /// A gun firing, from 0, the lightest, to 1, the heaviest.
    Gun(f32),
    /// A Survey Directorate gun firing, by size as `Gun`: a clean electric snap, a quick falling
    /// chirp off its field, and a tight thump, with no puff of powder.
    SurveyGun(f32),
    /// A Breakers' Union rail gun firing, by size as `Gun`: a dry crack, a zip that rises as the
    /// slug runs up the rails, and a short thud, with no puff of powder.
    RailGun(f32),
    /// A laser's beam striking. This and the rest with a `Gunnery` sound their faction's own
    /// (`arms`).
    Laser(Gunnery),
    /// A cruise missile, or one that steers itself at an aircraft, leaving its launcher.
    Missile(Gunnery),
    /// A torpedo going into the water: a gulp of air let go, and a soft rush of bubbles after it.
    Torpedo,
    /// An artillery installation, or a T4 unit's howitzer, firing: a hard report, a deep boom, and its echo rolling back.
    /// `size` from 0 to 1, the T3's; `far` from 0, beside it, to 1, as far as it is heard, which
    /// dulls it. Each is a little different from the last (`Voice::vary`), so that a battery
    /// firing all match never repeats one sound.
    Artillery { size: f32, far: f32, gunnery: Gunnery },
    /// A shell or missile striking, by the size of its blast, from 0 to 1.
    Impact(f32, Gunnery),
    /// A shell or missile stopped by a shield, by how heavy it is, from 0 to 1: a dull knock and
    /// the dome ringing with it, wavering as it dies away. No burst of earth and metal.
    ShieldStrike(f32),
    /// A shield breaking, by the size of its dome, from 0 to 1: a crackle as it comes apart, and
    /// its hum running down to nothing.
    ShieldDown(f32),
    /// A shield coming up, by the size of its dome, from 0 to 1: its hum rising, and settling.
    ShieldUp(f32),
    /// A unit destroyed, by its size, from 0 to 1.
    Destroyed(f32, Gunnery),
    /// A commander blowing up as it dies.
    CommanderExplosion(Gunnery),
    /// A strategic missile striking.
    Nuke(Gunnery),
    /// A strategic missile launched, or a T4 artillery piece begun or finished, by anyone: a low,
    /// soft warning.
    LaunchWarning,
    /// The match's opening (`render::planetfall`): a drop pod's re-entry, a roar that swells as
    /// it comes down and darkens as it slows.
    Reentry,
    /// Its retro-rockets firing: a hard, rough burn, braking it over the ground.
    RetroBurn,
    /// It touching down: a heavy, deep thud and earth thrown up, short of a great explosion.
    Touchdown,
    /// Its sides blowing open: the crack of the bolts, a rush of steam, and the clang of the
    /// plates falling flat.
    PodOpen,
    /// An order given: one soft cue for the whole click, however many units it moves, by what
    /// was ordered.
    Order(Cue),
    /// A button pressed: the faintest tick.
    Click,
    /// Units or base under attack away from the commander (`crate::alerts`): two soft notes
    /// rising, once, well under the commander's alarm.
    Alert,
}

/// What an order cue says. Each is short and soft, under the selection cue, and differs from
/// the others in shape as well as pitch, so that an order can be told by ear without being
/// loud.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Go somewhere: a move, a rally point, a patrol. Two quick notes, rising.
    Move,
    /// Fight: an attack or an attack-move. A low, firm double tick.
    Attack,
    /// Help or ride: assist, repair, reclaim, board, refuel. One warm note.
    Support,
    /// Build or upgrade: a bright, short tick.
    Build,
    /// The click arrived but ordered nothing: two soft notes, falling.
    Refused,
}

impl OneShot {
    /// The two great explosions, which are loud and dip everything else.
    pub const fn is_great(self) -> bool {
        matches!(self, Self::CommanderExplosion(_) | Self::Nuke(_))
    }

    /// Whose way of firing it is heard in, for the sounds each faction has its own of. The guns
    /// have a sound for each instead, and the rest are the same for all.
    pub(super) const fn gunnery(self) -> Gunnery {
        match self {
            Self::Laser(gunnery) | Self::Missile(gunnery) | Self::Artillery { gunnery, .. } | Self::Impact(_, gunnery) | Self::Destroyed(_, gunnery) | Self::CommanderExplosion(gunnery) | Self::Nuke(gunnery) => gunnery,
            _ => Gunnery::Powder,
        }
    }

    /// The interface's own cues, orders and buttons, which never crowd each other
    /// (`Synth::play`).
    pub const fn is_interface(self) -> bool {
        matches!(self, Self::Order(_) | Self::Click)
    }

    /// How long it lasts, in seconds.
    pub fn seconds(self) -> f32 {
        match self {
            Self::Gun(size) => 0.22 + 0.3 * size,
            Self::SurveyGun(size) => 0.25 + 0.3 * size,
            Self::RailGun(size) => 0.3 + 0.3 * size,
            Self::Laser(_) => 0.3,
            Self::Missile(_) => 1.0,
            Self::Torpedo => 0.7,
            Self::Artillery { size, .. } => 1.7 + 1.1 * size,
            Self::Impact(size, _) => 0.45 + 0.9 * size,
            Self::ShieldStrike(size) => 0.4 + 0.6 * size,
            Self::ShieldDown(size) => 0.8 + 0.7 * size,
            Self::ShieldUp(size) => 0.8 + 0.4 * size,
            Self::Destroyed(size, _) => 0.7 + 1.3 * size,
            Self::CommanderExplosion(_) => 4.0,
            Self::Nuke(_) => 10.0,
            Self::LaunchWarning => WARNING_STEP * WARNING_NOTES as f32,
            Self::Reentry => 3.4,
            Self::RetroBurn => 1.3,
            Self::Touchdown => 2.6,
            Self::PodOpen => 1.8,
            Self::Order(Cue::Move) => 0.16,
            Self::Order(Cue::Attack) => 0.14,
            Self::Order(Cue::Support) => 0.16,
            Self::Order(Cue::Build) => 0.09,
            Self::Order(Cue::Refused) => 0.24,
            Self::Click => 0.035,
            Self::Alert => 0.5,
        }
    }

    /// How far it dips everything else, as a share of its level, and for how long, in seconds.
    pub const fn dips(self) -> Option<(f32, f32)> {
        match self {
            Self::CommanderExplosion(_) => Some((0.45, 3.0)),
            Self::Nuke(_) => Some((0.3, 6.0)),
            _ => None,
        }
    }

    /// How loud it is struck: heavier guns, bigger blasts, and bigger units a little louder.
    fn gain(self) -> f32 {
        match self {
            Self::Gun(size) | Self::SurveyGun(size) | Self::RailGun(size) => 0.075 * (0.8 + 0.4 * size),
            Self::Laser(_) => 0.06,
            Self::Missile(_) => 0.07,
            Self::Torpedo => 0.06,
            // Above a gun's, below a great explosion's; dulled with distance, struck softer.
            Self::Artillery { size, far, .. } => 0.09 * (0.75 + 0.25 * size) * (1.0 - 0.35 * far),
            Self::Impact(size, _) => 0.09 * (0.8 + 0.45 * size),
            Self::ShieldStrike(size) => 0.075 * (0.8 + 0.5 * size),
            Self::ShieldDown(size) => 0.1 * (0.8 + 0.4 * size),
            Self::ShieldUp(size) => 0.055 * (0.8 + 0.4 * size),
            // A bigger unit's boom is darker, which carries less: it is struck harder to make up.
            Self::Destroyed(size, _) => 0.09 * (0.75 + 0.6 * size),
            Self::CommanderExplosion(_) => 0.55,
            Self::Nuke(_) => 0.7,
            Self::LaunchWarning => 0.14,
            Self::Reentry => 0.16,
            Self::RetroBurn => 0.14,
            Self::Touchdown => 0.38,
            Self::PodOpen => 0.12,
            // Under the selection cue (0.14): heard after every click, so never insistent.
            Self::Order(Cue::Refused) => 0.07,
            Self::Order(_) => 0.08,
            Self::Click => 0.05,
            Self::Alert => 0.16,
        }
    }
}

/// The launch warning: two low notes, high then low, three times.
const WARNING_NOTES: u32 = 6;
const WARNING_STEP: f32 = 0.42;
const WARNING_NOTE: f32 = 0.34;

/// A sound to play once: which, how loud from 0 to 1, and where across the screen.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SoundEvent {
    pub sound: OneShot,
    pub gain: f32,
    pub pan: f32,
}

/// A one-shot sound playing.
#[derive(Clone, Debug)]
pub(super) struct Voice {
    pub event: SoundEvent,
    /// Samples played, counted whole: a time added up a sample at a time drifts, and a sound
    /// ten seconds long ran over by a twentieth of a second.
    played: u32,
    rate: f32,
    noise: Noise,
    /// Two low-passes for the noise, a third for a deep rumble, two more for the echoes of an
    /// artillery report, and two oscillators.
    filters: [LowPass; 5],
    phases: [f32; 2],
    /// From 0 to 1, from its seed: how this one differs from the last of its kind.
    vary: f32,
}

/// Rises over `attack`, dies away by `decay`, and fades to nothing at `length`: never switched on
/// or off.
pub(super) fn envelope(age: f32, attack: f32, decay: f32, length: f32) -> f32 {
    (age / attack).min(1.0) * (-age / decay).exp() * ((length - age) / 0.05).clamp(0.0, 1.0)
}

/// A low-pass whose cutoff moves as the sound goes on.
pub(super) fn moving(filter: &mut LowPass, cutoff: f32, input: f32, rate: f32) -> f32 {
    filter.gain = 1.0 - (-std::f32::consts::TAU * cutoff / rate).exp();
    filter.run(input)
}

impl Voice {
    pub fn new(event: SoundEvent, seed: u32, rate: f32) -> Self {
        let vary = (seed >> 8) as f32 / (1u32 << 24) as f32;
        Self { event, played: 0, rate, noise: Noise(seed | 1), filters: [LowPass::new(1_000.0, rate); 5], phases: [0.0; 2], vary }
    }

    /// How long it has played, in seconds.
    pub fn age(&self) -> f32 {
        self.played as f32 / self.rate
    }

    /// Whether it has finished.
    pub fn done(&self) -> bool {
        self.age() >= self.event.sound.seconds()
    }

    /// The next sample, before its gain and place across the screen.
    pub fn next(&mut self) -> f32 {
        let (age, rate) = (self.age(), self.rate);
        self.played = self.played.saturating_add(1);
        let sound = self.event.sound;
        let length = sound.seconds();
        if age >= length {
            return 0.0;
        }
        let white = self.noise.next();
        let vary = self.vary;
        // The Directorate's and the Breakers' own; what follows is the Garrison's, or everyone's.
        if let Some(out) = arms::next(sound, &mut arms::Moment { age, length, rate, white, vary, filters: &mut self.filters }) {
            return out * sound.gain();
        }
        let [first, second, deep, echo, roll] = &mut self.filters;
        let [tone, other] = &mut self.phases;
        // Noise through two low-passes in a row, its cutoff moving: a soft rush, never a hiss.
        let mut rush = |cutoff: f32| moving(second, cutoff, moving(first, cutoff, white, rate), rate);
        let out = match sound {
            // A soft thump and a puff, lower and longer for heavier guns.
            OneShot::Gun(size) => {
                let pitch = (150.0 - 70.0 * size) * (0.7 + 0.3 * (-age / 0.03).exp());
                let thump = sine(advance(tone, pitch, rate));
                let puff = rush(1_300.0 - 700.0 * size) * 4.0;
                envelope(age, 0.003, 0.04 + 0.07 * size, length) * (0.65 * thump + 0.9 * puff)
            }
            // A crack of bright noise gone at once, a chirp falling fast through the middle of the
            // range, ringing a little on an off-key partial, and a tight low thump under it, lower
            // and longer for heavier guns. No rush of powder smoke after it.
            OneShot::SurveyGun(size) => {
                let crack = (rush(3_200.0) - moving(deep, 1_200.0, white, rate)) * 3.0 * envelope(age, 0.004, 0.01, length);
                let fall = (-age / (0.035 + 0.03 * size)).exp();
                let chirp_pitch = (560.0 - 260.0 * size) * (0.4 + 1.3 * fall) * (0.95 + 0.1 * vary);
                let chirp = (sine(advance(tone, chirp_pitch, rate)) + 0.25 * sine(advance(other, chirp_pitch * 2.71, rate)) * fall) * envelope(age, 0.004, 0.04 + 0.04 * size, length);
                // The field ringing down after it, low, longer for heavier guns.
                let ring_pitch = (130.0 - 75.0 * size) * (0.8 + 0.2 * fall);
                let ring = (ring_pitch * age * std::f32::consts::TAU).sin() * envelope(age, 0.006, 0.03 + 0.12 * size, length);
                0.5 * crack + 0.75 * chirp + 0.6 * ring
            }
            // The Directorate's the other way up: a dry crack, a zip that climbs through the middle
            // of the range in a few hundredths of a second and is gone, so that it never whines, and
            // a thud under it as the gun takes the kick, lower and longer for heavier guns.
            OneShot::RailGun(size) => {
                let crack = (rush(2_600.0) - moving(deep, 900.0, white, rate)) * 3.0 * envelope(age, 0.007, 0.012 + 0.01 * size, length);
                let climb = 1.0 - (-age / (0.03 + 0.025 * size)).exp();
                let zip_pitch = (250.0 - 110.0 * size) * (0.6 + 1.7 * climb) * (0.94 + 0.12 * vary);
                let zip = sine(advance(tone, zip_pitch, rate)) * envelope(age, 0.007, 0.028 + 0.03 * size, length);
                let thud_pitch = (118.0 - 62.0 * size) * (0.75 + 0.25 * (1.0 - climb));
                let thud = sine(advance(other, thud_pitch, rate)) * envelope(age, 0.006, 0.04 + 0.11 * size, length);
                1.3 * crack + 0.95 * zip + 0.5 * thud
            }
            // A soft, falling "fsss": noise whose brightness falls away at once. No tone in it.
            OneShot::Laser(_) => {
                let cutoff = 700.0 + 1_400.0 * (-age / 0.06).exp();
                let hiss = rush(cutoff) - moving(deep, 500.0, white, rate) * 0.5;
                envelope(age, 0.006, 0.08, length) * hiss * 4.5
            }
            // A whoosh that brightens as the missile leaves, over a low rumble.
            OneShot::Missile(_) => {
                let cutoff = 300.0 + 1_300.0 * (1.0 - (-age / 0.12).exp());
                let whoosh = rush(cutoff) * 4.0;
                let rumble = moving(deep, 150.0, white, rate) * 6.0;
                envelope(age, 0.03, 0.3, length) * (whoosh + 0.4 * rumble)
            }
            // A low gulp whose pitch rises as the air gets out, and bubbles rushing after it,
            // wavering, duller as they sink away.
            OneShot::Torpedo => {
                let gulp_pitch = (85.0 + 90.0 * (1.0 - (-age / 0.09).exp())) * (0.93 + 0.14 * vary);
                let gulp = sine(advance(tone, gulp_pitch, rate)) * envelope(age, 0.012, 0.07, length);
                let waver = 0.7 + 0.3 * sine(advance(other, 13.0 + 5.0 * vary, rate));
                let bubbles = rush(320.0 + 520.0 * (-age / 0.2).exp()) * 4.0 * envelope(age, 0.04, 0.2, length) * waver;
                0.6 * gulp + 0.9 * bubbles
            }
            // A hard report, a deep boom falling in pitch, a rumble under it, and the echo rolling
            // back twice, duller each time, as off hills. Its pitch, the report's edge, and the
            // echoes' timing differ a little each time; further off, the report dulls and the
            // boom and echoes carry it.
            OneShot::Artillery { size, far, .. } => {
                let low = 0.9 + 0.2 * vary;
                // The boom's pitch falls from `high` to `deep_pitch`; its phase, worked out whole,
                // so the echoes can replay it from any moment.
                let (high, deep_pitch, fall) = ((92.0 - 32.0 * size) * low, (44.0 - 12.0 * size) * low, 0.06);
                let boom_at = |since: f32| {
                    if since < 0.0 {
                        return 0.0;
                    }
                    let cycles = deep_pitch * since + (high - deep_pitch) * fall * (1.0 - (-since / fall).exp());
                    (cycles * std::f32::consts::TAU).sin() * envelope(since, 0.005, 0.22 + 0.25 * size, length)
                };
                let edge = (2_400.0 - 1_500.0 * far) * (0.85 + 0.3 * vary);
                let report = rush(edge) * 5.0 * envelope(age, 0.005, 0.018 + 0.012 * size, length) * (1.0 - 0.6 * far);
                let body = moving(deep, 150.0, white, rate) * 9.0 * envelope(age, 0.008, 0.45 + 0.5 * size, length);
                let delays = [0.2 + 0.14 * vary, 0.55 + 0.3 * (1.0 - vary)];
                let echoes = 0.38 * boom_at(age - delays[0]) + 0.2 * boom_at(age - delays[1]);
                let rumble = |since: f32| if since < 0.0 { 0.0 } else { envelope(since, 0.02, 0.3, length) };
                let muffled = moving(echo, 420.0, white, rate) * 4.0 * (0.4 * rumble(age - delays[0]) + 0.22 * rumble(age - delays[1]));
                // A low roll under it all, wavering, dying over a second or two.
                let waver = 0.7 + 0.3 * sine(advance(tone, 2.3 + 1.4 * vary, rate));
                let tail = moving(roll, 90.0, white, rate) * 10.0 * envelope(age, 0.1, 0.6 + 0.6 * size, length) * waver;
                0.9 * boom_at(age) + report + 0.55 * body + echoes + muffled * (1.0 - 0.3 * far) + 0.5 * tail
            }
            // A low thump that drops, and a dull burst, bigger and longer for a bigger blast.
            OneShot::Impact(size, _) => {
                let pitch = (115.0 - 45.0 * size) * (0.45 + 0.55 * (-age / 0.07).exp());
                let thump = sine(advance(tone, pitch, rate));
                let burst = rush((1_000.0 - 500.0 * size) * (0.4 + 0.6 * (-age / 0.15).exp())) * 4.0;
                envelope(age, 0.004, 0.08 + 0.3 * size, length) * (0.7 * thump + 0.8 * burst)
            }
            // A knock, and two notes a little apart ringing against each other, so that the dome
            // wavers, falling slightly: lower and longer for a heavier strike.
            OneShot::ShieldStrike(size) => {
                let fall = 0.85 + 0.3 * (-age / 0.05).exp();
                let pitch = (330.0 - 190.0 * size) * fall * (0.94 + 0.12 * vary);
                let ring = 0.6 * sine(advance(tone, pitch, rate)) + 0.4 * sine(advance(other, pitch * 1.52 + 9.0, rate));
                let knock = rush(700.0 - 300.0 * size) * 4.0 * envelope(age, 0.004, 0.03 + 0.04 * size, length);
                0.75 * ring * envelope(age, 0.006, 0.09 + 0.16 * size, length) + 0.6 * knock
            }
            // The hum running down, and a crackle over it that thins out.
            OneShot::ShieldDown(size) => {
                let pitch = (240.0 - 110.0 * size) * (0.3 + 0.7 * (-age / 0.28).exp());
                let hum = sine(advance(tone, pitch, rate)) + 0.4 * sine(advance(other, pitch * 1.505, rate));
                let crackle = rush(900.0) * 4.0 * envelope(age, 0.005, 0.12 + 0.08 * size, length);
                0.6 * hum * envelope(age, 0.008, 0.3 + 0.2 * size, length) + 0.7 * crackle
            }
            // The hum coming up to pitch, swelling and then settling away.
            OneShot::ShieldUp(size) => {
                let risen = 1.0 - (-age / 0.25).exp();
                let pitch = (250.0 - 110.0 * size) * (0.45 + 0.55 * risen);
                let hum = sine(advance(tone, pitch, rate)) + 0.35 * sine(advance(other, pitch * 1.5, rate));
                let left = ((length - age) / (length * 0.6)).clamp(0.0, 1.0);
                0.7 * hum * (age / 0.25).min(1.0) * left * left
            }
            // A crunching boom that darkens as it dies away, deeper for a bigger unit.
            OneShot::Destroyed(size, _) => {
                let pitch = (95.0 - 40.0 * size) * (0.45 + 0.55 * (-age / 0.12).exp());
                let thump = sine(advance(tone, pitch, rate));
                let crunch = rush((350.0 + 850.0 * (-age / 0.25).exp()) * (1.0 - 0.45 * size)) * 4.5;
                envelope(age, 0.006, 0.15 + 0.4 * size, length) * (0.55 * thump + 0.9 * crunch)
            }
            // A deep thump, a roar that darkens, and a rumble under it all.
            OneShot::CommanderExplosion(_) => {
                let pitch = 26.0 + 32.0 * (-age / 0.18).exp();
                let thump = sine(advance(tone, pitch, rate)) * envelope(age, 0.008, 0.35, length);
                let roar = rush(180.0 + 1_100.0 * (-age / 0.9).exp()) * 4.0 * envelope(age, 0.01, 1.1, length);
                let rumble = moving(deep, 90.0, white, rate) * 9.0 * envelope(age, 0.05, 1.6, length);
                0.8 * thump + 0.9 * roar + 0.6 * rumble
            }
            // The deepest thump, a roar that swells open over the first second and closes slowly,
            // and a long rumble that outlasts it.
            OneShot::Nuke(_) => {
                let pitch = 22.0 + 26.0 * (-age / 0.3).exp();
                let thump = sine(advance(tone, pitch, rate)) * envelope(age, 0.015, 0.6, length);
                let opening = (1.0 - (-age / 0.3).exp()) * (-age / 2.5).exp();
                let roar = rush(120.0 + 780.0 * opening) * 4.5 * envelope(age, 0.02, 2.8, length);
                let rumble = moving(deep, 70.0, white, rate) * 11.0 * envelope(age, 0.2, 4.0, length);
                0.8 * thump + 0.9 * roar + 0.7 * rumble
            }
            // Two low notes, high then low, three times: soft, warm, unlike the high alarm chime.
            OneShot::LaunchWarning => {
                let note = (age / WARNING_STEP) as u32;
                let within = age - note as f32 * WARNING_STEP;
                let pitch = if note.is_multiple_of(2) { 220.0 } else { 164.81 };
                let voice = sine(advance(tone, pitch, rate)) + 0.25 * sine(advance(other, pitch * 2.0, rate));
                let shape = (within / 0.03).min(1.0) * ((WARNING_NOTE - within) / 0.08).clamp(0.0, 1.0);
                voice * shape
            }
            // A rush rising out of nothing as the pod comes down, brightest at the height of its
            // fire, with a low rumble under it and a crackle on top.
            OneShot::Reentry => {
                let swell = (age / length).powf(1.6);
                let roar = rush(250.0 + 1_500.0 * swell) * 4.0;
                let rumble = moving(deep, 80.0 + 60.0 * swell, white, rate) * 8.0;
                let crackle = if white.abs() > 0.985 { white * 0.6 } else { 0.0 };
                let shape = swell * ((length - age) / 0.25).clamp(0.0, 1.0);
                shape * (roar + 0.7 * rumble + crackle * swell)
            }
            // A rough, low burn that cuts in hard and dies at touchdown.
            OneShot::RetroBurn => {
                let throb = 0.75 + 0.25 * sine(advance(tone, 31.0, rate));
                let burn = rush(650.0) * 4.0 * throb;
                let rumble = moving(deep, 110.0, white, rate) * 8.0;
                envelope(age, 0.04, 2.0, length) * (burn + 0.8 * rumble)
            }
            // A deep thump that drops, earth thrown up, and a rumble that rolls away.
            OneShot::Touchdown => {
                let pitch = 34.0 + 40.0 * (-age / 0.1).exp();
                let thump = sine(advance(tone, pitch, rate)) * envelope(age, 0.005, 0.3, length);
                let crunch = rush(300.0 + 1_100.0 * (-age / 0.2).exp()) * 4.0 * envelope(age, 0.008, 0.45, length);
                let rumble = moving(deep, 70.0, white, rate) * 10.0 * envelope(age, 0.05, 0.9, length);
                0.9 * thump + 0.8 * crunch + 0.6 * rumble
            }
            // Bolts cracking, a hiss of steam, then two clangs of the plates landing.
            OneShot::PodOpen => {
                let crack = rush(2_400.0) * 5.0 * envelope(age, 0.002, 0.03, length);
                let hiss = (rush(3_000.0) - moving(deep, 900.0, white, rate)) * 3.0 * envelope(age, 0.05, 0.5, length);
                let clang = |at: f32, phase: &mut f32| {
                    let since = age - at;
                    if since < 0.0 {
                        return 0.0;
                    }
                    let ring = sine(advance(phase, 180.0, rate)) + 0.5 * sine((*phase * 2.76).fract());
                    ring * (since / 0.004).min(1.0) * (-since / 0.18).exp()
                };
                let clangs = clang(0.55, tone) + 0.7 * clang(0.72, other);
                crack + hiss + 0.8 * clangs
            }
            // A soft note struck and ringing out at once: a sine with a little of its octave.
            OneShot::Order(cue) => {
                let note = |phase: &mut f32, pitch: f32, since: f32, ring: f32| {
                    if since < 0.0 {
                        return 0.0;
                    }
                    let voice = sine(advance(phase, pitch, rate)) + 0.15 * sine((*phase * 2.0).fract());
                    voice * (since / 0.005).min(1.0) * (-since / ring).exp()
                };
                let shape = ((length - age) / 0.02).clamp(0.0, 1.0);
                shape
                    * match cue {
                        Cue::Move => note(tone, 587.33, age, 0.035) + note(other, 783.99, age - 0.06, 0.04),
                        Cue::Attack => {
                            let thud = note(tone, 293.66, age, 0.025) + note(other, 293.66, age - 0.055, 0.03);
                            thud + rush(2_000.0) * 2.0 * envelope(age, 0.002, 0.01, length)
                        }
                        Cue::Support => note(tone, 523.25, age, 0.05) + 0.5 * note(other, 783.99, age, 0.04),
                        Cue::Build => note(tone, 1_046.5, age, 0.022) + 0.4 * note(other, 1_567.98, age, 0.015),
                        Cue::Refused => note(tone, 392.0, age, 0.05) + note(other, 311.13, age - 0.09, 0.06),
                    }
            }
            // Two soft notes rising a third, struck and ringing out like a small bell: heard,
            // but warm, and nothing like the commander's falling alarm.
            OneShot::Alert => {
                let note = |phase: &mut f32, pitch: f32, since: f32| {
                    if since < 0.0 {
                        return 0.0;
                    }
                    let voice = sine(advance(phase, pitch, rate)) + 0.2 * sine((*phase * 2.0).fract());
                    voice * (since / 0.008).min(1.0) * (-since / 0.12).exp()
                };
                ((length - age) / 0.05).clamp(0.0, 1.0) * (note(tone, 523.25, age) + note(other, 659.25, age - 0.14))
            }
            // A tiny tick of bright noise, gone in a few hundredths of a second.
            OneShot::Click => (rush(4_000.0) - moving(deep, 1_500.0, white, rate)) * 4.0 * envelope(age, 0.001, 0.006, length),
        };
        out * sound.gain()
    }
}
