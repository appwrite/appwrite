//! Client identity for challenges. The two readonly properties are the entire state.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::exception::throw;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_abuse::Identity;

use crate::classes::engine::{self, Declared, MAY_BE_LONG, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method};
use crate::libraries::Library;
use crate::panic::guarded;

pub const LIBRARY: Library = Library { name: "abuse-identity", switchable: true, startup: register, ..Library::NONE };
const NAME: &str = "Utopia\\Abuse\\Challenge\\Identity";
static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static V4: Property = Property::new("ipv4Bits");
static V6: Property = Property::new("ipv6Bits");

const METHODS: &[Method] = &[
    Method {
        name: "__construct",
        handler: guarded!(construct),
        flags: leaf::PUBLIC,
        params: &[("ipv4Bits", MAY_BE_LONG, Some("24")), ("ipv6Bits", MAY_BE_LONG, Some("48"))],
        returns: 0,
    },
    Method {
        name: "ipPrefix",
        handler: guarded!(prefix),
        flags: leaf::PUBLIC,
        params: &[("ip", MAY_BE_STRING, None)],
        returns: MAY_BE_STRING,
    },
    Method {
        name: "userAgentHash",
        handler: guarded!(hash),
        flags: leaf::PUBLIC,
        params: &[("userAgent", MAY_BE_STRING, None)],
        returns: MAY_BE_STRING,
    },
];

fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS)
        .flags(ClassFlags::Final | ClassFlags::ReadonlyClass | ClassFlags::NoDynamicProperties)
        .registration(|class, tables| {
            leaf::patch(class, METHODS, tables, &[]);
            for property in [&V4, &V6] {
                engine::declare_property(
                    class,
                    property,
                    PropertyType::Mask(MAY_BE_LONG),
                    Declared { private: true, readonly: true, promoted: true },
                    None,
                );
            }
            CLASS.store(class, Ordering::Release);
        })
        .register()
}

fn identity(v4: i64, v6: i64) -> Option<Identity> {
    Identity::new(v4, v6)
        .map_err(|error| {
            let class = ClassEntry::try_find(error.php_class()).unwrap_or_else(ce::exception);
            let _ = throw(class, &error.to_string());
        })
        .ok()
}

fn construct(ex: &mut ExecuteData, _: &mut Zval) {
    let mut bits = [Identity::DEFAULT_IPV4_BITS, Identity::DEFAULT_IPV6_BITS];
    for (i, n) in bits.iter_mut().enumerate() {
        if let Some(arg) = engine::arg(ex, i) {
            let Some(value) = engine::long_arg(ex, u32::try_from(i + 1).expect("two arguments"), arg) else { return };
            *n = value;
        }
    }
    let Some(this) = leaf::this(ex) else { return };
    for (property, n) in [&V4, &V6].into_iter().zip(bits) {
        let mut value = Zval::new();
        value.set_long(n);
        engine::initialize(leaf::stored(&CLASS), this, property, value);
        if engine::has_exception() {
            return;
        }
    }
    let _ = identity(bits[0], bits[1]);
}

fn prefix(ex: &mut ExecuteData, ret: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Abuse\\Challenge\\Identity::ipPrefix") else { return };
    let Some(ip) = engine::str_zval_arg(ex, 1, arg) else { return };
    let Some(this) = leaf::this(ex) else { return };
    let mut bits = |property: &Property| {
        engine::private_slot(this, property)
            .and_then(|v| v.long())
            .or_else(|| engine::read(leaf::stored(&CLASS), this, property.name())?.long())
    };
    let Some(v4) = bits(&V4) else { return };
    let Some(v6) = bits(&V6) else { return };
    let Some(client) = identity(v4, v6) else { return };
    leaf::set_built(ret, |out, _| {
        let result = client.write_prefix(ip.zend_str().expect("string").as_bytes(), out, |packed| {
            engine::call("inet_ntop", &[&engine::string(packed)])?.string()
        });
        if let Err(error) = result {
            let _ = throw(ce::value_error(), &error.to_string());
            return None;
        }
        (!engine::has_exception()).then_some(())
    });
}

fn hash(ex: &mut ExecuteData, ret: &mut Zval) {
    let Some(arg) = leaf::value_arg(ex, "Utopia\\Abuse\\Challenge\\Identity::userAgentHash") else { return };
    if let Some(ua) = arg.zend_str() {
        leaf::set_str(ret, &Identity::default().user_agent_hex(ua.as_bytes()));
    } else if let Some(ua) = engine::str_arg(ex, 1, arg) {
        leaf::set_str(ret, &Identity::default().user_agent_hex(&ua));
    }
}
