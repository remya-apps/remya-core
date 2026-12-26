use super::*;

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn screen(name: &str, backend: Backend) -> Display {
    Display {
        output: name.into(),
        identity: name.into(),
        backend,
        percent: 40,
        on: true,
        dim: false,
        fullscreen: false,
    }
}

fn controller(source: Source, backend: Backend) -> Controller {
    let mut c = Controller::new(
        Config {
            enabled: true,
            ..Default::default()
        },
        source,
    );
    c.displays(Duration::ZERO, vec![screen("a", backend)]);
    c.reading(Duration::ZERO, 39.0);
    assert!(c.poll(Duration::ZERO).is_empty());
    assert!(c.next_deadline(Duration::ZERO).is_none());
    c.take_dirty();
    c
}

fn write_all(c: &mut Controller, now: Duration) -> Vec<Action> {
    let actions = c.poll(now);
    for action in &actions {
        if let Action::Write { output, percent } = action {
            c.written(now, output, Ok(*percent));
        }
    }
    actions
}

fn settle(c: &mut Controller, mut now: Duration) -> Duration {
    for _ in 0..500 {
        let Some(deadline) = c.next_deadline(now) else {
            return now;
        };
        assert!(deadline >= now);
        write_all(c, deadline);
        assert!(c.next_deadline(deadline).is_none_or(|next| next > deadline));
        now = deadline;
    }
    panic!("controller did not settle");
}

#[test]
fn sensor_hysteresis_and_ramp() {
    let mut c = controller(Source::Sensor, Backend::Backlight);
    c.reading(secs(1), 134.0);
    c.reading(secs(2), 39.0);
    assert!(c.poll(secs(3)).is_empty());
    assert_eq!(c.level(), Some(39.0));
    c.reading(secs(4), 100.0);
    c.reading(secs(5), 134.0);
    assert_eq!(c.next_deadline(secs(5)), Some(secs(6)));
    assert!(c.poll(secs(6)).is_empty());
    assert_eq!(c.level(), Some(134.0));
    let now = settle(&mut c, secs(6));
    assert_eq!(c.outputs["a"].last, 55);
    c.reading(now, 39.0);
    assert_eq!(c.next_deadline(now), Some(now + FALL_HOLD));
    c.poll(now + FALL_HOLD);
    settle(&mut c, now + FALL_HOLD);
    assert_eq!(c.outputs["a"].last, 40);
}

#[test]
fn first_reading_in_the_dark_uses_the_default_curve() {
    let mut c = Controller::new(
        Config {
            enabled: true,
            ..Default::default()
        },
        Source::Camera,
    );
    c.displays(Duration::ZERO, vec![screen("a", Backend::Backlight)]);
    c.reading(Duration::ZERO, 0.0);
    let now = settle(&mut c, Duration::ZERO);
    assert_eq!(c.outputs["a"].last, 10);
    c.reading(now, 134.0);
    c.reading(now + CONFIRM_DELAY, 134.0);
    settle(&mut c, now + CONFIRM_DELAY);
    assert_eq!(c.outputs["a"].last, 55);
}

#[test]
fn manual_interruption_and_hold_expiry() {
    let mut c = controller(Source::Daylight, Backend::Backlight);
    c.reading(secs(1), 134.0);
    assert!(!write_all(&mut c, secs(1) + RAMP_TICK).is_empty());
    c.manual(secs(2), "a", 50, false);
    assert!(c.outputs()[0].held);
    assert!(c.poll(secs(3)).is_empty());
    c.reading(secs(4), 160.0);
    assert!(c.poll(secs(4)).is_empty());
    c.reading(secs(5), 837.0);
    assert!(!c.outputs()[0].held);
    settle(&mut c, secs(5));
    assert_eq!(c.outputs["a"].last, 100);
}

#[test]
fn learning_requires_sustained_on_time() {
    let mut c = controller(Source::Sensor, Backend::Backlight);
    c.manual(secs(1), "a", 55, true);
    c.poll(secs(301));
    let mut display = screen("a", Backend::Backlight);
    display.on = false;
    c.displays(secs(301), vec![display.clone()]);
    c.poll(secs(1000));
    assert!(!c.take_dirty());
    assert!(c.next_deadline(secs(1000)).is_none());
    display.on = true;
    c.displays(secs(1000), vec![display]);
    assert_eq!(c.next_deadline(secs(1000)), Some(secs(1300)));
    c.poll(secs(1300));
    assert!(c.take_dirty());
    assert!(c.config().displays["a"].curves[&Source::Sensor].percent(39.0) > 40.0);
    assert!(c.outputs()[0].held);
    c.poll(secs(2000));
    assert!(!c.take_dirty());
}

#[test]
fn reverted_fullscreen_dim_and_gamma_do_not_learn() {
    for kind in 0..4 {
        let mut c = controller(Source::Sensor, Backend::Backlight);
        let mut display = screen("a", Backend::Backlight);
        display.fullscreen = kind == 1;
        display.dim = kind == 2;
        c.displays(secs(1), vec![display.clone()]);
        c.manual(secs(1), "a", 55, true);
        match kind {
            0 => c.manual(secs(2), "a", 40, true),
            3 => c.gamma(secs(2), "a", 80),
            _ => {}
        }
        c.poll(secs(700));
        assert!(!c.take_dirty());
        if kind == 1 {
            display.fullscreen = false;
            c.displays(secs(701), vec![display]);
            assert!(!c.outputs()[0].held);
        }
        if kind == 3 {
            c.reading(secs(701), 134.0);
            assert_eq!(
                c.poll(secs(703)),
                vec![Action::ResetGamma { output: "a".into() }]
            );
            assert!(c.poll(secs(703)).is_empty());
        }
    }
}

