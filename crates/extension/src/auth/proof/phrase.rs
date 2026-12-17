//! PHP phrases use the service's lists as per-instance defaults.
use std::sync::atomic::{AtomicPtr, Ordering};

use ext_php_rs::types::{ZendObject, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData};
use utopia_auth::phrase_words::{ADJECTIVES, NOUNS};

use crate::classes::engine::{self, Declared, MAY_BE_ARRAY, MAY_BE_STRING, Property, PropertyType};
use crate::classes::leaf::{self, Method, PUBLIC};
use crate::panic::guarded;

static CLASS: AtomicPtr<ClassEntry> = AtomicPtr::new(std::ptr::null_mut());
static FIRST: Property = Property::new("adjectives");
static SECOND: Property = Property::new("nouns");
const METHODS: &[Method] =
    &[Method { name: "generate", handler: guarded!(generate), flags: PUBLIC, params: &[], returns: MAY_BE_STRING }];

fn base() -> &'static ClassEntry {
    leaf::stored(&super::CLASS)
}

pub(super) fn register() -> ext_php_rs::error::Result<()> {
    leaf::build("Utopia\\Auth\\Proofs\\Phrase", (base, super::NAME), METHODS, |class, tables| {
        for (property, words) in [(&FIRST, ADJECTIVES.as_slice()), (&SECOND, NOUNS.as_slice())] {
            engine::declare_property(
                class,
                property,
                PropertyType::Mask(MAY_BE_ARRAY),
                Declared { private: true, readonly: false, promoted: false },
                Some(engine::string_list(words)),
            );
        }
        CLASS.store(class, Ordering::Release);
        leaf::patch(class, METHODS, tables, &[]);
    })
}

fn choose(this: &mut ZendObject, property: &Property) -> Option<Zval> {
    let list = engine::get(leaf::stored(&CLASS), this, property)?;
    let mut min = Zval::new();
    min.set_long(0);
    let mut max = Zval::new();
    max.set_long(list.array()?.len() as i64 - 1);
    let index = engine::call("random_int", &[&min, &max])?;
    engine::dimension_of(&list, &index)
}

fn generate(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(this) = leaf::this(ex) else { return };
    let Some(first) = choose(this, &FIRST) else { return };
    let Some(second) = choose(this, &SECOND) else { return };
    let Some(mut out) = engine::to_string(&first) else { return };
    out.push(b' ');
    if engine::append_string(&second, &mut out).is_some() {
        *retval = engine::string(&out);
    }
}
