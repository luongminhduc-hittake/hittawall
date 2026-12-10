use std::collections::{HashMap, HashSet};

use crate::os::process::Process;

/// A scope count read from game memory. `Class::new` already guards its
/// `field_count` the same way: a negative count is a huge `usize` and a loop
/// that never ends, on the game thread, with no crash and no log.
fn valid_scope_count(count: i32) -> bool {
    (0..=0x10000).contains(&count)
}

pub struct Schema {
    scopes: HashMap<String, ModuleScope>,
}

impl Schema {
    pub fn new(process: &Process, schema_module: usize) -> Option<Self> {
        let schema_system =
            process.scan("48 8b 05 ? ? ? ? 48 8d 15 ? ? ? ? 4c 89 e9", schema_module)?;
        let schema_system = process.get_relative_address(schema_system, 3, 7);
        let schema_system: usize = process.read(schema_system);

        let type_scopes_len: i32 = process.read(schema_system + 0x1F0);
        if !valid_scope_count(type_scopes_len) {
            utils::warn!("implausible type scope count: {type_scopes_len}");
            return None;
        }
        let type_scopes_vec: usize = process.read(schema_system + 0x1F8);
        let mut scopes = HashMap::new();
        for i in 0..type_scopes_len as usize {
            let type_scope_address = process.read(type_scopes_vec + (i * 8));
            let type_scope = ModuleScope::new(process, type_scope_address);
            scopes.insert(type_scope.name.clone(), type_scope);
        }

        Some(Self { scopes })
    }

    pub fn get_library(&self, library: &str) -> Option<&ModuleScope> {
        self.scopes.get(library)
    }
}

pub struct ModuleScope {
    name: String,
    classes: HashMap<String, Class>,
}

impl ModuleScope {
    fn new(process: &Process, address: usize) -> Self {
        let name = process.read_string(address + 0x08);

        let mut classes = HashMap::new();
        // seems to be 256 hash buckets, each 0x48 bytes
        for bucket in 0..256 {
            let mut current_element: usize = process.read(address + 0x600 + (bucket * 0x48));

            while current_element != 0 {
                let data: usize = process.read(current_element + 0x10);
                insert_class(process, &mut classes, data);
                current_element = process.read(current_element + 0x08);
            }
        }

        // free list, since not everything is in the hash buckets (why?)
        let mut current_blob: usize = process.read(address + 0x580);
        let mut visited = HashSet::new();
        while current_blob != 0 && visited.insert(current_blob) && visited.len() <= 0x10000 {
            let data: usize = process.read(current_blob + 0x10);
            if process.data_range.contains(&data) {
                insert_class(process, &mut classes, data);
            }
            current_blob = process.read(current_blob);
        }

        Self { name, classes }
    }

    /// Quiet on purpose: the caller names the miss with its own offset path, and
    /// the log is written once per break, not once per field per retry.
    pub fn get(&self, class: &str, field: &str) -> Option<usize> {
        self.classes.get(class)?.get(field)
    }

    pub fn get_class(&self, class: &str) -> Option<&Class> {
        self.classes.get(class)
    }
}

#[cfg(test)]
impl ModuleScope {
    /// A scope built from a table instead of game memory: lets the offset resolve
    /// run over a schema where a field has been renamed away, without a live CS2.
    pub fn for_test(classes: &[(&str, &[(&str, usize)])]) -> Self {
        Self {
            name: "test".to_owned(),
            classes: classes
                .iter()
                .map(|(name, fields)| {
                    (
                        (*name).to_owned(),
                        Class {
                            name: (*name).to_owned(),
                            fields: fields
                                .iter()
                                .map(|(field, offset)| ((*field).to_owned(), *offset))
                                .collect(),
                            size: 0x100,
                        },
                    )
                })
                .collect(),
        }
    }
}

fn insert_class(process: &Process, classes: &mut HashMap<String, Class>, data: usize) {
    if data == 0 {
        return;
    }

    let class = Class::new(process, data);
    if !class.name.is_empty() {
        classes.insert(class.name.clone(), class);
    }
}

pub struct Class {
    name: String,
    fields: HashMap<String, usize>,
    size: i32,
}

impl Class {
    fn new(process: &Process, address: usize) -> Self {
        let name = process.read_string(process.read(address + 0x08));

        let mut fields = HashMap::new();
        let field_count: i16 = process.read(address + 0x24);
        let size = process.read(address + 0x20);
        if !(0..=20000).contains(&field_count) {
            return Self { name, fields, size };
        }
        let fields_vec: usize = process.read(address + 0x30);
        for i in 0..field_count as usize {
            let field = Field::new(process, fields_vec + (0x20 * i));
            fields.insert(field.name, field.offset);
        }
        Self { name, fields, size }
    }

    fn get(&self, field: &str) -> Option<usize> {
        self.fields.get(field).copied()
    }

    pub fn size(&self) -> i32 {
        self.size
    }
}

struct Field {
    name: String,
    offset: usize,
}

impl Field {
    fn new(process: &Process, address: usize) -> Self {
        let name = process.read_string(process.read(address));
        let offset = process.read::<i32>(address + 0x10) as usize;

        Self { name, offset }
    }
}

#[cfg(test)]
mod tests {
    use super::valid_scope_count;

    #[test]
    fn a_negative_scope_count_is_refused_before_the_loop() {
        assert!(!valid_scope_count(-1), "as usize would be 1.8e19 passes");
        assert!(!valid_scope_count(i32::MIN));
    }

    #[test]
    fn the_scope_count_is_checked_before_the_loop() {
        // reaching the loop needs a live cs2 process, so pin the wiring itself:
        // read the count, refuse it, and only then loop
        let source = include_str!("schema.rs");
        let read = source.find("let type_scopes_len: i32").expect("read");
        let guard = source
            .find("valid_scope_count(type_scopes_len)")
            .expect("guard");
        let loop_start = source
            .find("for i in 0..type_scopes_len as usize")
            .expect("loop");
        assert!(
            read < guard && guard < loop_start,
            "guard phai chay truoc vong lap"
        );
    }

    #[test]
    fn a_reasonable_scope_count_passes_the_guard() {
        assert!(valid_scope_count(0));
        assert!(valid_scope_count(1));
        assert!(valid_scope_count(0x10000));
        assert!(!valid_scope_count(0x10001), "way past any real schema");
    }
}