#[test]
fn dim_scales_and_restores_automatic_and_held_brightness() {
    for held in [false, true] {
        let mut c = controller(Source::Daylight, Backend::Backlight);
        if held {
            c.manual(secs(1), "a", 50, false);
        }
        let mut display = screen("a", Backend::Backlight);
        display.dim = true;
        c.displays(secs(2), vec![display.clone()]);
        let now = settle(&mut c, secs(2));
        assert_eq!(c.outputs["a"].last, if held { 35 } else { 28 });
        display.dim = false;
        c.displays(now, vec![display]);
        settle(&mut c, now);
        assert_eq!(c.outputs["a"].last, if held { 50 } else { 40 });
    }
}

#[test]
fn ddc_limits_and_independent_errors() {
    let mut c = controller(Source::Daylight, Backend::Ddc);
    c.displays(
        secs(1),
        vec![screen("a", Backend::Ddc), screen("b", Backend::Ddc)],
    );
    c.reading(secs(2), 60.0);
    assert!(c.poll(secs(2)).is_empty());
    c.reading(secs(3), 134.0);
    assert_eq!(c.poll(secs(3)).len(), 2);
    c.written(secs(3), "a", Err("failed".into()));
    c.written(secs(3), "b", Ok(55));
    c.reading(secs(4), 837.0);
    assert_eq!(c.next_deadline(secs(4)), Some(secs(63)));
    assert!(c.poll(secs(62)).is_empty());
    assert_eq!(write_all(&mut c, secs(63)).len(), 1);
    assert_eq!(c.outputs["b"].last, 100);
    assert_eq!(c.outputs()[0].error.as_deref(), Some("failed"));
    c.set_enabled("a", false);
    c.set_enabled("a", true);
    assert_eq!(write_all(&mut c, secs(63)).len(), 1);
    assert_eq!(c.outputs["a"].last, 100);
    assert!(c.next_deadline(secs(63)).is_none());
}

#[test]
fn camera_confirmation() {
    let mut c = controller(Source::Camera, Backend::Backlight);
    c.reading(secs(1), 134.0);
    assert_eq!(c.next_deadline(secs(1)), Some(secs(6)));
    assert_eq!(c.poll(secs(6)), vec![Action::Sample]);
    assert!(c.next_deadline(secs(6)).is_none());
    c.reading(secs(6), 39.0);
    assert_eq!(c.level(), Some(39.0));
    c.reading(secs(7), 134.0);
    assert_eq!(c.poll(secs(12)), vec![Action::Sample]);
    c.reading(secs(12), 150.0);
    assert_eq!(c.level(), Some(150.0));
    settle(&mut c, secs(12));
}

#[test]
fn coarse_backlight_reaches_the_target() {
    let mut c = controller(Source::Daylight, Backend::Backlight);
    c.reading(secs(1), 837.0);
    let mut now = settle(&mut c, secs(1));
    c.reading(now, 16.0);
    let mut writes = 0;
    while let Some(deadline) = c.next_deadline(now) {
        now = deadline;
        for action in c.poll(now) {
            if let Action::Write { output, percent } = action {
                // A 15 step device rounds every request.
                let raw = (percent * 15 + 50) / 100;
                c.written(now, &output, Ok((raw * 100 + 7) / 15));
                writes += 1;
            }
        }
        assert!(writes <= 100);
    }
    assert!(c.outputs["a"].last.abs_diff(25) <= 4);
    assert!(!c.outputs()[0].held);
}

#[test]
fn leaving_software_dimming_learns_again() {
    let mut c = controller(Source::Sensor, Backend::Backlight);
    c.manual(secs(1), "a", 0, true);
    c.gamma(secs(1), "a", 80);
    c.gamma(secs(2), "a", 100);
    c.manual(secs(2), "a", 30, true);
    c.poll(secs(602));
    assert!(c.take_dirty());
}

#[test]
fn observed_ddc_override_completes_outstanding_write() {
    let mut c = controller(Source::Daylight, Backend::Ddc);
    c.reading(secs(1), 134.0);
    assert_eq!(
        c.poll(secs(1)),
        vec![Action::Write {
            output: "a".into(),
            percent: 55
        }]
    );
    assert!(c.observed(secs(1), "a", 45));
    c.written(secs(1), "a", Ok(45));
    assert!(c.has_holds());
    assert_eq!(c.brightness("a"), Some((45, 45)));
    assert!(c.next_deadline(secs(1)).is_some());
    assert!(!c.outputs["a"].outstanding);
}

#[test]
fn disabling_clears_holds_and_preserves_the_configured_source() {
    let mut c = controller(Source::Sensor, Backend::Backlight);
    c.configure_source(Source::Sensor);
    c.manual(secs(1), "a", 60, true);
    assert!(c.has_holds());
    c.set_auto_enabled(false);
    assert!(!c.has_holds());
    assert!(!c.config().enabled);
    assert_eq!(c.config().source, Some(Source::Sensor));
    assert!(c.level().is_none());
    assert!(c.take_dirty());
}

#[test]
fn gamma_hold_uses_undimmed_brightness() {
    let mut c = controller(Source::Daylight, Backend::Backlight);
    let mut display = screen("a", Backend::Backlight);
    display.dim = true;
    c.displays(secs(1), vec![display.clone()]);
    let now = settle(&mut c, secs(1));
    c.gamma(now, "a", 80);
    assert_eq!(c.brightness("a"), Some((40, 28)));
    display.dim = false;
    c.displays(now, vec![display]);
    settle(&mut c, now);
    assert_eq!(c.brightness("a"), Some((40, 40)));
}
