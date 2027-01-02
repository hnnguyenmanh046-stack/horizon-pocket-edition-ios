//! The facade: Minecraft's classes with their bodies taken out.
//!
//! Fabric mods are compiled against `net.minecraft.*`, and Fabric Loader and Mixin need a game
//! jar to load and patch. Horizon has no Java game, so the bridge makes one from the player's
//! own 26.3 jar, on the player's machine: every class keeps its name, superclass, interfaces,
//! fields, method names and descriptors, annotations and constant pool, and every method body
//! is replaced by a stub. Nothing of the facade is ever committed or shipped.
//!
//! Stubs, for now (phase 2):
//! - a method returns its type's default (`0`, `false`, `null`, nothing);
//! - a constructor calls the superclass (or `this`) constructor the original called, with
//!   default arguments, then returns, so the class still verifies;
//! - a static initializer does nothing.
//!
//! Format 2 also counts stub calls: each stubbed body first calls
//! `dev.horizonlab.bridge.StubCounter.hit("class.method(desc)")` (appended constant-pool
//! entries; skipped for classes whose pool would overflow). The counter class itself is
//! copied into the facade jar from the embedded bridge jar, so facade classes resolve it
//! with or without the bridge on the class path. When the embedded bridge jar has no
//! counter (an older prebuilt iOS jar), stubs stay plain and nothing is counted.
//!
//! Later phases route the stubs to Rust natives. The bridge makes facade objects with JNI's
//! `AllocObject`, which runs no constructor, so constructor stubs only run when a mod itself
//! writes `new` on a game class.
//!
//! Straight-line stubs need no `StackMapTable`. The constant pool is copied as it is, with the
//! class's own attributes (`BootstrapMethods`, `InnerClasses`, `NestHost`, `Record`...), so their
//! indices stay valid.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Bumped whenever the stubs change, so cached facades are rebuilt. Format 2 added the
/// StubCounter call; format 3 restored `Bootstrap.bootStrap`'s `wrapStreams` invoke anchor
/// so Fabric API's `BootstrapMixin` applies; bump again when `StubCounter.java` changes
/// (the cached facade carries its class bytes).
pub const FORMAT: u32 = 3;

/// The facade of this checkout's prepared game jars (`.local/minecraft/<version>/jars/`, made
/// by `horizon-prepare --prepare` from the player's own copy of the game), built once and kept
/// beside them in `bridge/facade.jar`. `root` is the folder holding `research-lock.json`.
/// Rebuilt when the jars or [`FORMAT`] change.
pub fn ensure(root: &Path) -> Result<PathBuf, String> {
    let lock = horizon_prepare::artifacts::Lock::read(root)?;
    let jars = lock.directory.join("jars");
    let inputs: Vec<PathBuf> = ["client.jar", "server.jar"]
        .iter()
        .map(|j| jars.join(j))
        .filter(|j| j.is_file())
        .collect();
    if inputs.is_empty() {
        return Err(format!(
            "no game jars in {}: run horizon-prepare --prepare first",
            jars.display()
        ));
    }
    let out = lock.directory.join("bridge/facade.jar");
    let stamp_path = lock.directory.join("bridge/facade.stamp");
    let mut stamp = format!("format {FORMAT}\n");
    for input in &inputs {
        let meta = std::fs::metadata(input).map_err(|e| format!("{}: {e}", input.display()))?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        stamp += &format!("{} {} {modified}\n", input.display(), meta.len());
    }
    if out.is_file() && std::fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str())
    {
        return Ok(out);
    }
    let started = std::time::Instant::now();
    let stats = build(&inputs, &out)?;
    std::fs::write(&stamp_path, stamp).map_err(|e| format!("{}: {e}", stamp_path.display()))?;
    log::info!(
        "Java mods: facade built in {} ms: {} classes, {} bodies stubbed, {} counted ({})",
        started.elapsed().as_millis(),
        stats.classes,
        stats.stubbed,
        stats.counted,
        out.display()
    );
    Ok(out)
}

/// The player's own client jar as `horizon-prepare` copied it, checked, into
/// `.local/minecraft/<version>/jars/client.jar`: Fabric's game jar, run as it is. (Its client
/// jar holds the server's classes too.)
pub fn game_jar(root: &Path) -> Result<PathBuf, String> {
    let lock = horizon_prepare::artifacts::Lock::read(root)?;
    let jar = lock.directory.join("jars/client.jar");
    if jar.is_file() {
        Ok(jar)
    } else {
        Err(format!(
            "no {}: run horizon-prepare --prepare first",
            jar.display()
        ))
    }
}

