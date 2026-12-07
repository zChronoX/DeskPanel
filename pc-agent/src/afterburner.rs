use std::time::{SystemTime, UNIX_EPOCH};

use windows::core::s;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingA, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ,
    MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MahmCpu {
    pub temp_c: Option<f32>,
    pub power_w: Option<f32>,
}

const MAHM_SIG: u32 = 0x4D41_484D; // MSVC 'MAHM'
const MAHM_MIN_HEADER_SIZE: usize = 24;
const MAHM_MAX_HEADER_SIZE: usize = 4096;
const MAHM_SRC_NAME_LEN: usize = 260;
const MAHM_DATA_OFFSET: usize = 1300;
const MAHM_MIN_ENTRY_SIZE: usize = 1304;
const MAHM_MAX_ENTRIES: usize = 512;
const MAHM_MAX_TOTAL_BYTES: usize = 2 * 1024 * 1024;
const MAHM_STALE_SECS: u64 = 10;

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_f32_le(buf: &[u8], off: usize) -> Option<f32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(f32::from_le_bytes(b))
}

fn current_unix_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn validate_mahm_header(hdr: &[u8]) -> Option<(usize, usize, usize, u32, usize)> {
    if hdr.len() < MAHM_MIN_HEADER_SIZE {
        return None;
    }
    let sig = read_u32_le(hdr, 0)?;
    if sig != MAHM_SIG {
        return None;
    }
    let header_size = read_u32_le(hdr, 8)? as usize;
    let num_entries = read_u32_le(hdr, 12)? as usize;
    let entry_size = read_u32_le(hdr, 16)? as usize;
    let poll_time = read_u32_le(hdr, 20)?;

    if !(MAHM_MIN_HEADER_SIZE..=MAHM_MAX_HEADER_SIZE).contains(&header_size) {
        return None;
    }
    if entry_size < MAHM_MIN_ENTRY_SIZE || num_entries > MAHM_MAX_ENTRIES {
        return None;
    }
    let entries_bytes = num_entries.checked_mul(entry_size)?;
    let total_bytes = header_size.checked_add(entries_bytes)?;
    if total_bytes > MAHM_MAX_TOTAL_BYTES {
        return None;
    }

    Some((header_size, num_entries, entry_size, poll_time, total_bytes))
}

/// Funzione pura per interpretare il buffer `MAHMSharedMemory` di MSI Afterburner.
pub fn parse_mahm_at(buf: &[u8], now_unix_s: u64) -> Option<MahmCpu> {
    let (header_size, num_entries, entry_size, poll_time, _) = validate_mahm_header(buf)?;
    if header_size > buf.len() {
        return None;
    }
    if poll_time == 0 || now_unix_s.saturating_sub(poll_time as u64) > MAHM_STALE_SECS {
        return None;
    }

    let mut out = MahmCpu::default();
    for i in 0..num_entries {
        let Some(base) = i.checked_mul(entry_size).and_then(|o| header_size.checked_add(o)) else {
            break;
        };
        let Some(entry_end) = base.checked_add(MAHM_MIN_ENTRY_SIZE) else {
            break;
        };
        if entry_end > buf.len() {
            break;
        }

        let name_raw = &buf[base..base + MAHM_SRC_NAME_LEN];
        let nul = name_raw.iter().position(|&b| b == 0).unwrap_or(name_raw.len());
        let name = &name_raw[..nul];

        let Some(val) = read_f32_le(buf, base + MAHM_DATA_OFFSET) else {
            continue;
        };
        if !val.is_finite() {
            continue;
        }

        if name == b"CPU temperature" {
            if (1.0..=130.0).contains(&val) {
                out.temp_c = Some((val * 10.0).round() / 10.0);
            }
        } else if name == b"CPU power" && val > 0.0 && val <= 500.0 {
            out.power_w = Some((val * 10.0).round() / 10.0);
        }
    }

    Some(out)
}

pub fn parse_mahm(buf: &[u8]) -> Option<MahmCpu> {
    parse_mahm_at(buf, current_unix_s())
}

