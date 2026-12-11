//! Parser for the deterministic browser runtime asset pack.

use std::collections::HashMap;
use std::fmt;

const MAGIC: &[u8; 4] = b"ORPK";
const VERSION: u16 = 3;
const HEADER_LEN: usize = 12;
const ENTRY_HEADER_LEN: usize = 7;
// The briefing DLLs' frames and the advisor's clip records bring a full
// pack to about 15,000 entries; the limit only refuses absurd headers.
const MAX_ENTRIES: usize = 32_768;
const MAX_KEY_LEN: usize = 512;

const KIND_GAME_DATA: u8 = 0;
const KIND_BITMAP: u8 = 1;
const KIND_AUDIO: u8 = 2;
const KIND_ADVISOR_FRAME: u8 = 3;
const KIND_TACTICAL_MESH: u8 = 4;
const KIND_TACTICAL_TEXTURE: u8 = 5;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RuntimePack {
    pub game_files: HashMap<String, Vec<u8>>,
    pub bitmaps: HashMap<String, Vec<u8>>,
    pub audio_files: HashMap<String, Vec<u8>>,
    pub advisor_frames: HashMap<String, Vec<u8>>,
    pub tactical_meshes: HashMap<String, Vec<u8>>,
    pub tactical_textures: HashMap<String, Vec<u8>>,
}

/// Remove one slash-delimited namespace from a runtime-pack map.
///
/// Returned keys have the namespace removed. This keeps presentation assets
/// out of the basename-oriented game-data cache while preserving their
/// original filenames for the renderer.
pub(crate) fn take_namespace(
    entries: &mut HashMap<String, Vec<u8>>,
    namespace: &str,
) -> HashMap<String, Vec<u8>> {
    let keys: Vec<String> = entries
        .keys()
        .filter(|key| key.starts_with(namespace))
        .cloned()
        .collect();
    let mut selected = HashMap::with_capacity(keys.len());
    for key in keys {
        let Some(value) = entries.remove(&key) else {
            continue;
        };
        selected.insert(key[namespace.len()..].to_owned(), value);
    }
    selected
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    Truncated(&'static str),
    InvalidMagic,
    UnsupportedVersion(u16),
    UnsupportedFlags(u16),
    TooManyEntries(u32),
    EmptyKey,
    KeyTooLong(u16),
    InvalidUtf8,
    UnknownKind(u8),
    DuplicateKey(String),
    TrailingBytes(usize),
}

impl fmt::Display for PackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated(section) => write!(formatter, "truncated {section}"),
            Self::InvalidMagic => formatter.write_str("invalid runtime-pack magic"),
            Self::UnsupportedVersion(version) => {
                write!(formatter, "unsupported runtime-pack version {version}")
            }
            Self::UnsupportedFlags(flags) => {
                write!(formatter, "unsupported runtime-pack flags {flags:#06x}")
            }
            Self::TooManyEntries(count) => {
                write!(formatter, "runtime pack declares too many entries: {count}")
            }
            Self::EmptyKey => formatter.write_str("runtime-pack entry has an empty key"),
            Self::KeyTooLong(length) => {
                write!(formatter, "runtime-pack key is too long: {length} bytes")
            }
            Self::InvalidUtf8 => formatter.write_str("runtime-pack key is not valid UTF-8"),
            Self::UnknownKind(kind) => write!(formatter, "unknown runtime-pack entry kind {kind}"),
            Self::DuplicateKey(key) => write!(formatter, "duplicate runtime-pack key {key}"),
            Self::TrailingBytes(count) => {
                write!(formatter, "runtime pack contains {count} trailing bytes")
            }
        }
    }
}

#[cfg(test)]
fn parse_runtime_pack(bytes: &[u8]) -> Result<RuntimePack, PackError> {
    parse_owned_runtime_pack(bytes.to_vec())
}

/// The unused tail of the pack that is handed back to the allocator at
/// once. Shrinking after every small entry keeps about half the pack alive
/// under the wasm32 dlmalloc (1.5x the pack at the peak, measured with a
/// 100 MiB pack of 8 KiB entries); a few MiB at a time keeps it at 1.05x.
const SHRINK_SLACK: usize = 4 << 20;

