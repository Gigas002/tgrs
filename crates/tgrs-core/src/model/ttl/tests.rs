use super::*;

#[test]
fn mute_auto_delete_and_account_ttl_presets_are_ordered_and_labeled() {
    assert_eq!(MuteDuration::OneHour.seconds(), 3_600);
    assert_eq!(MuteDuration::EightHours.seconds(), 28_800);
    assert_eq!(MuteDuration::TwoDays.seconds(), 172_800);
    assert_eq!(MuteDuration::Unmute.seconds(), 0);
    for d in MuteDuration::ALL {
        assert!(!d.label().is_empty());
    }

    assert_eq!(AutoDeleteTtl::Off.seconds(), 0);
    assert_eq!(AutoDeleteTtl::OneDay.seconds(), 86_400);
    assert_eq!(AutoDeleteTtl::OneWeek.seconds(), 604_800);
    assert_eq!(AutoDeleteTtl::OneMonth.seconds(), 2_678_400);
    for t in AutoDeleteTtl::ALL {
        assert!(!t.label().is_empty());
    }

    let days: Vec<i32> = AccountTtlDays::ALL.iter().map(|a| a.days()).collect();
    assert_eq!(days, vec![30, 90, 180, 365, 548, 730]);
    for a in AccountTtlDays::ALL {
        assert!(!a.label().is_empty());
    }
}