struct MappedSection {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl Drop for MappedSection {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
            }
            if !self.handle.is_invalid() && !self.handle.0.is_null() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Legge temperatura e consumo CPU in sola lettura dalla memoria condivisa di MSI Afterburner.
pub fn read_live_mahm() -> Option<MahmCpu> {
    let copy = unsafe {
        let handle = OpenFileMappingA(FILE_MAP_READ.0, false, s!("MAHMSharedMemory")).ok()?;
        let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            let _ = CloseHandle(handle);
            return None;
        }
        let guard = MappedSection { handle, view };

        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let q = VirtualQuery(
            Some(guard.view.Value),
            &mut mbi,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        );
        if q == 0 || mbi.RegionSize < MAHM_MIN_HEADER_SIZE {
            return None;
        }

        let hdr = std::slice::from_raw_parts(guard.view.Value as *const u8, MAHM_MIN_HEADER_SIZE);
        let (_, _, _, _, total_bytes) = validate_mahm_header(hdr)?;
        if total_bytes > mbi.RegionSize {
            return None;
        }

        let src = std::slice::from_raw_parts(guard.view.Value as *const u8, total_bytes);
        let copy = src.to_vec();
        drop(guard);
        copy
    };

    parse_mahm(&copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_HEADER_SIZE: usize = 32;
    const TEST_ENTRY_SIZE: usize = 1320;
    const NOW_S: u64 = 1_765_100_000;

    fn build_header(num_entries: u32, header_size: u32, entry_size: u32, poll_time: u32, sig: u32) -> Vec<u8> {
        let len = (header_size as usize).max(MAHM_MIN_HEADER_SIZE);
        let mut buf = vec![0u8; len];
        buf[0..4].copy_from_slice(&sig.to_le_bytes());
        buf[4..8].copy_from_slice(&0x0002_0000u32.to_le_bytes());
        buf[8..12].copy_from_slice(&header_size.to_le_bytes());
        buf[12..16].copy_from_slice(&num_entries.to_le_bytes());
        buf[16..20].copy_from_slice(&entry_size.to_le_bytes());
        buf[20..24].copy_from_slice(&poll_time.to_le_bytes());
        buf
    }

    fn append_entry(buf: &mut Vec<u8>, entry_size: usize, name: &[u8], val: f32) {
        let base = buf.len();
        buf.resize(base + entry_size, 0);
        let copy_len = name.len().min(MAHM_SRC_NAME_LEN - 1);
        buf[base..base + copy_len].copy_from_slice(&name[..copy_len]);
        buf[base + MAHM_DATA_OFFSET..base + MAHM_DATA_OFFSET + 4].copy_from_slice(&val.to_le_bytes());
    }

    #[test]
    fn parses_valid_cpu_temperature_and_power() {
        let mut buf = build_header(3, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"GPU temperature", 58.2);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature", 39.94);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU power", 25.46);

        let parsed = parse_mahm_at(&buf, NOW_S + 2).expect("valid MAHM buffer");
        assert_eq!(parsed.temp_c, Some(39.9));
        assert_eq!(parsed.power_w, Some(25.5));
    }