/// Every game jar `horizon-prepare` laid down, client first: 26.3 splits the game across
/// `client.jar` (client-only classes), `server-game.jar` (the shared game code) and
/// `server.jar`, so a facade of the client jar alone is missing classes the mods name
/// (jade/appleskin died on `net.minecraft.network.SkipPacketDecoderException`, which
/// lives in the shared jar). The client jar is required; the rest ride along if present.
pub fn game_jars(root: &Path) -> Result<Vec<PathBuf>, String> {
    let lock = horizon_prepare::artifacts::Lock::read(root)?;
    let client = lock.directory.join("jars/client.jar");
    if !client.is_file() {
        return Err(format!(
            "no {}: run horizon-prepare --prepare first",
            client.display()
        ));
    }
    let mut jars = vec![client];
    for name in ["server-game.jar", "server.jar"] {
        let jar = lock.directory.join("jars").join(name);
        if jar.is_file() {
            jars.push(jar);
        }
    }
    Ok(jars)
}

/// The game's own libraries (DataFixerUpper, fastutil, Guava, JOML...) as `horizon-prepare`
/// copied them, checked, into `.local/minecraft/<version>/libraries/client/`: game classes
/// extend and name them, so Fabric's class loader needs them beside the facade. Sorted.
pub fn game_libraries(root: &Path) -> Result<Vec<PathBuf>, String> {
    let lock = horizon_prepare::artifacts::Lock::read(root)?;
    let dir = lock.directory.join("libraries/client");
    let mut jars = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "jar") {
                jars.push(path);
            }
        }
    }
    if jars.is_empty() {
        return Err(format!(
            "no game libraries in {}: run horizon-prepare --prepare first",
            dir.display()
        ));
    }
    jars.sort();
    Ok(jars)
}

/// What [`build`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    /// Classes written to the facade.
    pub classes: usize,
    /// Method bodies replaced.
    pub stubbed: usize,
    /// Bodies whose stub first reports the call to the StubCounter (format 2).
    pub counted: usize,
    /// Class files left out: a later jar's copy of a class already written, `module-info`,
    /// multi-release versions.
    pub skipped: usize,
}

/// Writes the facade of `inputs` (the client jar first, then the server jar: the first copy
/// of a class wins) to `out`.
pub fn build(inputs: &[PathBuf], out: &Path) -> Result<Stats, String> {
    let mut stats = Stats::default();
    let mut seen = std::collections::HashSet::new();
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let partial = out.with_extension("jar.partial");
    let file =
        std::fs::File::create(&partial).map_err(|e| format!("{}: {e}", partial.display()))?;
    let mut writer = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    // The counter class rides inside the facade (see the module docs); without it in the
    // embedded bridge jar the stubs stay plain, so nothing references a missing class.
    let counter = counter_class();
    let counting = counter.is_some();
    if !counting {
        log::warn!(
            "Java mods: embedded bridge jar has no StubCounter: facade stubs will not be counted"
        );
    }
    for input in inputs {
        let file = std::fs::File::open(input).map_err(|e| format!("{}: {e}", input.display()))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", input.display()))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("{}: {e}", input.display()))?;
            let name = entry.name().to_string();
            if !name.ends_with(".class") {
                continue;
            }
            if name.starts_with("META-INF/") || name.ends_with("module-info.class") {
                stats.skipped += 1;
                continue;
            }
            if !seen.insert(name.clone()) {
                stats.skipped += 1;
                continue;
            }
            let mut bytes = Vec::with_capacity(entry.size() as usize);
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| format!("{name}: {e}"))?;
            let (stub, stubbed, counted) =
                stub_class_counted(&bytes, counting).map_err(|e| format!("{name}: {e}"))?;
            writer
                .start_file(name.as_str(), options)
                .map_err(|e| format!("{name}: {e}"))?;
            writer
                .write_all(&stub)
                .map_err(|e| format!("{name}: {e}"))?;
            stats.classes += 1;
            stats.stubbed += stubbed;
            stats.counted += counted;
        }
    }
    if let Some(bytes) = counter {
        if seen.insert(STUB_COUNTER_CLASS.to_string()) {
            writer
                .start_file(STUB_COUNTER_CLASS, options)
                .map_err(|e| format!("{STUB_COUNTER_CLASS}: {e}"))?;
            writer
                .write_all(&bytes)
                .map_err(|e| format!("{STUB_COUNTER_CLASS}: {e}"))?;
        }
    }
    writer
        .finish()
        .map_err(|e| format!("{}: {e}", partial.display()))?;
    std::fs::rename(&partial, out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(stats)
}

/// The counter the stubs report to, inside the facade jar.
const STUB_COUNTER_CLASS: &str = "dev/horizonlab/bridge/StubCounter.class";

