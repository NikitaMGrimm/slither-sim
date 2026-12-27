//! Bounded synthetic engine work, independent of socket scheduling.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum EngineWorld {
    SpawnOverload,
    CollisionGrid,
    RawOfficial,
    PreyRefill,
    PreyDecisions,
    PreySight,
}

impl EngineWorld {
    pub(super) fn epoch_ticks(self) -> usize {
        if matches!(self, Self::RawOfficial) {
            return 72;
        }
        16
    }
    pub(super) fn name(self) -> &'static str {
        if matches!(self, Self::PreySight) {
            return "engine-prey-sight-2048";
        }
        if matches!(self, Self::PreyDecisions) {
            return "engine-prey-decisions-8192";
        }
        if matches!(self, Self::PreyRefill) {
            return "engine-prey-refill-16384";
        }
        if matches!(self, Self::RawOfficial) {
            return "engine-raw-official-500";
        }
        if matches!(self, Self::CollisionGrid) {
            return "engine-collision-grid-4096";
        }
        "engine-battledome-spawn-318"
    }
    pub(super) fn mode(self) -> &'static str {
        if matches!(self, Self::RawOfficial) {
            return "official";
        }
        if matches!(
            self,
            Self::CollisionGrid | Self::PreyRefill | Self::PreyDecisions | Self::PreySight
        ) {
            return "sandbox";
        }
        "battledome"
    }
    pub(super) fn operation(self) -> &'static str {
        if matches!(self, Self::PreySight) {
            return "observe";
        }
        if matches!(self, Self::RawOfficial) {
            return "raw-tick";
        }
        if matches!(
            self,
            Self::CollisionGrid | Self::PreyRefill | Self::PreyDecisions
        ) {
            return "step";
        }
        "admission-searches+raw-tick"
    }
    pub(super) fn synthetic(self) -> &'static str {
        if matches!(self, Self::PreySight) {
            return "batch observations of 2048 ring snakes with 32768 roaming prey in a fixed sandbox";
        }
        if matches!(self, Self::PreyDecisions) {
            return "first tick with 8192 roaming prey and 8192 ring snakes, heading zero and no boost";
        }
        if matches!(self, Self::PreyRefill) {
            return "empty replay world replenishing 16384 prey in one tick; no snakes or food";
        }
        if matches!(self, Self::RawOfficial) {
            return "500 synthetic coiled grown bodies (64..127 anchors); official preset and delivery; straight controls; 144-tick warmup from tick zero; no sockets or decoded clients";
        }
        if matches!(self, Self::CollisionGrid) {
            return "4096 separated straight bodies on a 64 by 64 lattice; 4095 eight-anchor snakes and one 532-anchor snake; fixed heading, no food or prey; 16-tick epochs";
        }
        "study-derived 318-snake geometry at time zero; fresh ambient ecology; constant boost; frozen refused/successful search seeds; no live-capacity claim"
    }
    pub(super) fn config(self) -> Config {
        if matches!(self, Self::PreySight) {
            let mut config = Config::sandbox();
            config.radius = 100000.;
            config.food_count = 0;
            config.ambient_replenish_per_second = 0.;
            config.prey.count = 32768;
            return pinned_config(self.name(), config);
        }
        if matches!(self, Self::PreyDecisions) {
            let mut config = Config::sandbox();
            config.radius = 100000.;
            config.food_count = 0;
            config.ambient_replenish_per_second = 0.;
            config.prey.count = 8192;
            return pinned_config(self.name(), config);
        }
        if matches!(self, Self::PreyRefill) {
            let mut config = Config::sandbox();
            config.radius = 50000.;
            config.food_count = 0;
            config.ambient_replenish_per_second = 0.;
            config.prey.count = 16384;
            config.prey.respawn_seconds = 1e-7;
            return pinned_config(self.name(), config);
        }
        if matches!(self, Self::RawOfficial) {
            return pinned_config(self.name(), Config::official(500));
        }
        if matches!(self, Self::CollisionGrid) {
            let mut config = Config::sandbox();
            config.radius = 60000.;
            config.dynamic_radius = false;
            config.size_to_population = false;
            config.food_count = 0;
            config.ambient_replenish_per_second = 0.;
            config.prey.count = 0;
            config.kiosk.enabled = false;
            return pinned_config(self.name(), config);
        }
        let mut config = Config::battledome();
        let scale = 11333.603134043473 / config.radius;
        // Freezing the wall also freezes its grown pit and spawn band.
        // Disabling seat-following otherwise restores the small ring.
        config.pit.as_mut().unwrap().radius *= scale;
        #[cfg(slither_spawn_config)]
        {
            config.spawn.min_radius = config.spawn.min_radius.map(|r| r * scale);
            config.spawn.max_radius = config.spawn.max_radius.map(|r| r * scale);
        }
        #[cfg(not(slither_spawn_config))]
        {
            config.spawn_radius = config.spawn_radius.map(|r| r * scale);
            config.spawn_radius_max = config.spawn_radius_max.map(|r| r * scale);
        }
        config.radius = 11333.603134043473;
        config.food_count = (config.food_count as f64 * scale * scale) as usize;
        config.ambient_replenish_per_second *= scale * scale;
        config.dynamic_radius = false;
        config.size_to_population = false;
        pinned_config(self.name(), config)
    }
    pub(super) fn definition(self) -> Value {
        if matches!(self, Self::PreySight) {
            return json!({"version":1,"config":self.config(), "construction":self.synthetic(),
                "warmupBatches":1, "trace":"initial state, events and all observations"});
        }
        if matches!(self, Self::PreyRefill | Self::PreyDecisions) {
            return json!({"version":1, "config":self.config(), "construction":self.synthetic(),
                "epochTicks":1, "warmupTicks":0, "trace":"initial and final state and events"});
        }
        if matches!(self, Self::RawOfficial) {
            return json!({"version":1,"config":self.config(),"protocol":19,"delivery":"official",
                "construction":self.synthetic(),"population":500,"warmupTicks":144,
                "epochTicks":self.epoch_ticks(),"heading":0,"boost":false,
                "lattice":[25,20],"pitchRadiusFraction":0.055,"coilRadius":200,
                "trace":"ordered raw slot/tick/scheduled-time-bits/frame bytes from tick zero and terminal host/view state"});
        }
        if matches!(self, Self::CollisionGrid) {
            return json!({"version":1, "config":self.config(),
                "construction":self.synthetic(), "population":4096,
                "latticePitch":512, "anchorSpacing":42, "grownSlot":0,
                "segments":[532,8], "heading":0, "boost":false,
                "warmupTicks":0, "epochTicks":self.epoch_ticks(),
                "trace":"complete initial and per-tick authoritative state and events"});
        }
        use sha2::{Digest, Sha256};
        let hash: String = Sha256::digest(include_bytes!("catalog_spawn.bin"))
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        json!({"version":3, "config":self.config(), "protocol":19,
            "delivery":"official", "construction":self.synthetic(),
            "epochTicks":self.epoch_ticks(), "warmupTicks":0, "recipients":318,
            "trace":"initial/final complete authoritative state; per-tick ordered wire and search results; extra full state every 72 operations",
            "fixtureSha256":hash, "spawnSearchSeeds":[40,0], "spawnSearchWaitedSeconds":0,
            "foodConstruction":"first 18,346 admitted ambient pellets from a separate seed-7 world with foodCount=100,000 before pit-area scaling, same fixed geometry; no imported food history",
            "fixtureFormat":"320 slots; little-endian f64 alive flag then living head/heading/fam/speed/body count/body xy; exact geometry, new life timers"})
    }
}

