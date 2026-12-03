# Utopia Balancer

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Choosing between endpoints: options with state, filters, and the First, Last, Random and RoundRobin algorithms.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-balancer = { git = "https://github.com/appwrite/appwrite" }
```

A balancer picks one endpoint out of many: a worker for the next job, a region for the next request. You give it options, filters that rule out the options that cannot serve right now, and an algorithm that chooses among the rest. Options are any type: usually a struct of your own with the fields filters and algorithms look at, such as a hostname or a CPU load. This guide covers the common tasks.

## Rotate between options

`RoundRobin` hands out each option in turn and starts over after the last. Start it at `-1` to begin with the first option.

```rust
use utopia_balancer::{Balancer, RoundRobin};

let mut balancer = Balancer::new(RoundRobin::new(-1));
for host in ["worker-1", "worker-2", "worker-3"] {
    balancer.add_option(host);
}

let mut picks = Vec::new();
for _ in 0..4 {
    picks.push(*balancer.run()?.expect("an option"));
}
assert_eq!(picks, ["worker-1", "worker-2", "worker-3", "worker-1"]);
```

## Skip options that cannot serve

Filters decide which options the algorithm may choose. An option must pass every filter. `filtered` lists all the options that pass, for when you act on every one of them rather than choosing.

```rust
use utopia_balancer::{Balancer, First};

struct Worker {
    hostname: &'static str,
    online: bool,
    cpu: u8,
}

let mut balancer = Balancer::new(First);
balancer
    .add_option(Worker { hostname: "worker-1", online: true, cpu: 80 })
    .add_option(Worker { hostname: "worker-2", online: false, cpu: 20 })
    .add_option(Worker { hostname: "worker-3", online: true, cpu: 35 })
    .add_filter(|w| w.online);

assert_eq!(balancer.filtered().len(), 2);

balancer.add_filter(|w| w.cpu < 50);
assert_eq!(balancer.run()?.map(|w| w.hostname), Some("worker-3"));
```

## Reproduce random choices

`Random` picks uniformly with PHP's Mersenne Twister. Seed it to replay a sequence in a test: `Random::seeded(7)` picks what PHP picks after `mt_srand(7)`.

```rust
use utopia_balancer::{Balancer, Random};

let mut balancer = Balancer::new(Random::seeded(7));
for dc in ["fra-1", "fra-2", "lon-1"] {
    balancer.add_option(dc);
}

let mut picks = Vec::new();
for _ in 0..3 {
    picks.push(*balancer.run()?.expect("an option"));
}
assert_eq!(picks, ["fra-1", "fra-2", "fra-2"]);
```

## Balance your own endpoint type

Filters and custom algorithms see your option type directly, so they read its fields with their own types.

```rust
use utopia_balancer::{Balancer, Last};

struct Upstream {
    url: &'static str,
    healthy: bool,
}

let mut balancer = Balancer::new(Last);
balancer
    .add_option(Upstream { url: "http://10.0.0.1", healthy: true })
    .add_option(Upstream { url: "http://10.0.0.2", healthy: true })
    .add_option(Upstream { url: "http://10.0.0.3", healthy: false })
    .add_filter(|u| u.healthy);

assert_eq!(balancer.run()?.map(|u| u.url), Some("http://10.0.0.2"));
```

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/balancer`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/balancer). Run these commands from a checkout of it. The [contributing guide](https://utopia-rs.dev/contributing) covers each step.

### Test

```bash
cargo test -p utopia-balancer
cargo clippy -p utopia-balancer --all-targets -- -D warnings
cargo fmt --all --check
```

### Compare with PHP

The utopia PHP extension serves this crate as every class of `Utopia\Balancer`, which no longer has a PHP implementation. `crates/extension/tests/run.sh` runs `packages/balancer/tests` on it in the development image.

## License

BSD-3-Clause. See [LICENSE](LICENSE).