/// `StubCounter.class` from the embedded bridge jar, when that jar carries it.
fn counter_class() -> Option<Vec<u8>> {
    let jar = crate::BRIDGE_JAR;
    if jar.is_empty() {
        return None;
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(jar)).ok()?;
    let mut entry = archive.by_name(STUB_COUNTER_CLASS).ok()?;
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Appends constant-pool entries for the counter calls. Existing entries are reused where
/// the tag makes that safe (Utf8, Class, NameAndType); the Methodref is always appended,
/// because the parsed pool does not distinguish field from method references.
struct PoolBuilder<'a> {
    bytes: Vec<u8>,
    next: u16,
    utf8_borrowed: &'a HashMap<&'a str, u16>,
    utf8_owned: HashMap<String, u16>,
    classes: HashMap<u16, u16>,
    nats: HashMap<(u16, u16), u16>,
    members: HashMap<(u16, u16), u16>,
}

impl<'a> PoolBuilder<'a> {
    fn new(pool: &'a Pool<'a>) -> Self {
        let mut classes = HashMap::new();
        let mut nats = HashMap::new();
        for (i, entry) in pool.entries.iter().enumerate() {
            match entry {
                Entry::Class(name) => {
                    classes.entry(*name).or_insert(i as u16);
                }
                Entry::NameAndType(name, descriptor) => {
                    nats.entry((*name, *descriptor)).or_insert(i as u16);
                }
                _ => {}
            }
        }
        Self {
            bytes: Vec::new(),
            next: pool.entries.len() as u16,
            utf8_borrowed: &pool.utf8,
            utf8_owned: HashMap::new(),
            classes,
            nats,
            members: HashMap::new(),
        }
    }

    fn utf8(&mut self, text: &str) -> u16 {
        if let Some(i) = self.utf8_owned.get(text) {
            return *i;
        }
        if let Some(i) = self.utf8_borrowed.get(text) {
            return *i;
        }
        let index = self.next;
        self.next += 1;
        let mut encoded: Vec<u8> = Vec::with_capacity(text.len());
        for unit in text.encode_utf16() {
            match unit {
                0x0001..=0x007f => encoded.push(unit as u8),
                _ => {
                    encoded.push(0xc0 | (unit >> 6) as u8);
                    encoded.push(0x80 | (unit & 0x3f) as u8);
                }
            }
        }
        self.bytes.push(1);
        self.bytes.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
        self.bytes.extend_from_slice(&encoded);
        self.utf8_owned.insert(text.to_string(), index);
        index
    }

    fn string(&mut self, text: &str) -> u16 {
        let name = self.utf8(text);
        let index = self.next;
        self.next += 1;
        self.bytes.push(8);
        self.bytes.extend_from_slice(&name.to_be_bytes());
        index
    }

    fn class(&mut self, internal_name: &str) -> u16 {
        let name = self.utf8(internal_name);
        if let Some(i) = self.classes.get(&name) {
            return *i;
        }
        let index = self.next;
        self.next += 1;
        self.bytes.push(7);
        self.bytes.extend_from_slice(&name.to_be_bytes());
        self.classes.insert(name, index);
        index
    }

    /// `(String constant, Methodref)` for `StubCounter.hit(id)`.
    fn counter_refs(&mut self, id: &str) -> (u16, u16) {
        let string = self.string(id);
        let owner = self.class("dev/horizonlab/bridge/StubCounter");
        let name = self.utf8("hit");
        let descriptor = self.utf8("(Ljava/lang/String;)V");
        let nat = match self.nats.get(&(name, descriptor)) {
            Some(i) => *i,
            None => {
                let index = self.next;
                self.next += 1;
                self.bytes.push(12);
                self.bytes.extend_from_slice(&name.to_be_bytes());
                self.bytes.extend_from_slice(&descriptor.to_be_bytes());
                self.nats.insert((name, descriptor), index);
                index
            }
        };
        let methodref = match self.members.get(&(owner, nat)) {
            Some(i) => *i,
            None => {
                let index = self.next;
                self.next += 1;
                self.bytes.push(10);
                self.bytes.extend_from_slice(&owner.to_be_bytes());
                self.bytes.extend_from_slice(&nat.to_be_bytes());
                self.members.insert((owner, nat), index);
                index
            }
        };
        (string, methodref)
    }

    /// A `Methodref` to `(owner, name, descriptor)`, reusing the pool's existing entries.
    fn method_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
        let owner = self.class(owner);
        let name = self.utf8(name);
        let descriptor = self.utf8(descriptor);
        let nat = match self.nats.get(&(name, descriptor)) {
            Some(i) => *i,
            None => {
                let index = self.next;
                self.next += 1;
                self.bytes.push(12);
                self.bytes.extend_from_slice(&name.to_be_bytes());
                self.bytes.extend_from_slice(&descriptor.to_be_bytes());
                self.nats.insert((name, descriptor), index);
                index
            }
        };
        match self.members.get(&(owner, nat)) {
            Some(i) => *i,
            None => {
                let index = self.next;
                self.next += 1;
                self.bytes.push(10);
                self.bytes.extend_from_slice(&owner.to_be_bytes());
                self.bytes.extend_from_slice(&nat.to_be_bytes());
                self.members.insert((owner, nat), index);
                index
            }
        }
    }
}

