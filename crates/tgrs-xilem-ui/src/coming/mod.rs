//! How far something is that comes and goes by and by.

#[cfg(test)]
mod tests;

/// Something that comes by and by, and that can still be seen while it goes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Coming {
    /// It is there, and isn't going.
    there: bool,
    /// How much of it has come, from 0 to 1.
    part: f64,
}

impl Coming {
    /// It is there from now on or isn't, `at_once` or by and by; whether it moves.
    pub(crate) fn turn(&mut self, there: bool, at_once: bool) -> bool {
        self.there = there;
        if at_once {
            self.part = f64::from(u8::from(there));
        }
        self.is_moving()
    }

    /// `seconds` have passed for what `takes` so many to come and to go; whether it still moves.
    pub(crate) fn advance(&mut self, seconds: f64, takes: [f64; 2]) -> bool {
        let [comes, goes] = takes;
        let passed = if self.there {
            seconds / comes
        } else {
            -seconds / goes
        };
        self.part = (self.part + passed).clamp(0.0, 1.0);
        self.is_moving()
    }

    /// How much of it has come, from 0 to 1.
    pub(crate) fn part(self) -> f64 {
        self.part
    }

    /// Something of it can be seen, or will be soon.
    pub(crate) fn is_seen(self) -> bool {
        self.there || self.part > 0.0
    }

    fn is_moving(self) -> bool {
        self.part != f64::from(u8::from(self.there))
    }
}
