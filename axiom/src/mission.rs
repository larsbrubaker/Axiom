//! The missions down the mine: what each is called, the job it is, its cavern, and how quick is
//! good. Everybody flies on the same side. A job is a small game about hauling or throwing;
//! `rules::mine` says how each goes, and a mission is one of them in a place of its own.

use crate::flight::HZ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Bring every crystal to the furnace; they break if they are knocked about.
    Haul,
    /// Break every gate with the ram.
    Gates,
    /// Catch what falls from the roof before it lands, and put it out.
    Embers,
    /// Bring every dead lamp its power.
    Cells,
    /// Fly through every beacon.
    Beacons,
    /// Knock down what lives there.
    Hunt,
}

pub struct Mission {
    pub name: &'static str,
    /// What to do, in a line.
    pub how: &'static str,
    pub job: Job,
    /// What is counted: how it is written over the count, and how many are enough.
    pub count: &'static str,
    pub goal: u32,
    /// Seconds there are, and those for a gold and a silver medal.
    pub seconds: u32,
    pub gold: u32,
    pub silver: u32,
    pub level: &'static str,
}

pub const MISSIONS: [Mission; 12] = [
    Mission {
        name: "Glass Harvest",
        how: "Haul every crystal into the furnace. Gently: they break.",
        job: Job::Haul,
        count: "Crystals",
        goal: 4,
        seconds: 180,
        gold: 45,
        silver: 75,
        level: include_str!("../levels/glass_harvest.arena"),
    },
    Mission {
        name: "Knock Knock",
        how: "Wind up the ram and throw it at the gates. Break them all.",
        job: Job::Gates,
        count: "Gates",
        goal: 4,
        seconds: 180,
        gold: 60,
        silver: 95,
        level: include_str!("../levels/knock_knock.arena"),
    },
    Mission {
        name: "Hot Rain",
        how: "Catch the embers before they land, and drop them in the cooler.",
        job: Job::Embers,
        count: "Caught",
        goal: 8,
        seconds: 180,
        gold: 45,
        silver: 70,
        level: include_str!("../levels/hot_rain.arena"),
    },
    Mission {
        name: "Something Stirs",
        how: "Haul the crystals home. Do not wake what sleeps down there.",
        job: Job::Haul,
        count: "Crystals",
        goal: 4,
        seconds: 180,
        gold: 60,
        silver: 95,
        level: include_str!("../levels/something_stirs.arena"),
    },
    Mission {
        name: "Lights Out",
        how: "Bring each dead lamp a power cell.",
        job: Job::Cells,
        count: "Lamps",
        goal: 4,
        seconds: 180,
        gold: 35,
        silver: 55,
        level: include_str!("../levels/lights_out.arena"),
    },
    Mission {
        name: "Short Fuse",
        how: "Taking a charge lights it: eight seconds. Throw it at the gates.",
        job: Job::Gates,
        count: "Gates",
        goal: 3,
        seconds: 180,
        gold: 35,
        silver: 60,
        level: include_str!("../levels/short_fuse.arena"),
    },
    Mission {
        name: "Lamplighter",
        how: "Fly through every beacon. Nothing to haul: just fly.",
        job: Job::Beacons,
        count: "Beacons",
        goal: 10,
        seconds: 120,
        gold: 20,
        silver: 32,
        level: include_str!("../levels/lamplighter.arena"),
    },
    Mission {
        name: "Night Shift",
        how: "Embers again, the cooler high up, and you are not alone.",
        job: Job::Embers,
        count: "Caught",
        goal: 8,
        seconds: 180,
        gold: 40,
        silver: 65,
        level: include_str!("../levels/night_shift.arena"),
    },
    Mission {
        name: "Break In",
        how: "Ram the gates down, then haul home what is behind them.",
        job: Job::Haul,
        count: "Crystals",
        goal: 3,
        seconds: 240,
        gold: 90,
        silver: 140,
        level: include_str!("../levels/break_in.arena"),
    },
    Mission {
        name: "Pest Control",
        how: "Throw a ram at them, or them at a wall. Three hits each.",
        job: Job::Hunt,
        count: "Down",
        goal: 2,
        seconds: 240,
        gold: 75,
        silver: 130,
        level: include_str!("../levels/pest_control.arena"),
    },
    Mission {
        name: "The Nest",
        how: "Five dead lamps, and they live between them.",
        job: Job::Cells,
        count: "Lamps",
        goal: 5,
        seconds: 240,
        gold: 75,
        silver: 120,
        level: include_str!("../levels/the_nest.arena"),
    },
    Mission {
        name: "The Heart",
        how: "Haul the heart of the mine up the shaft. It is heavy.",
        job: Job::Haul,
        count: "Heart",
        goal: 1,
        seconds: 240,
        gold: 28,
        silver: 50,
        level: include_str!("../levels/the_heart.arena"),
    },
];

/// How many embers may land before the job is lost.
pub const LANDED: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medal {
    Gold,
    Silver,
    Bronze,
}

impl Medal {
    pub fn name(self) -> &'static str {
        match self {
            Medal::Gold => "Gold",
            Medal::Silver => "Silver",
            Medal::Bronze => "Bronze",
        }
    }

    /// sRGB.
    pub fn rgb(self) -> u32 {
        match self {
            Medal::Gold => 0xFFC81A,
            Medal::Silver => 0xD5E2EE,
            Medal::Bronze => 0xE08A4A,
        }
    }
}

impl Mission {
    /// What finishing in so many ticks earns.
    pub fn medal(&self, ticks: u32) -> Medal {
        match ticks {
            t if t <= self.gold * HZ => Medal::Gold,
            t if t <= self.silver * HZ => Medal::Silver,
            _ => Medal::Bronze,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quicker_is_better() {
        for m in &MISSIONS {
            assert!(m.gold < m.silver && m.silver < m.seconds, "{}", m.name);
            let medals = [m.gold, m.gold + 1, m.silver + 1].map(|s| m.medal(s * HZ));
            assert_eq!(medals, [Medal::Gold, Medal::Silver, Medal::Bronze]);
        }
    }
}