/// Fabric API's `fabric-registry-sync-v0` `BootstrapMixin` injects at
/// `INVOKE` of `Lnet/minecraft/server/Bootstrap;wrapStreams()V` inside
/// `Bootstrap.bootStrap()`. A straight-line stub has no such instruction, so
/// Mixin reports `(0/1) succeeded` and the real Fabric API cannot load on the
/// facade. Keep the zero-argument static call in the stub body: `wrapStreams`
/// is itself a stub (no side effects), while the instruction the mixin targets
/// exists again. This preserves the mixin rather than disabling it.
const BOOTSTRAP_INVOKE_ANCHOR: (&str, &str, &str, &str) = (
    "net/minecraft/server/Bootstrap",
    "bootStrap",
    "net/minecraft/server/Bootstrap",
    "wrapStreams()V",
);

/// The bytecode reporting one stub call: `ldc_w id; invokestatic StubCounter.hit`.
fn counter_call(code: &mut Vec<u8>, string: u16, methodref: u16) {
    code.push(0x13); // ldc_w
    code.extend_from_slice(&string.to_be_bytes());
    code.push(0xb8); // invokestatic
    code.extend_from_slice(&methodref.to_be_bytes());
}

/// One class file with its method bodies replaced. Returns the new class file and how many
/// bodies were replaced.
pub fn stub_class(bytes: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let (stub, stubbed, _) = stub_class_counted(bytes, false)?;
    Ok((stub, stubbed))
}