    #[test]
    fn handles_missing_sensor_or_only_one_present() {
        let mut buf = build_header(1, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature", 52.0);
        let parsed = parse_mahm_at(&buf, NOW_S).expect("partial MAHM buffer");
        assert_eq!(parsed.temp_c, Some(52.0));
        assert_eq!(parsed.power_w, None);

        let empty_buf = build_header(0, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        let empty = parse_mahm_at(&empty_buf, NOW_S).expect("zero entries valid");
        assert_eq!(empty, MahmCpu::default());
    }

    #[test]
    fn discards_flt_max_and_out_of_range_values() {
        let mut buf = build_header(6, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature", f32::MAX);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU power", f32::MAX);
        let res = parse_mahm_at(&buf[..TEST_HEADER_SIZE + 2 * TEST_ENTRY_SIZE], NOW_S);
        let mut b2 = build_header(2, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut b2, TEST_ENTRY_SIZE, b"CPU temperature", f32::MAX);
        append_entry(&mut b2, TEST_ENTRY_SIZE, b"CPU power", f32::MAX);
        assert_eq!(parse_mahm_at(&b2, NOW_S), Some(MahmCpu::default()));
        let _ = res;

        for (bad_t, bad_p) in [
            (0.9, 0.0),
            (130.1, -3.0),
            (f32::NAN, 500.1),
            (f32::INFINITY, f32::NEG_INFINITY),
        ] {
            let mut b3 = build_header(2, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
            append_entry(&mut b3, TEST_ENTRY_SIZE, b"CPU temperature", bad_t);
            append_entry(&mut b3, TEST_ENTRY_SIZE, b"CPU power", bad_p);
            assert_eq!(parse_mahm_at(&b3, NOW_S), Some(MahmCpu::default()));
        }
    }

    #[test]
    fn rejects_invalid_signatures() {
        for bad_sig in [0xDEADu32, 0u32, 0x4D48_414Du32, 0x5254_5353u32] {
            let mut buf = build_header(1, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, bad_sig);
            append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature", 45.0);
            assert_eq!(parse_mahm_at(&buf, NOW_S), None);
        }
    }

    #[test]
    fn rejects_absurd_header_or_truncated_buffer_without_panic() {
        assert_eq!(parse_mahm_at(&[0u8; 10], NOW_S), None);

        // entry_size < 1304
        let b_small_entry = build_header(1, TEST_HEADER_SIZE as u32, 1300, NOW_S as u32, MAHM_SIG);
        assert_eq!(parse_mahm_at(&b_small_entry, NOW_S), None);

        // num_entries > 512
        let b_many = build_header(513, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        assert_eq!(parse_mahm_at(&b_many, NOW_S), None);

        // total > 2 MB (500 * 4500 > 2 MiB)
        let b_huge = build_header(500, TEST_HEADER_SIZE as u32, 4500, NOW_S as u32, MAHM_SIG);
        assert_eq!(parse_mahm_at(&b_huge, NOW_S), None);

        // header_size beyond buffer
        let b_hdr_oob = build_header(1, 256, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        assert_eq!(parse_mahm_at(&b_hdr_oob[..32], NOW_S), None);

        // truncated mid-entry: reads first complete entry, stops safely before OOB on second
        let mut b_trunc = build_header(2, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut b_trunc, TEST_ENTRY_SIZE, b"CPU temperature", 47.2);
        append_entry(&mut b_trunc, TEST_ENTRY_SIZE, b"CPU power", 31.0);
        b_trunc.truncate(TEST_HEADER_SIZE + TEST_ENTRY_SIZE + 500);
        let parsed = parse_mahm_at(&b_trunc, NOW_S).expect("partial truncated buffer should not panic");
        assert_eq!(parsed.temp_c, Some(47.2));
        assert_eq!(parsed.power_w, None);
    }

    #[test]
    fn rejects_stale_data_over_10_seconds() {
        let mut buf = build_header(2, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature", 44.0);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU power", 28.0);

        assert!(parse_mahm_at(&buf, NOW_S + 10).is_some());
        assert_eq!(parse_mahm_at(&buf, NOW_S + 11), None);

        let b_zero_time = build_header(0, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, 0, MAHM_SIG);
        assert_eq!(parse_mahm_at(&b_zero_time, NOW_S), None);
    }

    #[test]
    fn ignores_similar_sensor_names() {
        let mut buf = build_header(4, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU1 temperature", 75.0);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU temperature ", 76.0);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"CPU1 power", 80.0);
        append_entry(&mut buf, TEST_ENTRY_SIZE, b"GPU power", 150.0);
        assert_eq!(parse_mahm_at(&buf, NOW_S), Some(MahmCpu::default()));

        let mut buf2 = build_header(4, TEST_HEADER_SIZE as u32, TEST_ENTRY_SIZE as u32, NOW_S as u32, MAHM_SIG);
        append_entry(&mut buf2, TEST_ENTRY_SIZE, b"CPU1 temperature", 75.0);
        append_entry(&mut buf2, TEST_ENTRY_SIZE, b"CPU temperature", 41.5);
        append_entry(&mut buf2, TEST_ENTRY_SIZE, b"CPU1 power", 80.0);
        append_entry(&mut buf2, TEST_ENTRY_SIZE, b"CPU power", 29.4);
        assert_eq!(
            parse_mahm_at(&buf2, NOW_S),
            Some(MahmCpu {
                temp_c: Some(41.5),
                power_w: Some(29.4),
            })
        );
    }
}
