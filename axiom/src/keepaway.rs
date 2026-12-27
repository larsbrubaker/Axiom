//! Keep Away's rules, as Hailey's: ninety seconds, one ball. Whoever last had it on their beam
//! owns it, and scores for every tick they do; thrown, it stays theirs two seconds more. While
//! the ball someone owns is in the bonus zone it earns ten times that again. The clock waits
//! until somebody moves.

use crate::flight::HZ;

/// Ninety seconds.
pub const LENGTH: u32 = 90 * HZ;
/// How long a thrown ball is still its thrower's.
const LINGER: u32 = 2 * HZ;
const BONUS: u32 = 10;
/// When the bell rings, and from when each second is counted out.
const BELL: u32 = 30 * HZ;
const COUNT: u32 = 5 * HZ;

#[derive(Clone, Debug, PartialEq)]
pub struct KeepAway {
    /// Ticks to go.
    pub left: u32,
    pub running: bool,
    pub owner: Option<usize>,
    /// Ticks the owner has left once nobody holds it.
    linger: u32,
    /// Whether the ball is earning the bonus now.
    pub bonus: bool,
    pub scores: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// The last stretch.
    Bell,
    /// One of the last seconds.
    Beep,
    Over,
}

impl KeepAway {
    pub fn new(players: usize) -> KeepAway {
        KeepAway {
            left: LENGTH,
            running: false,
            owner: None,
            linger: 0,
            bonus: false,
            scores: vec![0; players],
        }
    }

    pub fn is_over(&self) -> bool {
        self.left == 0
    }

    /// One tick, with the ball on `holder`'s beam, and in the zone or not.
    pub fn step(&mut self, holder: Option<usize>, in_zone: bool) -> Option<Call> {
        if self.is_over() {
            return None;
        }
        if holder.is_some() {
            (self.owner, self.linger) = (holder, LINGER);
        } else if self.linger > 0 {
            self.linger -= 1;
        } else {
            self.owner = None;
        }
        self.bonus = in_zone && self.owner.is_some();
        if !self.running {
            return None;
        }
        if let Some(who) = self.owner {
            self.scores[who] += 1 + if in_zone { BONUS } else { 0 };
        }
        self.left -= 1;
        match self.left {
            0 => Some(Call::Over),
            BELL => Some(Call::Bell),
            n if n <= COUNT && n % HZ == 0 => Some(Call::Beep),
            _ => None,
        }
    }

    /// Who is ahead, if anyone is alone in front.
    pub fn leader(&self) -> Option<usize> {
        let best = *self.scores.iter().max()?;
        let mut ahead = (0..self.scores.len()).filter(|i| self.scores[*i] == best);
        ahead.next().filter(|_| ahead.next().is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_ball_is_still_yours_for_two_seconds() {
        let mut k = KeepAway::new(2);
        k.running = true;
        k.step(Some(1), false);
        for _ in 0..LINGER {
            k.step(None, false);
            assert_eq!(k.owner, Some(1));
        }
        k.step(None, false);
        assert_eq!((k.owner, k.scores[1]), (None, 1 + LINGER));
    }

    #[test]
    fn the_zone_pays_ten_more_and_only_an_owned_ball_earns() {
        let mut k = KeepAway::new(2);
        k.running = true;
        k.step(None, true);
        assert_eq!(k.scores, [0, 0]);
        k.step(Some(0), true);
        assert_eq!(k.scores, [11, 0]);
        assert_eq!(k.leader(), Some(0));
    }

    #[test]
    fn it_ends_after_ninety_seconds_of_play_and_calls_the_last_ones() {
        let mut k = KeepAway::new(2);
        assert!((0..600).all(|_| k.step(None, false).is_none()) && k.left == LENGTH);
        k.running = true;
        let calls: Vec<Call> = (0..LENGTH + 9)
            .filter_map(|_| k.step(None, false))
            .collect();
        assert_eq!(calls.first(), Some(&Call::Bell));
        assert_eq!(calls.last(), Some(&Call::Over));
        assert_eq!(calls.iter().filter(|c| **c == Call::Beep).count(), 5);
        assert_eq!(k.leader(), None);
    }
}