/// [`stub_class`] with the StubCounter call when `counting` and the pool has room.
fn stub_class_counted(bytes: &[u8], counting: bool) -> Result<(Vec<u8>, usize, usize), String> {
    let class = Class::parse(bytes)?;
    let code_name = class
        .pool
        .utf8_index("Code")
        .ok_or("no \"Code\" in the constant pool")
        .or_else(|e| if class.has_code() { Err(e) } else { Ok(0) })?;
    let this_name = class.pool.class_name(class.this_class).unwrap_or_default();
    // Every body costs its id's Utf8+String (two entries); the shared refs cost a handful.
    let coded: Vec<usize> = class
        .methods
        .iter()
        .enumerate()
        .filter(|(_, m)| m.attributes.iter().any(|a| a.name == "Code"))
        .map(|(i, _)| i)
        .collect();
    let counting = counting
        && (class.pool.entries.len() as u32 + 2 * coded.len() as u32 + 8) <= u16::MAX as u32;
    let mut builder = PoolBuilder::new(&class.pool);
    let mut refs: HashMap<usize, (u16, u16)> = HashMap::new();
    let mut anchors: HashMap<usize, u16> = HashMap::new();
    if this_name == BOOTSTRAP_INVOKE_ANCHOR.0 {
        for &i in &coded {
            let method = &class.methods[i];
            if class.pool.utf8(method.name) == Some(BOOTSTRAP_INVOKE_ANCHOR.1) {
                let (owner, name_and_desc) = (
                    BOOTSTRAP_INVOKE_ANCHOR.2,
                    BOOTSTRAP_INVOKE_ANCHOR.3,
                );
                let (name, descriptor) = name_and_desc.split_once('(').unwrap_or((name_and_desc, "()V"));
                anchors.insert(i, builder.method_ref(owner, name, descriptor));
            }
        }
    }
    if counting {
        for &i in &coded {
            let method = &class.methods[i];
            let name = class.pool.utf8(method.name).unwrap_or_default();
            let descriptor = class.pool.utf8(method.descriptor).unwrap_or_default();
            let id = format!("{this_name}.{name}{descriptor}");
            refs.insert(i, builder.counter_refs(&id));
        }
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    out.extend_from_slice(&bytes[..8]);
    put_u16(&mut out, builder.next);
    out.extend_from_slice(&bytes[10..class.pool_end]);
    out.extend_from_slice(&builder.bytes);
    put_u16(&mut out, class.access);
    put_u16(&mut out, class.this_class);
    put_u16(&mut out, class.super_class);
    put_u16(&mut out, class.interfaces.len() as u16);
    for &i in &class.interfaces {
        put_u16(&mut out, i);
    }
    put_u16(&mut out, class.fields.len() as u16);
    for field in &class.fields {
        out.extend_from_slice(field.raw);
    }
    let super_name = class.pool.class_name(class.super_class).unwrap_or_default();
    let mut stubbed = 0;
    let mut counted = 0;
    put_u16(&mut out, class.methods.len() as u16);
    for (index, method) in class.methods.iter().enumerate() {
        put_u16(&mut out, method.access);
        put_u16(&mut out, method.name);
        put_u16(&mut out, method.descriptor);
        put_u16(&mut out, method.attributes.len() as u16);
        for attribute in &method.attributes {
            if attribute.name == "Code" {
                let name = class.pool.utf8(method.name).unwrap_or_default();
                let descriptor = class.pool.utf8(method.descriptor).unwrap_or_default();
                let is_static = method.access & ACC_STATIC != 0;
                let counter = refs.get(&index).copied();
                let anchor = anchors.get(&index).copied();
                let body = if name == "<init>" {
                    let call = delegate_call(&class.pool, attribute.body, this_name, super_name)?;
                    constructor_stub(descriptor, call, counter)?
                } else {
                    method_stub(descriptor, is_static, counter, anchor)?
                };
                if counter.is_some() {
                    counted += 1;
                }
                put_u16(&mut out, code_name);
                put_u32(&mut out, body.len() as u32);
                out.extend_from_slice(&body);
                stubbed += 1;
            } else {
                out.extend_from_slice(attribute.raw);
            }
        }
    }
    out.extend_from_slice(&bytes[class.class_attributes..]);
    Ok((out, stubbed, counted))
}

const ACC_STATIC: u16 = 0x0008;

/// A method's parameter types and return type, as descriptor characters (`I`, `J`, `L`...).
fn signature(descriptor: &str) -> Result<(Vec<u8>, u8), String> {
    let bytes = descriptor.as_bytes();
    let bad = || format!("bad method descriptor {descriptor}");
    if bytes.first() != Some(&b'(') {
        return Err(bad());
    }
    let mut params = Vec::new();
    let mut i = 1;
    let read_type = |i: &mut usize| -> Result<u8, String> {
        let start = *i;
        while bytes.get(*i) == Some(&b'[') {
            *i += 1;
        }
        let kind = *bytes.get(*i).ok_or_else(bad)?;
        if kind == b'L' {
            while bytes.get(*i) != Some(&b';') {
                *i += 1;
                if *i >= bytes.len() {
                    return Err(bad());
                }
            }
        }
        *i += 1;
        Ok(if *i - start > 1 && bytes[start] == b'[' {
            b'['
        } else {
            kind
        })
    };
    while bytes.get(i) != Some(&b')') {
        if i >= bytes.len() {
            return Err(bad());
        }
        params.push(read_type(&mut i)?);
    }
    i += 1;
    let ret = read_type(&mut i)?;
    Ok((params, ret))
}

fn slots(kind: u8) -> u16 {
    match kind {
        b'J' | b'D' => 2,
        _ => 1,
    }
}

/// The opcode that pushes `kind`'s default value.
fn default_push(kind: u8) -> u8 {
    match kind {
        b'J' => 0x09,        // lconst_0
        b'F' => 0x0b,        // fconst_0
        b'D' => 0x0e,        // dconst_0
        b'L' | b'[' => 0x01, // aconst_null
        _ => 0x03,           // iconst_0
    }
}

fn return_op(kind: u8) -> u8 {
    match kind {
        b'V' => 0xb1,
        b'J' => 0xad,
        b'F' => 0xae,
        b'D' => 0xaf,
        b'L' | b'[' => 0xb0,
        _ => 0xac,
    }
}

/// A Code attribute's body: max stack, max locals, the code, no handlers, no attributes.
fn code_body(max_stack: u16, max_locals: u16, code: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(12 + code.len());
    put_u16(&mut body, max_stack);
    put_u16(&mut body, max_locals);
    put_u32(&mut body, code.len() as u32);
    body.extend_from_slice(code);
    put_u16(&mut body, 0);
    put_u16(&mut body, 0);
    body
}

fn locals(params: &[u8], is_static: bool) -> u16 {
    params.iter().map(|&p| slots(p)).sum::<u16>() + u16::from(!is_static)
}

fn method_stub(
    descriptor: &str,
    is_static: bool,
    counter: Option<(u16, u16)>,
    anchor: Option<u16>,
) -> Result<Vec<u8>, String> {
    let (params, ret) = signature(descriptor)?;
    let mut code = Vec::new();
    if let Some((string, methodref)) = counter {
        counter_call(&mut code, string, methodref);
    }
    if let Some(methodref) = anchor {
        code.push(0xb8); // invokestatic
        code.extend_from_slice(&methodref.to_be_bytes());
    }
    if ret != b'V' {
        code.push(default_push(ret));
    }
    code.push(return_op(ret));
    Ok(code_body(
        slots(ret).max(1),
        locals(&params, is_static),
        &code,
    ))
}

/// The constructor call a constructor makes on its own object: the methodref's index and
/// its descriptor.
struct Delegate {
    methodref: u16,
    descriptor: String,
}

fn constructor_stub(
    descriptor: &str,
    call: Delegate,
    counter: Option<(u16, u16)>,
) -> Result<Vec<u8>, String> {
    let (params, _) = signature(descriptor)?;
    let (args, _) = signature(&call.descriptor)?;
    let mut code = vec![0x2a]; // aload_0
    for &arg in &args {
        code.push(default_push(arg));
    }
    code.push(0xb7); // invokespecial
    code.extend_from_slice(&call.methodref.to_be_bytes());
    // Only after the delegate call: `this` is initialized from here on.
    if let Some((string, methodref)) = counter {
        counter_call(&mut code, string, methodref);
    }
    code.push(0xb1); // return
    let max_stack = (1 + args.iter().map(|&a| slots(a)).sum::<u16>()).max(1);
    Ok(code_body(max_stack, locals(&params, false), &code))
}

/// Finds the `super(...)` or `this(...)` call in a constructor's code: the first
/// `invokespecial <init>` that doesn't initialize an object a `new` made first.
fn delegate_call(
    pool: &Pool,
    code_attr: &[u8],
    this: &str,
    superclass: &str,
) -> Result<Delegate, String> {
    let code_len = read_u32(code_attr, 4)? as usize;
    let code = code_attr
        .get(8..8 + code_len)
        .ok_or("Code attribute shorter than its code")?;
    let mut pending: Vec<&str> = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        let op = code[pc];
        match op {
            0xbb => {
                // new
                let index = read_u16(code, pc + 1)?;
                pending.push(pool.class_name(index).unwrap_or_default());
            }
            0xb7 => {
                // invokespecial
                let index = read_u16(code, pc + 1)?;
                if let Some((owner, "<init>", descriptor)) = pool.member(index) {
                    if let Some(at) = pending.iter().rposition(|p| *p == owner) {
                        pending.remove(at);
                    } else if owner == this || owner == superclass {
                        return Ok(Delegate {
                            methodref: index,
                            descriptor: descriptor.to_string(),
                        });
                    }
                }
            }
            _ => {}
        }
        pc += instruction_length(code, pc)?;
    }
    Err(format!(
        "a constructor of {this} calls no super or this constructor"
    ))
}

