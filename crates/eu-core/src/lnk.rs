//! Pure-Rust Windows Shell Link (.lnk / MS-SHLLINK) target path extractor.
//! Used by ShortcutJunkScanner to inspect Desktop & Start Menu shortcuts without COM.

use std::fs;
use std::path::Path;

const LNK_HEADER_SIZE: usize = 0x4C;
const LNK_SIGNATURE: [u8; 4] = [0x4C, 0x00, 0x00, 0x00];

const HAS_LINK_TARGET_ID_LIST: u32 = 0x01;
const HAS_LINK_INFO: u32 = 0x02;
const HAS_NAME: u32 = 0x04;
const HAS_RELATIVE_PATH: u32 = 0x08;
const IS_UNICODE: u32 = 0x80;

pub fn resolve_lnk_target(path: &Path) -> Option<String> {
    let data = fs::read(path).ok()?;
    parse_lnk_bytes(&data)
}

pub fn parse_lnk_bytes(data: &[u8]) -> Option<String> {
    if data.len() < LNK_HEADER_SIZE || data[0..4] != LNK_SIGNATURE {
        return None;
    }

    let flags = u32::from_le_bytes(data[0x14..0x18].try_into().ok()?);
    let mut offset = LNK_HEADER_SIZE;

    // 1. Skip LinkTargetIDList if present
    if (flags & HAS_LINK_TARGET_ID_LIST) != 0 {
        if offset + 2 > data.len() {
            return None;
        }
        let id_list_size = u16::from_le_bytes(data[offset..offset + 2].try_into().ok()?) as usize;
        offset += 2 + id_list_size;
    }

    // 2. Parse LinkInfo if present (contains LocalBasePath / LocalBasePathUnicode)
    if (flags & HAS_LINK_INFO) != 0 {
        if offset + 4 > data.len() {
            return None;
        }
        let link_info_size = u32::from_le_bytes(data[offset..offset + 4].try_into().ok()?) as usize;
        if link_info_size >= 0x1C && offset + link_info_size <= data.len() {
            let li = &data[offset..offset + link_info_size];
            let header_size = u32::from_le_bytes(li[4..8].try_into().ok()?) as usize;
            let li_flags = u32::from_le_bytes(li[8..12].try_into().ok()?);
            let has_local_path = (li_flags & 0x01) != 0;

            if has_local_path {
                // Prefer Unicode path when LinkInfoHeaderSize >= 0x24
                if header_size >= 0x24 && li.len() >= 0x24 {
                    let unicode_off = u32::from_le_bytes(li[0x1C..0x20].try_into().ok()?) as usize;
                    if unicode_off > 0 && unicode_off < li.len() {
                        if let Some(s) = read_utf16_nul(&li[unicode_off..]) {
                            if !s.is_empty() {
                                return Some(s);
                            }
                        }
                    }
                }
                let local_base_off = u32::from_le_bytes(li[0x10..0x14].try_into().ok()?) as usize;
                let common_suffix_off = u32::from_le_bytes(li[0x18..0x1C].try_into().ok()?) as usize;
                if local_base_off > 0 && local_base_off < li.len() {
                    let base = read_ansi_nul(&li[local_base_off..]);
                    let suffix = if common_suffix_off > 0 && common_suffix_off < li.len() {
                        read_ansi_nul(&li[common_suffix_off..])
                    } else {
                        String::new()
                    };
                    if !base.is_empty() {
                        return Some(format!("{base}{suffix}"));
                    }
                }
            }
        }
        offset = offset.saturating_add(link_info_size);
    }

    // 3. Fallback: inspect StringData (Name, RelativePath)
    let is_unicode = (flags & IS_UNICODE) != 0;
    if (flags & HAS_NAME) != 0 {
        offset = skip_counted_string(data, offset, is_unicode)?;
    }
    if (flags & HAS_RELATIVE_PATH) != 0 {
        let (rel, _) = read_counted_string(data, offset, is_unicode)?;
        if !rel.is_empty() {
            return Some(rel);
        }
    }

    None
}

fn read_ansi_nul(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn read_utf16_nul(slice: &[u8]) -> Option<String> {
    let mut u16s = Vec::new();
    let mut i = 0;
    while i + 1 < slice.len() {
        let unit = u16::from_le_bytes([slice[i], slice[i + 1]]);
        if unit == 0 {
            break;
        }
        u16s.push(unit);
        i += 2;
    }
    String::from_utf16(&u16s).ok()
}

fn skip_counted_string(data: &[u8], offset: usize, is_unicode: bool) -> Option<usize> {
    let (_, next) = read_counted_string(data, offset, is_unicode)?;
    Some(next)
}

fn read_counted_string(data: &[u8], offset: usize, is_unicode: bool) -> Option<(String, usize)> {
    if offset + 2 > data.len() {
        return None;
    }
    let count = u16::from_le_bytes(data[offset..offset + 2].try_into().ok()?) as usize;
    let start = offset + 2;
    let byte_len = if is_unicode { count * 2 } else { count };
    if start + byte_len > data.len() {
        return None;
    }
    let text = if is_unicode {
        let units: Vec<u16> = data[start..start + byte_len]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&data[start..start + byte_len]).into_owned()
    };
    Some((text, start + byte_len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_lnk_local_base_path() {
        let mut buf = vec![0u8; LNK_HEADER_SIZE];
        buf[0..4].copy_from_slice(&LNK_SIGNATURE);
        // HAS_LINK_INFO = 0x02
        buf[0x14..0x18].copy_from_slice(&HAS_LINK_INFO.to_le_bytes());

        let target = b"C:\\Program Files\\DemoApp\\demo.exe\0";
        let header_size: u32 = 0x1C;
        let local_base_off: u32 = header_size;
        let common_suffix_off: u32 = header_size + target.len() as u32;
        let link_info_size: u32 = common_suffix_off + 1;

        let mut li = vec![0u8; link_info_size as usize];
        li[0..4].copy_from_slice(&link_info_size.to_le_bytes());
        li[4..8].copy_from_slice(&header_size.to_le_bytes());
        li[8..12].copy_from_slice(&1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        li[0x10..0x14].copy_from_slice(&local_base_off.to_le_bytes());
        li[0x18..0x1C].copy_from_slice(&common_suffix_off.to_le_bytes());
        li[local_base_off as usize..local_base_off as usize + target.len()].copy_from_slice(target);
        li[common_suffix_off as usize] = 0;

        buf.extend_from_slice(&li);
        assert_eq!(
            parse_lnk_bytes(&buf).as_deref(),
            Some(r"C:\Program Files\DemoApp\demo.exe")
        );
    }
}
