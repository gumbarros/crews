// The status picked in the profile menu. Teams keeps a picked status for a week (forcedAvailability),
// then goes back to the one it works out from activity, calls and the calendar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Available,
    Busy,
    DoNotDisturb,
    BeRightBack,
    Away,
    Offline,
    Reset, // Back to the status Teams works out itself
}

impl Choice {
    pub const ALL: [Choice; 7] = [
        Choice::Available,
        Choice::Busy,
        Choice::DoNotDisturb,
        Choice::BeRightBack,
        Choice::Away,
        Choice::Offline,
        Choice::Reset,
    ];

    // As the Teams menu says them
    pub fn label(self) -> &'static str {
        match self {
            Choice::Available => "Available",
            Choice::Busy => "Busy",
            Choice::DoNotDisturb => "Do not disturb",
            Choice::BeRightBack => "Be right back",
            Choice::Away => "Appear away",
            Choice::Offline => "Appear offline",
            Choice::Reset => "Reset status",
        }
    }

    // The availability the presence service stores; Reset has none
    pub fn availability(self) -> Option<&'static str> {
        match self {
            Choice::Available => Some("Available"),
            Choice::Busy => Some("Busy"),
            Choice::DoNotDisturb => Some("DoNotDisturb"),
            Choice::BeRightBack => Some("BeRightBack"),
            Choice::Away => Some("Away"),
            Choice::Offline => Some("Offline"),
            Choice::Reset => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_but_reset_sets_an_availability() {
        for choice in Choice::ALL {
            assert_eq!(choice.availability().is_none(), choice == Choice::Reset, "{choice:?}");
        }
        assert_eq!(Choice::DoNotDisturb.availability(), Some("DoNotDisturb"));
    }
}