/// The length of the instruction at `pc`, operands included.
fn instruction_length(code: &[u8], pc: usize) -> Result<usize, String> {
    let op = code[pc];
    Ok(match op {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11
        | 0x13
        | 0x14
        | 0x84
        | 0x99..=0xa8
        | 0xb2..=0xb8
        | 0xbb
        | 0xbd
        | 0xc0
        | 0xc1
        | 0xc6
        | 0xc7 => 3,
        0xc5 => 4,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xaa | 0xab => {
            let base = pc + 1;
            let padded = base + (4 - base % 4) % 4;
            if op == 0xaa {
                let low = read_u32(code, padded + 4)? as i32;
                let high = read_u32(code, padded + 8)? as i32;
                let count = (high - low + 1).max(0) as usize;
                padded + 12 + count * 4 - pc
            } else {
                let pairs = read_u32(code, padded + 4)? as usize;
                padded + 8 + pairs * 8 - pc
            }
        }
        0xc4 => {
            if code.get(pc + 1) == Some(&0x84) {
                6
            } else {
                4
            }
        }
        _ => 1,
    })
}

// ---- class file reading --------------------------------------------------------------

struct Class<'a> {
    pool: Pool<'a>,
    /// Where the constant pool ends (the access flags start).
    pool_end: usize,
    access: u16,
    this_class: u16,
    super_class: u16,
    interfaces: Vec<u16>,
    fields: Vec<Member<'a>>,
    methods: Vec<Member<'a>>,
    /// Where the class's attributes (their count first) start.
    class_attributes: usize,
}

struct Member<'a> {
    access: u16,
    name: u16,
    descriptor: u16,
    attributes: Vec<Attribute<'a>>,
    /// The whole member, for copying it unchanged.
    raw: &'a [u8],
}

struct Attribute<'a> {
    name: &'a str,
    /// Its body, after the name and length.
    body: &'a [u8],
    /// The whole attribute, header included.
    raw: &'a [u8],
}

impl Class<'_> {
    fn has_code(&self) -> bool {
        self.methods
            .iter()
            .any(|m| m.attributes.iter().any(|a| a.name == "Code"))
    }
}

#[derive(Clone, Copy)]
enum Entry<'a> {
    Utf8(&'a str),
    Class(u16),
    Member(u16, u16),
    NameAndType(u16, u16),
    Other,
}

struct Pool<'a> {
    entries: Vec<Entry<'a>>,
    utf8: HashMap<&'a str, u16>,
}

impl<'a> Pool<'a> {
    fn utf8(&self, index: u16) -> Option<&'a str> {
        match self.entries.get(index as usize)? {
            Entry::Utf8(s) => Some(s),
            _ => None,
        }
    }
    fn utf8_index(&self, text: &str) -> Option<u16> {
        self.utf8.get(text).copied()
    }
    fn class_name(&self, index: u16) -> Option<&'a str> {
        match self.entries.get(index as usize)? {
            Entry::Class(name) => self.utf8(*name),
            _ => None,
        }
    }
    /// A field or method reference: owner, name, descriptor.
    fn member(&self, index: u16) -> Option<(&'a str, &'a str, &'a str)> {
        let Entry::Member(class, nat) = *self.entries.get(index as usize)? else {
            return None;
        };
        let Entry::NameAndType(name, descriptor) = *self.entries.get(nat as usize)? else {
            return None;
        };
        Some((
            self.class_name(class)?,
            self.utf8(name)?,
            self.utf8(descriptor)?,
        ))
    }
}