/// [`parse_runtime_pack`] on a pack the caller hands over. Each entry's
/// bytes are copied out from the last entry back, and the pack is cut
/// behind the copies, so the allocator can reuse what it no longer needs.
/// port: a WebAssembly memory never shrinks, so copying every entry before
/// freeing the pack left the browser build at twice the pack's size for good.
pub fn parse_owned_runtime_pack(mut bytes: Vec<u8>) -> Result<RuntimePack, PackError> {
    let index = index_runtime_pack(&bytes)?;
    let mut pack = RuntimePack {
        game_files: HashMap::new(),
        bitmaps: HashMap::new(),
        audio_files: HashMap::new(),
        advisor_frames: HashMap::new(),
        tactical_meshes: HashMap::new(),
        tactical_textures: HashMap::new(),
    };
    for entry in index.into_iter().rev() {
        let data = bytes[entry.start..entry.start + entry.len].to_vec();
        bytes.truncate(entry.start);
        if bytes.capacity() - bytes.len() >= SHRINK_SLACK {
            bytes.shrink_to_fit();
        }
        let destination = match entry.kind {
            KIND_GAME_DATA => &mut pack.game_files,
            KIND_BITMAP => &mut pack.bitmaps,
            KIND_AUDIO => &mut pack.audio_files,
            KIND_ADVISOR_FRAME => &mut pack.advisor_frames,
            KIND_TACTICAL_MESH => &mut pack.tactical_meshes,
            _ => &mut pack.tactical_textures,
        };
        destination.insert(entry.key, data);
    }
    Ok(pack)
}

/// One validated pack entry: its kind, key and the place of its bytes.
struct IndexedEntry {
    kind: u8,
    key: String,
    start: usize,
    len: usize,
}

/// The server's answer for `data/runtime.orpk`: the pack, or why there is
/// none. A static host that serves its page for every missing path (an app
/// shell, such as Cloudflare Pages without a `404.html`) answers with HTML
/// and status 200, which is no pack, so the game goes on to the player's
/// own files instead of failing on it.
///
/// port: not part of the original (release review W1, 2026-12-05).
pub fn server_answer(answer: Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    match answer {
        Ok(bytes) if bytes.starts_with(MAGIC) => Ok(bytes),
        Ok(bytes) => Err(format!(
            "the server answered {} bytes that are not a runtime pack",
            bytes.len()
        )),
        Err(error) => Err(error),
    }
}

/// Validate the whole pack and list its entries in file order.
fn index_runtime_pack(bytes: &[u8]) -> Result<Vec<IndexedEntry>, PackError> {
    if bytes.len() < HEADER_LEN {
        return Err(PackError::Truncated("header"));
    }
    if &bytes[..4] != MAGIC {
        return Err(PackError::InvalidMagic);
    }

    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != VERSION {
        return Err(PackError::UnsupportedVersion(version));
    }
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags != 0 {
        return Err(PackError::UnsupportedFlags(flags));
    }
    let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if count as usize > MAX_ENTRIES {
        return Err(PackError::TooManyEntries(count));
    }

    let mut cursor = HEADER_LEN;
    let mut entries = Vec::with_capacity(count as usize);
    let mut seen: [std::collections::HashSet<String>; 6] = Default::default();
    for _ in 0..count {
        let entry_header = take(bytes, &mut cursor, ENTRY_HEADER_LEN, "entry header")?;
        let kind = entry_header[0];
        let key_len = u16::from_le_bytes([entry_header[1], entry_header[2]]);
        let data_len = u32::from_le_bytes([
            entry_header[3],
            entry_header[4],
            entry_header[5],
            entry_header[6],
        ]) as usize;

        if key_len == 0 {
            return Err(PackError::EmptyKey);
        }
        if key_len as usize > MAX_KEY_LEN {
            return Err(PackError::KeyTooLong(key_len));
        }
        let key_bytes = take(bytes, &mut cursor, key_len as usize, "entry key")?;
        let key = std::str::from_utf8(key_bytes)
            .map_err(|_| PackError::InvalidUtf8)?
            .to_owned();
        let start = cursor;
        take(bytes, &mut cursor, data_len, "entry data")?;

        if kind > KIND_TACTICAL_TEXTURE {
            return Err(PackError::UnknownKind(kind));
        }
        if !seen[kind as usize].insert(key.clone()) {
            return Err(PackError::DuplicateKey(key));
        }
        entries.push(IndexedEntry {
            kind,
            key,
            start,
            len: data_len,
        });
    }

    if cursor != bytes.len() {
        return Err(PackError::TrailingBytes(bytes.len() - cursor));
    }
    Ok(entries)
}

