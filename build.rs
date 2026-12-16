fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Shared performance examples also compile against older runtimes whose
    // HostConfig predates dedicated world workers.
    println!("cargo:rustc-check-cfg=cfg(slither_host_world_threads)");
    println!("cargo:rerun-if-changed=src/client/server.rs");
    if std::fs::read_to_string("src/client/server.rs")
        .is_ok_and(|source| source.contains("\n    pub world_threads: usize,"))
    {
        println!("cargo:rustc-cfg=slither_host_world_threads");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_host_view_threads)");
    if std::fs::read_to_string("src/client/server.rs")
        .is_ok_and(|source| source.contains("\n    pub view_threads: usize,"))
    {
        println!("cargo:rustc-cfg=slither_host_view_threads");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_raw_view_threads)");
    println!("cargo:rerun-if-changed=src/client/simulation/broadcast/perf.rs");
    if std::fs::read_to_string("src/client/simulation/broadcast/perf.rs")
        .is_ok_and(|source| source.contains("pub fn set_view_threads("))
    {
        println!("cargo:rustc-cfg=slither_raw_view_threads");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_world_rules)");
    println!("cargo:rerun-if-changed=src/transport/frame.rs");
    if std::fs::read_to_string("src/transport/frame.rs")
        .is_ok_and(|source| source.contains("pub rules: WorldRules"))
    {
        println!("cargo:rustc-cfg=slither_world_rules");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_runtime_radius)");
    println!("cargo:rerun-if-changed=src/simulator.rs");
    let source = std::fs::read_to_string("src/simulator.rs").expect("simulator source");
    if source
        .split("pub struct Simulator {")
        .nth(1)
        .is_some_and(|fields| {
            fields
                .split('}')
                .next()
                .unwrap()
                .contains("\n    radius: f64,")
        })
    {
        println!("cargo:rustc-cfg=slither_runtime_radius");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_spawn_config)");
    if source.contains("\n    pub spawn: SpawnConfig,") {
        println!("cargo:rustc-cfg=slither_spawn_config");
    }
    // The performance overlay copies this build script and one shared adapter
    // into both revisions. Select the runtime API at compile time, without a
    // compatibility layer in the simulator or two copies of workload logic.
    println!("cargo:rustc-check-cfg=cfg(slither_private_state)");
    println!("cargo:rerun-if-changed=src/simulator/initialization.rs");
    if std::path::Path::new("src/simulator/initialization.rs").is_file() {
        println!("cargo:rustc-cfg=slither_private_state");
    }
    println!("cargo:rustc-check-cfg=cfg(slither_checkpoint)");
    println!("cargo:rerun-if-changed=src/simulator/checkpoint.rs");
    if std::path::Path::new("src/simulator/checkpoint.rs").is_file() {
        println!("cargo:rustc-cfg=slither_checkpoint");
    }
}
