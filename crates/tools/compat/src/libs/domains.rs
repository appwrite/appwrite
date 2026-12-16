//! Mirrors tests/compat/domains/Adapter.php. Verify each fixture outside the measured closure.
use std::hint::black_box;
use std::sync::Arc;
use utopia_domains::registrar::{Cache, Mock, Registrar, Registration};
use utopia_domains::validator::{public_domain, registrable_domain};

use crate::adapter::Fault;
use crate::bench::Bench;

pub const BENCHES: &[(&str, &str)] = &[
    ("public", "Check the host of a public URL"),
    ("registrable", "Check a subdomain under a multi-label suffix"),
    ("price_cache", "Read a warm premium price from the memory cache"),
];

pub async fn bench(name: &str) -> Result<Bench, Fault> {
    match name {
        "public" | "registrable" => {
            let check: fn() -> bool = if name == "public" {
                || public_domain("https://shop.example.co.uk/path", &[])
            } else {
                || registrable_domain("shop.example.co.uk")
            };
            assert!(check());
            Ok(Bench::sync(move || {
                black_box(check());
            }))
        }
        "price_cache" => {
            let mut mock = Mock::default();
            mock.cache = Cache::new(utopia_cache::Memory::new());
            let mock = Arc::new(mock);
            let quote = || mock.get_price("premium.com", 1, Registration::New, 3600);
            quote().await.unwrap();
            let price = quote().await.unwrap();
            assert!(price.premium && price.price == 5000.0);
            Ok(Bench::future(move || {
                let mock = Arc::clone(&mock);
                async move {
                    black_box(mock.get_price("premium.com", 1, Registration::New, 3600).await.unwrap());
                }
            }))
        }
        _ => Err(Fault::new(format!("domains: unknown benchmark {name}"))),
    }
}
