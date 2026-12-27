mod support;
use slither_sim::{Constraint, CoreStepError, ErrorKind, WorldStatus};
use slither_sim::{profiling::StepProfile, *};

fn entity(x: f64, speed: f64) -> Prey {
    Prey {
        id: 100,
        position: Point { x, y: 0. },
        heading: 0.,
        target_heading: 0.,
        speed,
        size: 6.,
    }
}
fn world() -> Simulator {
    let mut w = Simulator::new(slither_sim::WorldOptions {
        seed: 42,
        config: Config {
            food_count: 0,
            ..Config::sandbox()
        },
        population: slither_sim::InitialPopulation::Placed {
            ids: vec!["snake".into()],
            placement: slither_sim::Placement::TestRing,
        },
    })
    .unwrap();
    {
        let mut snake = w.snakes()[0].clone();
        snake.head = Point::default();
        w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
            .unwrap();
    }
    {
        let mut snake = w.snakes()[0].clone();
        snake.heading = 0.;
        w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
            .unwrap();
    }
    {
        let mut snake = w.snakes()[0].clone();
        snake.body = vec![Point::default(), Point { x: -42., y: 0. }];
        w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
            .unwrap();
    }
    w
}
/// Synthetic prey speeds, distinct from the measured defaults, so mechanism tests
/// follow their inputs. One 7 ms tick moves 0.875, 1.54 and 2.66 units.
fn synthetic_prey() -> PreyConfig {
    PreyConfig {
        cruise_speed: 125.,
        escape_speed: 220.,
        sprint_speed: 380.,
        ..PreyConfig::default()
    }
}
#[test]
fn spawned_prey_respect_positive_representable_size_bounds() {
    for (size, max_size) in [
        (6.01, 6.39),
        (0.01, 0.39),
        (6.0, 9.2),
        (6.6000000000000005, 6.8),
        (6.2, 6.599999999999999),
    ] {
        let world = Simulator::new(slither_sim::WorldOptions {
            seed: 7,
            config: Config {
                food_count: 0,
                prey: PreyConfig {
                    count: 100,
                    size,
                    max_size,
                    ..Default::default()
                },
                ..Default::default()
            },
            population: slither_sim::InitialPopulation::Empty,
        })
        .unwrap();
        assert_eq!(world.prey().len(), 100);
        for prey in world.prey() {
            assert!(prey.size >= size && prey.size <= max_size && prey.size > 0.0);
            assert!((prey.size * 5.0 - (prey.size * 5.0).round()).abs() < 1e-12);
        }
    }
    for (size, max_size) in [
        (9.21, 9.39),
        (0.01, 0.02),
        (0.21, 0.21),
        (1e308, 1e308),
        (6.6000000000000005, 6.6000000000000005),
    ] {
        assert!(
            Simulator::new(slither_sim::WorldOptions {
                seed: 7,
                config: Config {
                    prey: PreyConfig {
                        size,
                        max_size,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                population: slither_sim::InitialPopulation::Empty
            })
            .is_err()
        );
    }
}

#[test]
fn prey_nutrition_that_overflows_a_snake_mass_is_rejected() {
    // Finite settings whose computed catch is infinite.
    let huge = PreyConfig {
        size: 1e200,
        max_size: 1e200,
        ..PreyConfig::default()
    };
    let error = huge.validate().unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::InvalidConfig {
            rule: Constraint::OutOfRange
        }
    );
    assert_eq!(error.field.as_deref(), Some("prey.nutritionFactor"));
    let factor = PreyConfig {
        size: 1000.,
        max_size: 1000.,
        nutrition_factor: 1e305,
        ..PreyConfig::default()
    };
    assert!(factor.validate().is_err());
    // Large but representable catches remain valid.
    PreyConfig {
        size: 1e100,
        max_size: 1e100,
        ..PreyConfig::default()
    }
    .validate()
    .unwrap();
}

#[test]
fn accumulated_prey_mass_that_overflows_stops_the_world() {
    // Each catch is finite, so validation passes, but the second overflows.
    let size = 18.8;
    let mut config = Config::sandbox();
    config.food_count = 0;
    config.ambient_replenish_per_second = 0.;
    config.prey = PreyConfig {
        count: 0,
        size,
        max_size: size,
        nutrition_factor: f64::MAX / physics::nutrition(size, 2.),
        cruise_speed: 0.,
        escape_speed: 0.,
        sprint_speed: 0.,
        turn_rate: 0.,
        ..PreyConfig::default()
    };
    config.validate().unwrap();
    let mut world = Simulator::new(slither_sim::WorldOptions {
        seed: 1,
        config,
        population: slither_sim::InitialPopulation::Placed {
            ids: vec!["a".into()],
            placement: slither_sim::Placement::TestRing,
        },
    })
    .unwrap();
    let catch = |world: &mut Simulator, id| {
        let snake = &world.snakes()[0];
        let (position, _) =
            physics::pickup_circle(snake.head, snake.heading, snake.speed, snake.segments);
        world
            .insert_prey(slither_sim::ReplayPrey {
                prey: Prey {
                    id,
                    position,
                    size,
                    ..entity(0., 0.)
                },
                mode: slither_sim::PreyMode::Roaming,
            })
            .unwrap();
        let heading = world.snakes()[0].heading;
        world.step(&[Some(Action {
            heading,
            boost: false,
        })])
    };
    catch(&mut world, 0).unwrap();
    assert!(world.prey().is_empty());
    let fam = world.snakes()[0].fam;
    assert!(fam.is_finite() && fam > 1e308);
    let error = catch(&mut world, 1).unwrap_err();
    let CoreStepError::Stopped(cause) = &error else {
        panic!("{error}")
    };
    assert_eq!(cause.kind, ErrorKind::NumericOverflow);
    assert_eq!(cause.slot, Some(0));
    assert_eq!(cause.field.as_deref(), Some("fam"));
    assert_eq!(world.status(), WorldStatus::Stopped(cause));
    // The tick completed without the overflowing gain.
    assert!(world.prey().is_empty());
    assert_eq!(world.snakes()[0].fam, fam);
    assert!(world.snakes()[0].length.is_finite());
    let time = world.time();
    assert!(
        matches!(catch(&mut world, 2), Err(CoreStepError::Rejected(ref e)) if e.kind == ErrorKind::WorldStopped)
    );
    assert_eq!(world.status(), WorldStatus::Stopped(cause));
    assert_eq!(world.time(), time);

    let encoded = serde_json::to_string(&world.checkpoint().unwrap()).unwrap();
    let mut restored = Simulator::from_checkpoint(encoded.as_bytes(), Default::default()).unwrap();
    assert!(
        matches!(restored.step(&[None]), Err(CoreStepError::Rejected(ref e)) if e.kind == ErrorKind::WorldStopped)
    );
    assert_eq!(restored.status(), WorldStatus::Stopped(cause));
    assert_eq!(restored.time(), time);
    assert_eq!(restored.snakes()[0].fam, fam);
}

#[test]
fn client_prey_units_and_turn_limit() {
    // Public client: mamu2=0.029 radians per 8ms; movement sp*vfr/4.
    let mut p = entity(0., 3.8 / 0.032);
    p.advance(0.008, 0.029 / 0.008);
    assert!((p.position.x - 0.95).abs() < 1e-12);
    p.target_heading = 1.;
    p.advance(0.008, 0.029 / 0.008);
    assert!((p.heading - 0.029).abs() < 1e-12);
    p.target_heading = 0.03;
    p.advance(0.008, 0.029 / 0.008);
    assert!((p.heading - 0.03).abs() < 1e-12);
}

#[test]
fn invalid_checkpoint_prey_ranges_reject_without_mutation() {
    let config = Config {
        food_count: 0,
        dt: 0.01,
        prey: PreyConfig {
            count: 1,
            respawn_seconds: 0.01,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut world = Simulator::new(WorldOptions {
        seed: 7,
        config,
        population: InitialPopulation::Empty,
    })
    .unwrap();
    world.replace_prey(Vec::new()).unwrap();
    let mut reference = world.clone();
    let before = serde_json::to_value(world.checkpoint().unwrap()).unwrap();
    let mut invalid = before.clone();
    invalid["config"]["prey"]["size"] = serde_json::json!(9.21);
    invalid["config"]["prey"]["maxSize"] = serde_json::json!(9.39);
    let cause = world
        .restore(&serde_json::to_vec(&invalid).unwrap(), Default::default())
        .unwrap_err();
    assert!(matches!(
        cause.kind,
        ErrorKind::InvalidCheckpoint {
            rule: Constraint::OutOfRange
        }
    ));
    assert_eq!(
        serde_json::to_value(world.checkpoint().unwrap()).unwrap(),
        before
    );
    world.step(&[]).unwrap();
    reference.step(&[]).unwrap();
    assert_eq!(world.prey().len(), 1);
    assert_eq!(
        serde_json::to_value(world.checkpoint().unwrap()).unwrap(),
        serde_json::to_value(reference.checkpoint().unwrap()).unwrap()
    );
}

#[test]
fn authoritative_prey_rounds_coordinates_down_on_each_server_tick() {
    let mut w = Simulator::new(slither_sim::WorldOptions {
        seed: 42,
        config: Config {
            radius: 10000.,
            food_count: 0,
            ..Config::sandbox()
        },
        population: slither_sim::InitialPopulation::Empty,
    })
    .unwrap();
    let mut p = entity(100.4, 3.8 / 0.032);
    p.position.y = 300.2;
    p.heading = 0.25;
    p.target_heading = 0.25;
    w.insert_prey(slither_sim::ReplayPrey {
        prey: p,
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    for _ in 0..14 {
        w.step(&[]).unwrap();
    }
    // Both positive increments are below one unit. Wire prey can remain here
    // while still advertising speed 3.8 to the stock client's predictor.
    assert_eq!(w.prey()[0].position, Point { x: 101., y: 300. });
    {
        let mut prey = w.prey()[0].clone();
        prey.heading += std::f64::consts::PI;
        support::restore_prey(&mut w, 0, prey);
    }
    {
        let mut prey = w.prey()[0].clone();
        prey.target_heading = prey.heading;
        support::restore_prey(&mut w, 0, prey);
    }
    for _ in 0..14 {
        w.step(&[]).unwrap();
    }
    assert_eq!(w.prey()[0].position, Point { x: 87., y: 286. });
}

#[test]
fn coarse_simulation_steps_preserve_prey_coordinate_quantization() {
    let run = |dt, steps| {
        let mut w = Simulator::new(slither_sim::WorldOptions {
            seed: 42,
            config: Config {
                radius: 10000.,
                food_count: 0,
                dt,
                ..Config::sandbox()
            },
            population: slither_sim::InitialPopulation::Empty,
        })
        .unwrap();
        let mut p = entity(100., 3.8 / 0.032);
        p.heading = std::f64::consts::PI + 0.25;
        p.target_heading = p.heading;
        w.insert_prey(slither_sim::ReplayPrey {
            prey: p,
            mode: slither_sim::PreyMode::Roaming,
        })
        .unwrap();
        for _ in 0..steps {
            w.step(&[]).unwrap();
        }
        w.prey()[0].position
    };
    assert_eq!(run(0.007, 32), Point { x: 68., y: -32. });
    assert_eq!(run(0.014, 16), run(0.007, 32));
    assert_eq!(run(0.032, 7), run(0.007, 32));
}

#[test]
fn authoritative_prey_motion_matches_recorded_packet_intervals() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/prey-motion-quantization.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let starting = Point {
            x: case["source_x"].as_f64().unwrap(),
            y: case["source_y"].as_f64().unwrap(),
        };
        let mut prey = Prey {
            id: case["prey_id"].as_u64().unwrap(),
            position: starting,
            heading: case["heading"].as_f64().unwrap(),
            target_heading: case["target_heading"].as_f64().unwrap(),
            speed: case["speed_protocol"].as_f64().unwrap() / 0.032,
            size: 6.0,
        };
        let elapsed_ms =
            case["server_end_ms"].as_i64().unwrap() - case["server_start_ms"].as_i64().unwrap();
        let ticks = (elapsed_ms as f64 / 7.0).round() as usize;
        for _ in 0..ticks {
            prey.advance_server_tick(0.029 / 0.008);
        }
        let observed = Point {
            x: starting.x + case["observed_dx"].as_f64().unwrap(),
            y: starting.y + case["observed_dy"].as_f64().unwrap(),
        };
        let tolerance = case["tolerance"].as_f64().unwrap();
        assert!(
            (prey.position.x - observed.x).abs() <= tolerance
                && (prey.position.y - observed.y).abs() <= tolerance,
            "{} conn {} prey {} at {}: predicted {:?}, observed {:?}",
            case["archive"].as_str().unwrap(),
            case["connection"],
            case["prey_id"],
            case["server_end_ms"],
            prey.position,
            observed
        );
    }
}
#[test]
fn later_prey_injection_keeps_the_server_tick_phase() {
    let mut w = Simulator::new(slither_sim::WorldOptions {
        seed: 42,
        config: Config {
            radius: 10000.,
            food_count: 0,
            dt: 0.005,
            ..Config::sandbox()
        },
        population: slither_sim::InitialPopulation::Empty,
    })
    .unwrap();
    w.step(&[]).unwrap(); // No prey during the first 5 ms.
    let mut p = entity(100., 3.8 / 0.032);
    p.heading = std::f64::consts::PI + 0.25;
    p.target_heading = p.heading;
    w.insert_prey(slither_sim::ReplayPrey {
        prey: p,
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[]).unwrap(); // The global 7 ms tick falls within this step.
    assert_eq!(w.prey()[0].position, Point { x: 99., y: -1. });
    w.step(&[]).unwrap(); // The next tick is at 14 ms.
    assert_eq!(w.prey()[0].position, Point { x: 98., y: -2. });
    w.step(&[]).unwrap(); // No tick in (15, 20] ms.
    assert_eq!(w.prey()[0].position, Point { x: 98., y: -2. });
}

#[test]
fn capture_is_once_only_adds_nutrition_and_waits_for_respawn() {
    let mut w = world();
    {
        let mut config = w.config().clone();
        config.prey.count = 1;
        support::reconfigure(&mut w, config);
    }
    // Captures happen in the pickup circle ~43 units ahead of a small snake's head.
    w.insert_prey(slither_sim::ReplayPrey {
        prey: entity(43., 120.),
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[Some(Action::default())]).unwrap();
    assert!(w.prey().is_empty());
    assert!(w.food().is_empty());
    assert!(
        (w.snakes()[0].fam - physics::nutrition(6., 2.0) * w.config().prey.nutrition_factor).abs()
            < 1e-12
    );
    w.retire(0).unwrap();
    // Respawn waits one simulated second.
    for _ in 0..150 {
        w.step(&[None]).unwrap();
    }
    assert_eq!(w.prey().len(), 1);
    assert_ne!(w.prey()[0].id, 100);
}
#[test]
fn measured_prey_nutrition_matches_clean_catch_and_nonboost_food_controls() {
    let evidence: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/prey-nutrition.json")).unwrap();
    for case in evidence["cases"].as_array().unwrap() {
        let n = case["segments"].as_u64().unwrap() as usize;
        let fam = case["fraction"].as_f64().unwrap();
        let mut w = world();
        {
            let mut snake = w.snakes()[0].clone();
            snake.segments = n;
            snake
                .body
                .resize(snake.segments, *snake.body.last().unwrap());
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.fam = fam;
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.body = (0..n)
                .map(|i| Point {
                    x: -(i as f64) * 42.,
                    y: 0.,
                })
                .collect();
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
            w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
                .unwrap();
        }
        let mut p = entity(43., 120.);
        p.size = case["size"].as_f64().unwrap();
        w.insert_prey(slither_sim::ReplayPrey {
            prey: p,
            mode: slither_sim::PreyMode::Roaming,
        })
        .unwrap();
        w.step(&[Some(Action::default())]).unwrap();
        assert!(w.prey().is_empty());
        let prey_gain = w.snakes()[0].segments as f64 + w.snakes()[0].fam - n as f64 - fam;
        // Concurrent food is only an estimate at initial mass, not an exact replay.
        let food_estimate: f64 = case["food_sizes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|size| physics::nutrition(size.as_f64().unwrap(), n as f64 + fam))
            .sum();
        let observed = case["gain"].as_f64().unwrap();
        let relative_error = ((prey_gain + food_estimate) / observed - 1.).abs();
        assert!(relative_error < 0.01, "{}: {relative_error}", case["time"]);
    }
}
#[test]
fn relative_sweep_catches_fast_crossing_and_dead_snakes_cannot_eat() {
    let mut w = world();
    {
        let mut config = w.config().clone();
        config.prey.flee_half_width = 1.;
        support::reconfigure(&mut w, config);
    } // Isolate capture from evasive turning.
    {
        let mut config = w.config().clone();
        config.prey.cruise_speed = 20000.;

        config.prey.escape_speed = 20000.;

        config.prey.sprint_speed = 20000.;
        support::reconfigure(&mut w, config);
    }
    w.insert_prey(slither_sim::ReplayPrey {
        prey: entity(-80., 20000.),
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[Some(Action::default())]).unwrap();
    assert!(w.prey().is_empty());
    w.retire(0).unwrap();
    w.insert_prey(slither_sim::ReplayPrey {
        prey: entity(w.snakes()[0].head.x, 120.),
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[None]).unwrap();
    assert_eq!(w.prey().len(), 1);
}
#[test]
fn threats_set_prey_flight_speed_and_unthreatened_prey_wanders_deterministically() {
    let mut w = world();
    {
        let mut config = w.config().clone();
        config.prey = synthetic_prey();
        support::reconfigure(&mut w, config);
    }
    w.insert_prey(slither_sim::ReplayPrey {
        prey: entity(200., 120.),
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[Some(Action::default())]).unwrap();
    assert_eq!(w.prey()[0].speed, w.config().prey.escape_speed);
    assert_eq!(w.prey()[0].position.x, 201.);
    w.retire(0).unwrap();
    let mut other = w.clone();
    for _ in 0..1000 {
        w.step(&[None]).unwrap();
        other.step(&[None]).unwrap();
    }
    assert_eq!(w.prey(), other.prey());
    assert!(w.prey()[0].heading.abs() > 0.01);
    assert!(w.prey()[0].position.distance(Point::default()) < w.radius());
}
#[test]
fn prey_speed_modes_apply_before_the_next_motion_tick() {
    let p = synthetic_prey();
    for (old_speed, live_threat, boosting, expected_speed, expected_dx) in [
        (p.cruise_speed, true, false, p.escape_speed, 1.),
        (p.cruise_speed, true, true, p.sprint_speed, 2.),
        (p.sprint_speed, true, false, p.escape_speed, 1.),
        (p.escape_speed, false, false, p.cruise_speed, 0.),
        (p.sprint_speed, false, false, p.cruise_speed, 0.),
    ] {
        let mut w = world();
        {
            let mut config = w.config().clone();
            config.prey = p.clone();
            support::reconfigure(&mut w, config);
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.alive = live_threat;
            w.import_life(
                0,
                slither_sim::ReplayLife::from_observed(
                    snake.clone(),
                    slither_sim::InitialSpeed::Infer(snake.speed),
                ),
            )
            .unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.segments = if boosting { 50 } else { 2 };
            snake
                .body
                .resize(snake.segments, *snake.body.last().unwrap());
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.fam = 0.5;
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.speed = if boosting { 14. / 0.032 } else { 5.79 / 0.032 };
            w.import_life(
                0,
                slither_sim::ReplayLife::from_observed(
                    snake.clone(),
                    slither_sim::InitialSpeed::Infer(snake.speed),
                ),
            )
            .unwrap();
        }
        w.insert_prey(slither_sim::ReplayPrey {
            prey: entity(200., old_speed),
            mode: slither_sim::PreyMode::Roaming,
        })
        .unwrap();
        w.step(&[Some(Action {
            heading: 0.,
            boost: boosting,
        })])
        .unwrap();
        assert_eq!(w.prey().len(), 1);
        assert_eq!(w.prey()[0].speed, expected_speed);
        assert_eq!(w.prey()[0].position.x, 200. + expected_dx);
    }
}

#[test]
fn prey_flights_use_ordinary_speed_unless_the_threat_is_boosting() {
    let p = PreyConfig {
        flee_half_width: 2000.,
        ..synthetic_prey()
    };
    let run = |boost, cruise: f64| {
        let mut w = world();
        {
            let mut config = w.config().clone();
            config.prey = p.clone();
            support::reconfigure(&mut w, config);
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.segments = 50;
            snake
                .body
                .resize(snake.segments, *snake.body.last().unwrap());
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.fam = 0.5;
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.speed = cruise;
            w.import_life(
                0,
                slither_sim::ReplayLife::from_observed(
                    snake.clone(),
                    slither_sim::InitialSpeed::Infer(snake.speed),
                ),
            )
            .unwrap();
        }
        w.import_life(
            0,
            ReplayLife::from_observed(
                w.snakes()[0].clone(),
                InitialSpeed::Known(physics::SpeedState::idle(cruise)),
            ),
        )
        .unwrap();
        {
            let mut snake = w.snakes()[0].clone();
            snake.body = (0..50)
                .map(|i| Point {
                    x: i as f64 * 42.,
                    y: 0.,
                })
                .collect();
            w.correct_mass(0, snake.body.clone(), snake.fam).unwrap();
            w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
                .unwrap();
        }
        {
            let mut snake = w.snakes()[0].clone();
            snake.heading = std::f64::consts::PI;
            w.correct_pose(0, snake.head, snake.body.clone(), snake.heading)
                .unwrap();
        }
        w.insert_prey(slither_sim::ReplayPrey {
            prey: entity(200., p.cruise_speed),
            mode: slither_sim::PreyMode::Roaming,
        })
        .unwrap();
        for _ in 0..200 {
            w.step(&[Some(Action {
                heading: std::f64::consts::PI,
                boost,
            })])
            .unwrap();
        }
        assert_eq!(w.prey().len(), 1);
        w.prey()[0].speed
    };
    assert!(
        (run(false, physics::base_speed(50)) - p.flight_speed(physics::base_speed(50))).abs()
            < 1e-9
    );
    // Idle growth retains the old physical cruise; prey responds to actual speed.
    assert!(
        (run(false, physics::base_speed(2)) - p.flight_speed(physics::base_speed(2))).abs() < 1e-9
    );
    assert!((run(true, physics::base_speed(50)) - p.sprint_speed).abs() < 1e-9);
}
#[test]
fn flight_speed_interpolates_and_clamps_configured_endpoints() {
    // Snake protocol speeds 5.79 and 14 anchor the interpolation.
    let p = synthetic_prey();
    assert!((p.flight_speed(5.79 / 0.032) - p.escape_speed).abs() < 1e-12);
    assert!((p.flight_speed(14. / 0.032) - p.sprint_speed).abs() < 1e-12);
    let midpoint = ((5.79 + 14.) / 2.) / 0.032;
    assert!((p.flight_speed(midpoint) - (p.escape_speed + p.sprint_speed) / 2.).abs() < 1e-12);
    assert_eq!(p.flight_speed(0.), p.escape_speed);
    assert_eq!(p.flight_speed(20. / 0.032), p.sprint_speed);
}
#[test]
fn interpolated_flight_speed_matches_raw_official_packet_fixture() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/prey-flight-speed-fresh.json")).unwrap();
    assert_eq!(fixture["cases"].as_array().unwrap().len(), 13);
    assert_eq!(
        fixture["provenance"][0]["sha256"].as_str().unwrap(),
        "282834351bce3a5e9c5bdf342b179a6ea1634eacca450b98c7924a52c7cf669a"
    );
    let p = PreyConfig::default();
    // The first packets in the slowest and full-boost bands calibrate the endpoints.
    for (name, index, snake_speed) in [("low", 0, 5.79), ("high", 5, 14.)] {
        let case = &fixture["cases"][index];
        assert_eq!(case["snake_speed"].as_f64().unwrap(), snake_speed, "{name}");
        let observed = case["prey_speed"].as_f64().unwrap();
        assert!(
            (p.flight_speed(snake_speed / 0.032) * 0.032 - observed).abs() < 1e-12,
            "{name} endpoint"
        );
    }
    let errors: Vec<_> = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let snake_speed = case["snake_speed"].as_f64().unwrap();
            let observed = case["prey_speed"].as_f64().unwrap();
            (p.flight_speed(snake_speed / 0.032) * 0.032 - observed).abs()
        })
        .collect();
    assert!(errors.iter().sum::<f64>() / (errors.len() as f64) < 0.15);
    assert!(errors.iter().filter(|error| **error < 0.25).count() >= 12);
}
#[test]
fn raw_visibility_keeps_moving_entities_separate_from_food() {
    let mut w = world();
    {
        let mut config = w.config().clone();
        config.vision = 500.;
        support::reconfigure(&mut w, config);
    }
    for (id, mut prey) in [entity(100., 120.), entity(600., 120.)]
        .into_iter()
        .enumerate()
    {
        prey.id = id as u64;
        w.insert_prey(ReplayPrey {
            prey,
            mode: PreyMode::Roaming,
        })
        .unwrap();
    }
    let o = w.observe(0).unwrap();
    assert_eq!(o.prey.len(), 1);
    assert!(o.food.is_empty());
}
#[test]
fn prey_randomness_does_not_perturb_ambient_food_and_profile_is_passive() {
    let plain = Simulator::new(slither_sim::WorldOptions {
        seed: 21,
        config: Config::sandbox(),
        population: slither_sim::InitialPopulation::Empty,
    })
    .unwrap();
    let mut enabled = Simulator::new(slither_sim::WorldOptions {
        seed: 21,
        config: Config {
            prey: PreyConfig {
                count: 3,
                ..PreyConfig::default()
            },
            ..Config::sandbox()
        },
        population: slither_sim::InitialPopulation::Empty,
    })
    .unwrap();
    assert_eq!(plain.food(), enabled.food());
    let mut copy = enabled.clone();
    let mut profile = StepProfile::default();
    for _ in 0..200 {
        enabled.step_profiled(&[], &mut profile).unwrap();
        copy.step(&[]).unwrap();
    }
    assert_eq!(enabled.prey(), copy.prey());
    assert_eq!(enabled.food(), copy.food());
    assert!(profile.prey_seconds > 0.);
}
#[test]
fn invalid_prey_configuration_is_rejected() {
    for p in [
        PreyConfig {
            size: f64::NAN,
            ..PreyConfig::default()
        },
        PreyConfig {
            sprint_speed: -1.,
            ..PreyConfig::default()
        },
        PreyConfig {
            flee_half_width: 0.,
            ..PreyConfig::default()
        },
        PreyConfig {
            escape_speed: 400.,
            ..PreyConfig::default()
        },
    ] {
        assert!(
            Simulator::new(slither_sim::WorldOptions {
                seed: 1,
                config: Config {
                    prey: p,
                    ..Config::sandbox()
                },
                population: slither_sim::InitialPopulation::Empty
            })
            .is_err()
        );
    }
}

// Synthetic inputs pin local replenishment and numeric-error contracts, not
// measured official population or coarse-timestep behavior.
#[test]
fn refill_consumes_all_due_intervals_and_discards_credit_at_target() {
    for interval in [0.001, f64::MIN_POSITIVE] {
        let mut w = Simulator::new(slither_sim::WorldOptions {
            seed: 1,
            config: Config {
                food_count: 0,
                ambient_replenish_per_second: 0.,
                prey: PreyConfig {
                    count: 10,
                    respawn_seconds: interval,
                    ..Default::default()
                },
                ..Config::sandbox()
            },
            population: slither_sim::InitialPopulation::Empty,
        })
        .unwrap();
        w.replace_prey(Vec::new()).unwrap();
        w.step(&[]).unwrap();
        assert_eq!(w.prey().len(), if interval == 0.001 { 7 } else { 10 });
        w.step(&[]).unwrap();
        assert_eq!(w.prey().len(), 10);
        assert_eq!(
            serde_json::to_value(w.checkpoint().unwrap()).unwrap()["state"]["preyClock"],
            0.
        );
        w.replace_prey(Vec::new()).unwrap();
        w.step(&[]).unwrap();
        assert_eq!(w.prey().len(), if interval == 0.001 { 7 } else { 10 });
    }
}

#[test]
fn refill_skips_survivors_and_reuses_a_caught_id_across_wraparound() {
    let mut w = world();
    let mut config = w.config().clone();
    config.prey.count = 5;
    config.prey.respawn_seconds = config.dt / 8.;
    support::reconfigure(&mut w, config);
    for (id, x) in [(0, 43.), (1, 600.), (u64::MAX, 700.)] {
        w.insert_prey(ReplayPrey {
            prey: Prey {
                id,
                ..entity(x, 0.)
            },
            mode: PreyMode::Roaming,
        })
        .unwrap();
    }
    let mut checkpoint = serde_json::to_value(w.checkpoint().unwrap()).unwrap();
    checkpoint["state"]["nextPreyId"] = u64::MAX.into();
    w.restore(
        &serde_json::to_vec(&checkpoint).unwrap(),
        Default::default(),
    )
    .unwrap();
    w.step(&[Some(Action::default())]).unwrap();
    let ids: Vec<_> = w.prey().iter().map(|prey| prey.id).collect();
    assert_eq!(ids, [1, u64::MAX, 0, 2, 3]);
    w.checkpoint().unwrap();
}

#[test]
fn refill_waits_a_full_interval_after_the_catch_tick() {
    let mut w = world();
    {
        let mut config = w.config().clone();
        config.ambient_replenish_per_second = 0.;

        config.prey.count = 1;

        config.prey.respawn_seconds = 4. * w.config().dt;
        support::reconfigure(&mut w, config);
    }
    w.insert_prey(slither_sim::ReplayPrey {
        prey: entity(43., 0.),
        mode: slither_sim::PreyMode::Roaming,
    })
    .unwrap();
    w.step(&[Some(Action::default())]).unwrap();
    assert!(w.prey().is_empty());
    let caught = w.time();
    w.retire(0).unwrap();
    for _ in 0..3 {
        w.step(&[None]).unwrap();
        assert!(w.prey().is_empty());
    }
    w.step(&[None]).unwrap();
    assert_eq!(w.prey().len(), 1);
    assert!((w.time() - caught - w.config().prey.respawn_seconds).abs() < 1e-15);
}

#[test]
fn nonfinite_prey_motion_ends_the_world_without_poisoning_positions() {
    let mut w = Simulator::new(slither_sim::WorldOptions {
        seed: 1,
        config: Config {
            dt: 2.,
            boundary_mode: BoundaryMode::Hard,
            food_count: 0,
            ambient_replenish_per_second: 0.,
            prey: PreyConfig {
                count: 1,
                cruise_speed: f64::MAX,
                escape_speed: f64::MAX,
                sprint_speed: f64::MAX,
                turn_rate: 0.,
                ..Default::default()
            },
            ..Config::sandbox()
        },
        population: slither_sim::InitialPopulation::Empty,
    })
    .unwrap();
    let error = w.step(&[]).unwrap_err();
    let CoreStepError::Stopped(cause) = &error else {
        panic!("{error}")
    };
    assert_eq!(cause.kind, ErrorKind::NumericOverflow);
    assert_eq!(cause.field.as_deref(), Some("prey.position"));
    assert_eq!(w.status(), WorldStatus::Stopped(cause));
    assert_eq!(w.time(), 2.);
    assert!(w.prey().iter().all(|prey| prey.position.finite()));
    let time = w.time();
    let before = serde_json::to_value(w.checkpoint().unwrap()).unwrap();
    assert!(
        matches!(w.step(&[]), Err(CoreStepError::Rejected(ref e)) if e.kind == ErrorKind::WorldStopped)
    );
    assert_eq!(
        serde_json::to_value(w.checkpoint().unwrap()).unwrap(),
        before
    );
    assert_eq!(w.status(), WorldStatus::Stopped(cause));
    assert_eq!(w.time(), time);
}

#[test]
fn batched_prey_pickup_sweeps_each_relative_substep() {
    for count in [1, 512] {
        let mut w = Simulator::new(slither_sim::WorldOptions {
            seed: 1,
            config: Config {
                dt: 0.028,
                radius: 3000.,
                food_count: 0,
                ambient_replenish_per_second: 0.,
                kiosk: KioskConfig {
                    enabled: false,
                    ..Default::default()
                },
                ..Config::sandbox()
            },
            population: slither_sim::InitialPopulation::Placed {
                ids: vec!["a".into()],
                placement: slither_sim::Placement::TestRing,
            },
        })
        .unwrap();
        w.retire(0).unwrap();
        w.respawn(0, Point::default(), 0., 2).unwrap();
        let mut projected = w.clone();
        projected.step(&[Some(Action::default())]).unwrap();
        let snake = &projected.snakes()[0];
        let (mouth, radius) =
            physics::pickup_circle(snake.head, snake.heading, snake.speed, snake.segments);
        let lead = Point {
            x: mouth.x - snake.head.x,
            y: mouth.y - snake.head.y,
        };
        let prey = Prey {
            position: Point { x: -10., y: 20. },
            target_heading: std::f64::consts::FRAC_PI_2,
            ..entity(0., 2000.)
        };
        let mut moved = prey.clone();
        let start = Point {
            x: prey.position.x - lead.x,
            y: prey.position.y - lead.y,
        };
        let mut prior = start;
        let mut closest = f64::INFINITY;
        for k in 1..=4 {
            moved.advance_server_tick(20.);
            let now = Point {
                x: moved.position.x - lead.x - snake.head.x * k as f64 / 4.,
                y: moved.position.y - lead.y - snake.head.y * k as f64 / 4.,
            };
            closest = closest.min(physics::segment_distance(Point::default(), prior, now));
            prior = now;
        }
        assert!(closest < radius - 0.5);
        assert!(physics::segment_distance(Point::default(), start, prior) > radius + 0.5);
        {
            let mut config = w.config().clone();
            config.prey.turn_rate = 20.;

            config.prey.cruise_speed = 2000.;

            config.prey.escape_speed = 2000.;

            config.prey.sprint_speed = 2000.;

            config.prey.flee_half_width = 1.;
            support::reconfigure(&mut w, config);
        }
        for id in 0..count {
            w.insert_prey(slither_sim::ReplayPrey {
                prey: Prey {
                    id,
                    position: if id == 0 {
                        prey.position
                    } else {
                        Point { x: 1000., y: 1000. }
                    },
                    ..prey.clone()
                },
                mode: slither_sim::PreyMode::Roaming,
            })
            .unwrap();
        }
        w.step(&[Some(Action::default())]).unwrap();
        assert!(
            !w.prey().iter().any(|prey| prey.id == 0),
            "{count}: curved prey survived"
        );
        assert!(w.snakes()[0].length > 2.);
    }
}

#[test]
fn indexed_prey_arc_can_leave_its_endpoint_bounds() {
    for count in [1, 512] {
        let mut w = Simulator::new(slither_sim::WorldOptions {
            seed: 1,
            config: Config {
                dt: 0.084,
                radius: 3000.,
                boundary_mode: BoundaryMode::Hard,
                food_count: 0,
                ambient_replenish_per_second: 0.,
                kiosk: KioskConfig {
                    enabled: false,
                    ..Default::default()
                },
                ..Config::sandbox()
            },
            population: slither_sim::InitialPopulation::Placed {
                ids: vec!["a".into()],
                placement: slither_sim::Placement::TestRing,
            },
        })
        .unwrap();
        w.retire(0).unwrap();
        w.respawn(0, Point::default(), 0., 2).unwrap();
        {
            let mut config = w.config().clone();
            config.prey = PreyConfig {
                count: 0,
                cruise_speed: 6000.,
                escape_speed: 6000.,
                sprint_speed: 6000.,
                turn_rate: std::f64::consts::PI / (12. * physics::LOOP_SECONDS),
                flee_half_width: 1.,
                ..Default::default()
            };
            support::reconfigure(&mut w, config);
        }
        let prey = Prey {
            position: Point { x: -100., y: -150. },
            target_heading: std::f64::consts::PI,
            ..entity(0., 6000.)
        };
        let mut moved = prey.clone();
        let mut rightmost = prey.position.x;
        for _ in 0..12 {
            moved.advance_server_tick(w.config().prey.turn_rate);
            rightmost = rightmost.max(moved.position.x);
        }
        // Both endpoints lie left of every mouth sweep, while the arc bends in.
        assert!(prey.position.x <= -100. && moved.position.x <= -100.);
        assert!(rightmost > 30.);
        for id in 0..count {
            w.insert_prey(slither_sim::ReplayPrey {
                prey: Prey {
                    id,
                    position: if id == 0 {
                        prey.position
                    } else {
                        Point { x: 1000., y: 1000. }
                    },
                    ..prey.clone()
                },
                mode: slither_sim::PreyMode::Roaming,
            })
            .unwrap();
        }
        w.step(&[Some(Action::default())]).unwrap();
        assert!(!w.prey().iter().any(|p| p.id == 0), "{count}: arc survived");
    }
}
