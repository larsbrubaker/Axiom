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

pub const MISSIONS: [Mission; 3] = [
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