fn take<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    length: usize,
    section: &'static str,
) -> Result<&'a [u8], PackError> {
    let end = cursor
        .checked_add(length)
        .ok_or(PackError::Truncated(section))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or(PackError::Truncated(section))?;
    *cursor = end;
    Ok(slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(
        clippy::cast_possible_truncation,
        reason = "The test pack contains small literal entries that fit its fixed-width header."
    )]
    fn pack(entries: &[(u8, &str, &[u8])]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (kind, key, data) in entries {
            bytes.push(*kind);
            bytes.extend_from_slice(&(key.len() as u16).to_le_bytes());
            bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(key.as_bytes());
            bytes.extend_from_slice(data);
        }
        bytes
    }

    #[test]
    fn parses_game_data_bitmap_audio_and_advisor_entries() {
        let bytes = pack(&[
            (KIND_GAME_DATA, "SYSTEMSD.DAT", b"systems"),
            (KIND_GAME_DATA, "textstra.json", b"{}"),
            (KIND_BITMAP, "strategy-dll/900", b"bitmap"),
            (KIND_AUDIO, "music/main_theme.wav", b"wave"),
            (KIND_ADVISOR_FRAME, "alsprite-dll/2002", b"sparse"),
            (KIND_TACTICAL_MESH, "2560/1033", b"mesh"),
            (KIND_TACTICAL_TEXTURE, "SDESTI52.BMP/1033", b"texture"),
        ]);

        let parsed = parse_runtime_pack(&bytes).unwrap();
        assert_eq!(parsed.game_files["SYSTEMSD.DAT"], b"systems");
        assert_eq!(parsed.game_files["textstra.json"], b"{}");
        assert_eq!(parsed.bitmaps["strategy-dll/900"], b"bitmap");
        assert_eq!(parsed.audio_files["music/main_theme.wav"], b"wave");
        assert_eq!(parsed.advisor_frames["alsprite-dll/2002"], b"sparse");
        assert_eq!(parsed.tactical_meshes["2560/1033"], b"mesh");
        assert_eq!(parsed.tactical_textures["SDESTI52.BMP/1033"], b"texture");
    }

    #[test]
    fn a_pack_of_the_briefings_size_parses_and_an_absurd_count_is_refused() {
        let keys: Vec<String> = (0..15_100).map(|id| format!("albrief-dll/{id}")).collect();
        let entries: Vec<(u8, &str, &[u8])> = keys
            .iter()
            .map(|key| (KIND_ADVISOR_FRAME, key.as_str(), b"f".as_slice()))
            .collect();
        assert_eq!(
            parse_runtime_pack(&pack(&entries))
                .unwrap()
                .advisor_frames
                .len(),
            15_100
        );

        let mut absurd = pack(&[]);
        absurd[8..12].copy_from_slice(&(MAX_ENTRIES as u32 + 1).to_le_bytes());
        assert_eq!(
            parse_runtime_pack(&absurd),
            Err(PackError::TooManyEntries(MAX_ENTRIES as u32 + 1))
        );
    }

    #[test]
    fn entries_larger_than_the_shrink_slack_keep_their_own_bytes() {
        // Three entries past SHRINK_SLACK each, so the pack is cut and
        // shrunk between copies, and a small one before them.
        let big = |fill: u8| vec![fill; SHRINK_SLACK + 3];
        let (one, two, three) = (big(1), big(2), big(3));
        let bytes = pack(&[
            (KIND_GAME_DATA, "SYSTEMSD.DAT", b"systems"),
            (KIND_AUDIO, "music/a.wav", &one),
            (KIND_BITMAP, "common-dll/1", &two),
            (KIND_AUDIO, "music/b.wav", &three),
        ]);

        let parsed = parse_owned_runtime_pack(bytes).unwrap();

        assert_eq!(parsed.game_files["SYSTEMSD.DAT"], b"systems");
        assert_eq!(parsed.audio_files["music/a.wav"], one);
        assert_eq!(parsed.bitmaps["common-dll/1"], two);
        assert_eq!(parsed.audio_files["music/b.wav"], three);
        assert_eq!(parsed.audio_files.len(), 2);
    }

    #[test]
    fn the_entry_and_key_limits_are_inclusive_and_trailing_bytes_are_counted() {
        let keys: Vec<String> = (0..MAX_ENTRIES).map(|id| id.to_string()).collect();
        let entries: Vec<(u8, &str, &[u8])> = keys
            .iter()
            .map(|key| (KIND_BITMAP, key.as_str(), b"".as_slice()))
            .collect();
        assert_eq!(
            parse_runtime_pack(&pack(&entries)).unwrap().bitmaps.len(),
            MAX_ENTRIES
        );

        let longest = "k".repeat(MAX_KEY_LEN);
        assert!(parse_runtime_pack(&pack(&[(KIND_GAME_DATA, &longest, b"x")])).is_ok());
        let too_long = "k".repeat(MAX_KEY_LEN + 1);
        assert_eq!(
            parse_runtime_pack(&pack(&[(KIND_GAME_DATA, &too_long, b"x")])),
            Err(PackError::KeyTooLong(
                u16::try_from(MAX_KEY_LEN + 1).unwrap()
            ))
        );

        let mut trailing = pack(&[(KIND_GAME_DATA, "SYSTEMSD.DAT", b"systems")]);
        trailing.extend_from_slice(&[0, 0]);
        assert_eq!(
            parse_runtime_pack(&trailing),
            Err(PackError::TrailingBytes(2))
        );
    }

    #[test]
    fn a_key_may_repeat_across_kinds_but_not_within_one() {
        let across = pack(&[
            (KIND_BITMAP, "shared", b"bitmap"),
            (KIND_AUDIO, "shared", b"audio"),
        ]);
        let parsed = parse_runtime_pack(&across).unwrap();
        assert_eq!(parsed.bitmaps["shared"], b"bitmap");
        assert_eq!(parsed.audio_files["shared"], b"audio");

        let within = pack(&[
            (KIND_TACTICAL_TEXTURE, "T.BMP/1033", b"one"),
            (KIND_TACTICAL_TEXTURE, "T.BMP/1033", b"two"),
        ]);
        assert_eq!(
            parse_runtime_pack(&within),
            Err(PackError::DuplicateKey("T.BMP/1033".to_string()))
        );
    }

    #[test]
    fn a_page_served_in_place_of_the_pack_counts_as_no_pack() {
        let page = b"<!DOCTYPE html><html>...</html>".to_vec();
        assert!(server_answer(Ok(page)).is_err());
        assert!(server_answer(Err("404".to_string())).is_err());
        assert!(server_answer(Ok(Vec::new())).is_err());
        // A real pack, even a broken one, is still the server's pack: its
        // fault is reported, not skipped.
        assert_eq!(server_answer(Ok(b"ORPK".to_vec())), Ok(b"ORPK".to_vec()));
    }

    #[test]
    fn rejects_corrupt_or_ambiguous_packs() {
        assert_eq!(
            parse_runtime_pack(b"ORPK"),
            Err(PackError::Truncated("header"))
        );

        let mut bad_magic = pack(&[]);
        bad_magic[0] = b'X';
        assert_eq!(parse_runtime_pack(&bad_magic), Err(PackError::InvalidMagic));

        let duplicate = pack(&[
            (KIND_GAME_DATA, "SYSTEMSD.DAT", b"one"),
            (KIND_GAME_DATA, "SYSTEMSD.DAT", b"two"),
        ]);
        assert_eq!(
            parse_runtime_pack(&duplicate),
            Err(PackError::DuplicateKey("SYSTEMSD.DAT".to_string()))
        );

        let mut trailing = pack(&[]);
        trailing.push(0);
        assert_eq!(
            parse_runtime_pack(&trailing),
            Err(PackError::TrailingBytes(1))
        );
    }

    #[test]
    fn rejects_unknown_entry_kinds_and_truncation() {
        let unknown = pack(&[(9, "mystery", b"bytes")]);
        assert_eq!(parse_runtime_pack(&unknown), Err(PackError::UnknownKind(9)));

        let mut truncated = pack(&[(KIND_BITMAP, "common-dll/20001", b"bitmap")]);
        truncated.pop();
        assert_eq!(
            parse_runtime_pack(&truncated),
            Err(PackError::Truncated("entry data"))
        );
    }

    #[test]
    fn namespaced_assets_are_partitioned_without_losing_identity() {
        let mut entries = HashMap::from([
            ("SYSTEMSD.DAT".to_string(), b"systems".to_vec()),
            ("encyclopedia/assets/EDATA.042".to_string(), b"art".to_vec()),
            (
                "encyclopedia/assets/EDATA.001".to_string(),
                b"other".to_vec(),
            ),
        ]);

        let artwork = take_namespace(&mut entries, "encyclopedia/assets/");

        assert_eq!(
            entries,
            HashMap::from([("SYSTEMSD.DAT".to_string(), b"systems".to_vec())])
        );
        assert_eq!(artwork.get("EDATA.042"), Some(&b"art".to_vec()));
        assert_eq!(artwork.get("EDATA.001"), Some(&b"other".to_vec()));
    }
}