#[cfg(feature = "perf-internals")]
pub(super) fn run(args: &Args, world: EngineWorld, out: &mut impl Write) -> Result<Value, String> {
    use crate::catalog_backend::Fixture;
    if args.parallel {
        return Err("simulation-thread rows are serial".into());
    }
    if matches!(world, EngineWorld::PreySight) {
        return prey_sight(args, world, out);
    }
    if matches!(world, EngineWorld::RawOfficial) {
        return catalog_raw::run(args, world, out);
    }
    if matches!(world, EngineWorld::CollisionGrid) {
        return catalog_collision::run(args, world, out);
    }
    if matches!(world, EngineWorld::PreyRefill | EngineWorld::PreyDecisions) {
        return prey_tick(args, world, out);
    }
    let setup = Instant::now();
    let mut fixture = Fixture::new(world)?;
    let setup_seconds = setup.elapsed().as_secs_f64();
    let mut meter = Meter::default();
    let initial = fixture.census();
    let initial_wire = fixture.initial_wire();
    if args.trace {
        line(
            out,
            json!({"kind":"initial", "case":args.case, "snapshot":world_events(fixture.world())?, "census":initial, "wire":initial_wire}),
        )?;
        line(out, json!({"kind":"warmed","ticks":0}))?;
    } else {
        drop(initial_wire);
    }
    let epoch = world.epoch_ticks();
    let mut bytes = 0usize;
    let mut refused = 0usize;
    let mut successful = 0usize;
    let mut operation_cpu = Some(0.);
    let mut minimum = fixture.world().living();
    for iteration in 0..args.iterations {
        if iteration > 0 && iteration % epoch == 0 {
            fixture = Fixture::new(world)?;
            let initial_wire = fixture.initial_wire();
            if args.trace {
                line(
                    out,
                    json!({"kind":"epoch","iteration":iteration,"snapshot":world_events(fixture.world())?,"wire":initial_wire}),
                )?;
            }
        }
        fixture.control();
        let cpu_start = (!args.trace).then(host_load::cpu_seconds).flatten();
        let searches = meter.operation(args.trace, || fixture.tick())?;
        if !args.trace {
            operation_cpu = operation_cpu
                .zip(cpu_start)
                .zip(host_load::cpu_seconds())
                .map(|((total, start), end)| total + end - start);
        }
        refused += searches.iter().filter(|r| r.is_err()).count();
        successful += searches.iter().filter(|r| r.is_ok()).count();
        let wire = fixture.drain()?;
        bytes += wire.iter().map(|(_, _, data)| data.len()).sum::<usize>();
        minimum = minimum.min(fixture.world().living());
        if args.trace {
            let mut record =
                json!({"kind":"step","iteration":iteration,"searches":searches,"wire":wire});
            if (iteration + 1) % 72 == 0 || iteration + 1 == args.iterations {
                record["snapshot"] = world_events(fixture.world())?;
            }
            line(out, record)?;
        }
    }
    if args.trace {
        line(
            out,
            json!({"kind":"end","case":args.case,"operations":args.iterations,"census":fixture.census()}),
        )?;
    }
    if bytes == 0 || refused == 0 || successful == 0 || minimum < 300 {
        return Err("engine fixture lost its intended population or emitted no wire bytes".into());
    }
    // Sixteen-tick epochs reset before the first 504 ms food update.
    let mut result = report(
        args,
        meter,
        world.operation(),
        json!({"initial":initial,"final":fixture.census(),
        "minimumLiving":minimum,"wireBytes":bytes,"refusedSearches":refused,"successfulSearches":successful,
        "setupSeconds":if args.trace {Value::Null}else{json!(setup_seconds)},
        "foodUpdateTicks": 0,
        "profile":"unsupported: raw host tick has no phase-profile API"}),
    );
    if !args.trace {
        result["timing"]["operationCpuSeconds"] = json!(operation_cpu);
    }
    Ok(result)
}