impl<'a> Class<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        if read_u32(bytes, 0)? != 0xCAFE_BABE {
            return Err("not a class file".into());
        }
        let count = read_u16(bytes, 8)? as usize;
        let mut entries = vec![Entry::Other; count.max(1)];
        let mut utf8 = HashMap::new();
        let mut at = 10;
        let mut i = 1;
        while i < count {
            let tag = *bytes.get(at).ok_or("constant pool cut short")?;
            at += 1;
            let (entry, len, wide) = match tag {
                1 => {
                    let len = read_u16(bytes, at)? as usize;
                    let raw = bytes
                        .get(at + 2..at + 2 + len)
                        .ok_or("constant pool cut short")?;
                    // Modified UTF-8: names and descriptors are plain UTF-8 in practice; others
                    // (string constants with NUL or surrogates) are never looked up by name.
                    let entry = std::str::from_utf8(raw)
                        .map(Entry::Utf8)
                        .unwrap_or(Entry::Other);
                    if let Entry::Utf8(s) = entry {
                        utf8.entry(s).or_insert(i as u16);
                    }
                    (entry, 2 + len, false)
                }
                3 | 4 => (Entry::Other, 4, false),
                5 | 6 => (Entry::Other, 8, true),
                7 => (Entry::Class(read_u16(bytes, at)?), 2, false),
                8 | 16 | 19 | 20 => (Entry::Other, 2, false),
                9..=11 => (
                    Entry::Member(read_u16(bytes, at)?, read_u16(bytes, at + 2)?),
                    4,
                    false,
                ),
                12 => (
                    Entry::NameAndType(read_u16(bytes, at)?, read_u16(bytes, at + 2)?),
                    4,
                    false,
                ),
                15 => (Entry::Other, 3, false),
                17 | 18 => (Entry::Other, 4, false),
                other => return Err(format!("unknown constant pool tag {other}")),
            };
            entries[i] = entry;
            at += len;
            i += if wide { 2 } else { 1 };
        }
        let pool = Pool { entries, utf8 };
        let pool_end = at;
        let access = read_u16(bytes, at)?;
        let this_class = read_u16(bytes, at + 2)?;
        let super_class = read_u16(bytes, at + 4)?;
        let interface_count = read_u16(bytes, at + 6)? as usize;
        at += 8;
        let mut interfaces = Vec::with_capacity(interface_count);
        for _ in 0..interface_count {
            interfaces.push(read_u16(bytes, at)?);
            at += 2;
        }
        let (fields, next) = members(bytes, at, &pool)?;
        let (methods, next) = members(bytes, next, &pool)?;
        Ok(Class {
            pool,
            pool_end,
            access,
            this_class,
            super_class,
            interfaces,
            fields,
            methods,
            class_attributes: next,
        })
    }
}

