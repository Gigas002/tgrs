use super::*;

const HALF: Duration = Duration::from_millis(325);

/// Those seen so long after `began`: how far they went and how much of them is left.
fn seen(waves: &Waves, began: Instant, after: Duration) -> Vec<(f32, f32)> {
    let seen = waves.seen(began + after, false);
    seen.map(|wave| (wave.grown, wave.left)).collect()
}

#[test]
fn a_wave_goes_over_the_button_and_stays_while_that_is_pressed() {
    let (mut waves, began) = (Waves::default(), Instant::now());
    assert_eq!(seen(&waves, began, HALF), []);
    waves.press([3.0, 4.0], began);
    assert_eq!(seen(&waves, began, Duration::ZERO), [(0.0, 1.0)]);
    assert_eq!(seen(&waves, began, HALF), [(0.96875, 1.0)]);
    assert_eq!(seen(&waves, began, GROWS * 9), [(1.0, 1.0)]);
    let moves = |after| {
        let seen = waves.seen(began + after, false).collect::<Vec<_>>();
        seen.iter().any(Seen::is_moving)
    };
    assert!(moves(HALF));
    assert!(!moves(GROWS));
}

#[test]
fn it_fades_once_the_button_is_let_go() {
    let (mut waves, began) = (Waves::default(), Instant::now());
    waves.press([0.0; 2], began);
    assert!(waves.release(began + HALF));
    assert!(!waves.release(began + HALF), "it is let go already");
    let fades = seen(&waves, began, HALF + FADES / 4);
    assert!(fades[0].0 > 0.96875, "it goes on growing");
    assert_eq!(fades[0].1, 0.75);
    assert_eq!(seen(&waves, began, HALF + FADES), []);
}

#[test]
fn a_new_press_lets_the_last_wave_fade() {
    let (mut waves, began) = (Waves::default(), Instant::now());
    waves.press([0.0; 2], began);
    // The button was let go where nobody told that
    waves.press([0.0; 2], began + GROWS);
    let both = seen(&waves, began, GROWS + FADES / 2);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], (1.0, 0.5));
    assert_eq!(both[1].1, 1.0);
    assert_eq!(seen(&waves, began, GROWS + FADES).len(), 1);
    waves.press([0.0; 2], began + GROWS * 5);
    assert_eq!(waves.0.len(), 2, "what isn't seen isn't kept");
}

#[test]
fn with_less_motion_it_is_there_at_once_and_gone_at_once() {
    let (mut waves, began) = (Waves::default(), Instant::now());
    waves.press([1.0, 2.0], began);
    let whole = Seen {
        from: [1.0, 2.0],
        grown: 1.0,
        left: 1.0,
    };
    assert_eq!(waves.seen(began, true).collect::<Vec<_>>(), [whole]);
    assert!(!whole.is_moving());
    waves.release(began);
    assert_eq!(waves.seen(began, true).count(), 0);
}