#[cfg(feature = "perf-internals")]
fn prey_tick(args: &Args, kind: EngineWorld, out: &mut impl Write) -> Result<Value, String> {
    let config = kind.config();
    let population = if matches!(kind, EngineWorld::PreyDecisions) {
        8192
    } else {
        0
    };
    let actions = vec![
        Some(Action {
            heading: 0.,
            boost: false
        });
        population
    ];
    let mut meter = Meter::default();
    let mut profile = StepProfile::default();
    for iteration in 0..args.iterations {
        let mut world = if population == 0 {
            Simulator::from_scenario(SEED, config.clone(), Default::default())
                .map_err(|e| e.to_string())?
        } else {
            runtime::ring(SEED, config.clone(), population)?
        };
        runtime::record_events(&mut world);
        if args.trace && iteration == 0 {
            line(
                out,
                json!({"kind":"initial", "case":args.case, "snapshot":world_events(&world)?}),
            )?;
            line(out, json!({"kind":"warmed","ticks":0}))?;
        }
        meter.operation(args.trace, || {
            if args.profile {
                world.step_profiled(&actions, &mut profile)
            } else {
                world.step(&actions)
            }
            .map_err(|e| e.to_string())
        })?;
        if population == 0 && world.prey().len() != 16384 {
            return Err("prey refill did not reach its target".into());
        }
        if world.living() != population {
            return Err("prey decision fixture lost a living snake".into());
        }
        if args.trace {
            line(
                out,
                json!({"kind":"step", "iteration":iteration, "snapshot":world_events(&world)?}),
            )?;
        }
    }
    if args.trace {
        line(
            out,
            json!({"kind":"end", "case":args.case, "operations":args.iterations}),
        )?;
    }
    Ok(report(
        args,
        meter,
        kind.operation(),
        json!({"preyPerTick":config.prey.count,
        "profile":if args.profile {Some(profile)} else {None}}),
    ))
}

#[cfg(feature = "perf-internals")]
fn prey_sight(args: &Args, kind: EngineWorld, out: &mut impl Write) -> Result<Value, String> {
    let world = runtime::ring(SEED, kind.config(), 2048)?;
    let mut observations = world.observe_all();
    let mut meter = Meter::default();
    if args.trace {
        line(
            out,
            json!({"kind":"initial","case":args.case,"snapshot":world_events(&world)?}),
        )?;
        line(out, json!({"kind":"warmed","ticks":0}))?;
    }
    for iteration in 0..args.iterations {
        meter.operation(args.trace, || {
            world.observe_all_into(&mut observations);
            Ok(())
        })?;
        if args.trace {
            line(
                out,
                json!({"kind":"decision","iteration":iteration,"observations":observations}),
            )?;
        }
    }
    if args.trace {
        line(
            out,
            json!({"kind":"end","case":args.case,"operations":args.iterations}),
        )?;
    }
    Ok(report(
        args,
        meter,
        kind.operation(),
        json!({"living":world.living(),"prey":world.prey().len()}),
    ))
}