fn members<'a>(
    bytes: &'a [u8],
    mut at: usize,
    pool: &Pool<'a>,
) -> Result<(Vec<Member<'a>>, usize), String> {
    let count = read_u16(bytes, at)? as usize;
    at += 2;
    let mut members = Vec::with_capacity(count);
    for _ in 0..count {
        let start = at;
        let access = read_u16(bytes, at)?;
        let name = read_u16(bytes, at + 2)?;
        let descriptor = read_u16(bytes, at + 4)?;
        let attribute_count = read_u16(bytes, at + 6)? as usize;
        at += 8;
        let mut attributes = Vec::with_capacity(attribute_count);
        for _ in 0..attribute_count {
            let attr_start = at;
            let attr_name = pool.utf8(read_u16(bytes, at)?).unwrap_or("");
            let len = read_u32(bytes, at + 2)? as usize;
            let body = bytes
                .get(at + 6..at + 6 + len)
                .ok_or("attribute cut short")?;
            at += 6 + len;
            attributes.push(Attribute {
                name: attr_name,
                body,
                raw: &bytes[attr_start..at],
            });
        }
        members.push(Member {
            access,
            name,
            descriptor,
            attributes,
            raw: &bytes[start..at],
        });
    }
    Ok((members, at))
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| "class file cut short".to_string())
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "class file cut short".to_string())
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors() {
        assert_eq!(signature("()V").unwrap(), (vec![], b'V'));
        assert_eq!(
            signature("(IJ[Ljava/lang/String;Lfoo/Bar;[[D)Lbaz/Q;").unwrap(),
            (b"IJ[L[".to_vec(), b'L')
        );
        assert!(signature("(I").is_err());
        assert_eq!(locals(b"IJD", false), 6);
    }

    #[test]
    fn switch_lengths() {
        // tableswitch at pc 1: 2 bytes padding, default, low 0, high 1, two offsets.
        let mut code = vec![0x00, 0xaa, 0, 0];
        code.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(instruction_length(&code, 1).unwrap(), 3 + 20);
        assert_eq!(instruction_length(&[0xc4, 0x84, 0, 1, 0, 1], 0).unwrap(), 6);
        assert_eq!(instruction_length(&[0xc4, 0x15, 0, 1], 0).unwrap(), 4);
    }

    /// A minimal class with one static void method whose body is just `return`.
    fn tiny_class(this: &str, method: &str) -> Vec<u8> {
        fn push_utf8(pool: &mut Vec<u8>, count: &mut u16, text: &str) -> u16 {
            let index = *count;
            *count += 1;
            pool.push(1);
            pool.extend_from_slice(&(text.len() as u16).to_be_bytes());
            pool.extend_from_slice(text.as_bytes());
            index
        }
        fn push_class(pool: &mut Vec<u8>, count: &mut u16, name_index: u16) -> u16 {
            let index = *count;
            *count += 1;
            pool.push(7);
            pool.extend_from_slice(&name_index.to_be_bytes());
            index
        }
        let mut pool: Vec<u8> = Vec::new();
        let mut count = 1u16;
        let code_name = push_utf8(&mut pool, &mut count, "Code");
        let this_index = push_utf8(&mut pool, &mut count, this);
        let class_index = push_class(&mut pool, &mut count, this_index);
        let object = push_utf8(&mut pool, &mut count, "java/lang/Object");
        let object_class = push_class(&mut pool, &mut count, object);
        let name_index = push_utf8(&mut pool, &mut count, method);
        let desc_index = push_utf8(&mut pool, &mut count, "()V");
        let mut out = Vec::new();
        out.extend_from_slice(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 0]);
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&pool);
        out.extend_from_slice(&[0x00, 0x21]); // public super
        out.extend_from_slice(&class_index.to_be_bytes());
        out.extend_from_slice(&object_class.to_be_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]); // no interfaces, no fields
        out.extend_from_slice(&[0, 1]); // one method
        out.extend_from_slice(&[0x00, 0x09]); // public static
        out.extend_from_slice(&name_index.to_be_bytes());
        out.extend_from_slice(&desc_index.to_be_bytes());
        out.extend_from_slice(&[0, 1]); // one attribute
        out.extend_from_slice(&code_name.to_be_bytes());
        let body = [0u8, 1, 0, 1, 0, 0, 0, 1, 0xb1, 0, 0, 0, 0];
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
        out.extend_from_slice(&[0, 0]); // no class attributes
        out
    }

    #[test]
    fn bootstrap_stub_keeps_the_wrap_streams_invoke_for_fabric_api_mixin() {
        let bytes = tiny_class("net/minecraft/server/Bootstrap", "bootStrap");
        let (stub, stubbed, counted) = stub_class_counted(&bytes, true).unwrap();
        assert_eq!((stubbed, counted), (1, 1));
        let class = Class::parse(&stub).unwrap();
        let method = class.methods.iter().find(|m| class.pool.utf8(m.name) == Some("bootStrap")).unwrap();
        let code = method.attributes.iter().find(|a| a.name == "Code").unwrap().body;
        let max_stack = u16::from_be_bytes([code[2], code[3]]);
        let code_len = u32::from_be_bytes([code[4], code[5], code[6], code[7]]) as usize;
        let instructions = &code[8..8 + code_len];
        // ldc_w StubCounter id; invokestatic StubCounter.hit; invokestatic Bootstrap.wrapStreams; return
        assert_eq!(instructions[0], 0x13);
        assert_eq!(instructions[3], 0xb8);
        assert_eq!(instructions[6], 0xb8);
        let ref_index = u16::from_be_bytes([instructions[7], instructions[8]]);
        assert_eq!(class.pool.member(ref_index), Some(("net/minecraft/server/Bootstrap", "wrapStreams", "()V")));
        assert_eq!(instructions[9], 0xb1);
        assert!(max_stack >= 1);
    }

    #[test]
    fn other_classes_have_no_extra_invoke_anchor() {
        let bytes = tiny_class("net/minecraft/SharedConstants", "tryDetectVersion");
        let (stub, _, _) = stub_class_counted(&bytes, true).unwrap();
        let class = Class::parse(&stub).unwrap();
        let method = &class.methods[0];
        let code = method.attributes.iter().find(|a| a.name == "Code").unwrap().body;
        let code_len = u32::from_be_bytes([code[4], code[5], code[6], code[7]]) as usize;
        let instructions = &code[8..8 + code_len];
        assert_eq!(instructions[0], 0x13);
        assert_eq!(instructions[3], 0xb8);
        assert_eq!(instructions[6], 0xb1);
    }
}
