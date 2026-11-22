use crate::document::Rgba;
use crate::util::hash::fnv1a;

/// Enclosure colours drawn from the reference gallery and the system palette.
const ENCLOSURES: [Rgba; 10] = [
    Rgba::hex(0x475AFA),
    Rgba::hex(0x0A84FF),
    Rgba::hex(0x30B0C7),
    Rgba::hex(0x34C759),
    Rgba::hex(0xFFB340),
    Rgba::hex(0xFF8A00),
    Rgba::hex(0xFF453A),
    Rgba::hex(0xFF375F),
    Rgba::hex(0xBF5AF2),
    Rgba::hex(0x3A3A40),
];

/// The same name always gets the same colour, so a batch build is reproducible.
pub(super) fn pick(name: &str) -> Rgba {
    let index = fnv1a(name.as_bytes()) % ENCLOSURES.len() as u64;
    ENCLOSURES[index as usize]
}
