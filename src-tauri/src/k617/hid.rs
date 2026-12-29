//! Low-level HID access to the Redragon K617 Fizz (USB 258A:0049).
//!
//! On Windows interface 1 is split into HID collections (verified on the device):
//!   Col03  input   report 03 (3 bytes)    key events: 03 20 00 01/00 Fn down/up, 03 01 03 00 profile toggle
//!   Col05  feature report 05 (5 bytes)    block selector / INIT
//!   Col06  feature report 06 (1031 bytes) 1032-byte block bodies (8-byte header + 1024)
//!   Col08  feature report 08 (381 bytes)  volatile per-key RGB frame; some revisions do not have it
//!
//! Block read: send `05 8x <page> 00 00 00`, wait ~80 ms, GET_FEATURE(06, 1032); `<page>` is the
//! flash page high byte. Protocol research credit: fizzctl (MIT) and our own firmware analysis.

use anyhow::{anyhow, Context, Result};
use hidapi::{HidApi, HidDevice};
use std::ffi::{CStr, CString};
use std::thread::sleep;
use std::time::Duration;

pub const VID: u16 = 0x258A;
pub const PID: u16 = 0x0049;
pub const BLOCK_LEN: usize = 1032;
pub const PERKEY_LEN: usize = 382;
/// Shown when a live effect is started on a keyboard without Col08 (matched in i18n.svelte.ts).
pub const NO_PERKEY: &str = "this keyboard has no per-key lighting channel";
pub const PERKEY_HEADER: [u8; 4] = [0x08, 0x0A, 0x7A, 0x01];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Mode,
    Canvas,
    Routing,
    Exec,
    Macro,
    KeymapD4,
    KeymapD8,
}

impl Block {
    pub fn selector(self) -> [u8; 6] {
        match self {
            Block::Mode => [0x05, 0x88, 0xB8, 0, 0, 0],
            Block::Canvas => [0x05, 0x89, 0xBC, 0, 0, 0],
            Block::Routing => [0x05, 0x89, 0xC0, 0, 0, 0],
            Block::Exec => [0x05, 0x83, 0xB6, 0, 0, 0],
            Block::Macro => [0x05, 0x85, 0xDC, 0, 0, 0],
            Block::KeymapD4 => [0x05, 0x84, 0xD4, 0, 0, 0],
            Block::KeymapD8 => [0x05, 0x84, 0xD8, 0, 0, 0],
        }
    }

    /// Bytes a complete reply has at least. Whatever is missing would be written back as zeros.
    pub fn reply_len(self) -> usize {
        match self {
            Block::Exec => 8 + 0xFE, // both profile records
            _ => BLOCK_LEN,
        }
    }

    /// Write header (first 5 bytes); the read comes back with a "read-flipped" header.
    pub fn header(self) -> [u8; 5] {
        match self {
            Block::Mode => [0x06, 0x08, 0xB8, 0x00, 0x40],
            Block::Canvas => [0x06, 0x09, 0xBC, 0x00, 0x40],
            Block::Routing => [0x06, 0x09, 0xC0, 0x00, 0x40],
            Block::Exec => [0x06, 0x03, 0xB6, 0x00, 0x00],
            Block::Macro => [0x06, 0x05, 0xDC, 0x00, 0x40],
            Block::KeymapD4 => [0x06, 0x04, 0xD4, 0x00, 0x40],
            Block::KeymapD8 => [0x06, 0x04, 0xD8, 0x00, 0x40],
        }
    }
}

#[derive(Default, Debug, Clone)]
pub struct Paths {
    pub events: Option<CString>,
    pub cmd: Option<CString>,
    pub xfer: Option<CString>,
    pub perkey: Option<CString>,
}

pub fn find_paths(api: &HidApi) -> Paths {
    let mut p = Paths::default();
    for d in api.device_list() {
        if d.vendor_id() != VID || d.product_id() != PID || d.interface_number() != 1 {
            continue;
        }
        p.add(d.path());
    }
    p
}

impl Paths {
    /// Keep the path if it is one of the collections Prizma uses.
    fn add(&mut self, path: &CStr) {
        let name = path.to_string_lossy().to_ascii_lowercase();
        let slot = if name.contains("&col03") {
            &mut self.events
        } else if name.contains("&col05") {
            &mut self.cmd
        } else if name.contains("&col06") {
            &mut self.xfer
        } else if name.contains("&col08") {
            &mut self.perkey
        } else {
            return;
        };
        *slot = Some(path.to_owned());
    }
}

/// Command/transfer/per-key handles. Not used concurrently: callers keep it behind a mutex.
pub struct K617 {
    cmd: HidDevice,
    xfer: HidDevice,
    /// `None` on revisions without Col08: their built-in effects work, live effects cannot
    perkey: Option<HidDevice>,
}

impl K617 {
    pub fn open(api: &HidApi) -> Result<Self> {
        let p = find_paths(api);
        let open = |c: &Option<CString>, what: &str| -> Result<HidDevice> {
            let path = c.as_ref().ok_or_else(|| anyhow!("K617 {what} collection not found"))?;
            api.open_path(path).with_context(|| format!("open {what}"))
        };
        Ok(Self {
            cmd: open(&p.cmd, "Col05")?,
            xfer: open(&p.xfer, "Col06")?,
            // a missing Col08 is fine; one that exists but does not open is still an error
            perkey: if p.perkey.is_some() { Some(open(&p.perkey, "Col08")?) } else { None },
        })
    }

    /// Whether live effects can run on this keyboard.
    pub fn has_perkey(&self) -> bool {
        self.perkey.is_some()
    }

    fn perkey(&self) -> Result<&HidDevice> {
        self.perkey.as_ref().ok_or_else(|| anyhow!(NO_PERKEY))
    }

    pub fn send(&self, frame: &[u8]) -> Result<()> {
        let dev = match frame.first() {
            Some(0x05) => &self.cmd,
            Some(0x06) => &self.xfer,
            Some(0x08) => self.perkey()?,
            other => return Err(anyhow!("unknown report id {other:?}")),
        };
        dev.send_feature_report(frame).context("send_feature_report")?;
        Ok(())
    }

    pub fn read_block(&self, b: Block) -> Result<Vec<u8>> {
        let (mut buf, n) = self.ask(b)?;
        check_reply(b, &buf, n)?;
        buf[..5].copy_from_slice(&b.header());
        Ok(buf)
    }

    /// Select a block and take the reply as it comes: the buffer and how many bytes arrived.
    fn ask(&self, b: Block) -> Result<(Vec<u8>, usize)> {
        self.cmd.send_feature_report(&b.selector()).context("select block")?;
        sleep(Duration::from_millis(80));
        let mut buf = vec![0u8; BLOCK_LEN];
        buf[0] = 0x06;
        let n = self.xfer.get_feature_report(&mut buf).context("read block")?;
        Ok((buf, n))
    }

    /// How the keyboard answers when its settings are read, for a bug report. Writes nothing.
    pub fn describe_blocks(&self) -> String {
        [Block::Exec, Block::Mode, Block::Canvas, Block::Routing]
            .iter()
            .map(|&b| match self.ask(b) {
                Ok((buf, n)) => {
                    let verdict = if check_reply(b, &buf, n).is_ok() { "ok" } else { "UNEXPECTED" };
                    format!("  {b:?}: {n} bytes, starts {:02X?}, {verdict}\n", &buf[..8])
                }
                Err(e) => format!("  {b:?}: {e:#}\n"),
            })
            .collect()
    }

    /// GET_REPORT(06) poll the firmware needs after INIT in lighting bursts.
    pub fn handshake(&self) -> Result<()> {
        let mut buf = vec![0u8; BLOCK_LEN];
        buf[0] = 0x06;
        self.xfer.get_feature_report(&mut buf).context("handshake")?;
        Ok(())
    }

    /// One volatile per-key frame. NOTE: the firmware switches to effect 21 (host mode) on the
    /// first frame and freezes on the last frame; leave it by applying a firmware effect.
    pub fn send_perkey(&self, frame: &[u8; PERKEY_LEN]) -> Result<()> {
        self.perkey()?.send_feature_report(frame).context("per-key frame")?;
        Ok(())
    }
}

/// A reply that is short or belongs to another block must never be used: Prizma writes blocks back
/// after changing a few bytes, so it would erase settings. The first two bytes name the block's kind
/// (`06 8x`); the page after them is only filled in for EXEC (seen on the device).
fn check_reply(b: Block, buf: &[u8], n: usize) -> Result<()> {
    if n < b.reply_len() || buf[..2] != [0x06, b.selector()[1]] {
        return Err(anyhow!("unexpected reply to reading {b:?}: {n} bytes, starts {:02X?}", &buf[..4]));
    }
    Ok(())
}

/// The keyboard's collections for a bug report: number and usage only, no device paths.
pub fn describe(api: &HidApi) -> String {
    let mut lines: Vec<String> = api
        .device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID)
        .map(|d| {
            let path = d.path().to_string_lossy().to_ascii_lowercase();
            let col = path.split("&col").nth(1).and_then(|s| s.get(..2)).unwrap_or("--").to_string();
            format!("  MI_{:02} Col{col} usage {:04X}:{:04X}\n", d.interface_number(), d.usage_page(), d.usage())
        })
        .collect();
    lines.sort();
    if lines.is_empty() { "  none\n".into() } else { lines.concat() }
}

pub fn open_events(api: &HidApi) -> Result<HidDevice> {
    let p = find_paths(api);
    let path = p.events.ok_or_else(|| anyhow!("K617 event collection not found"))?;
    api.open_path(&path).context("open Col03")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(cols: std::ops::RangeInclusive<u8>) -> Paths {
        let mut p = Paths::default();
        for n in cols {
            let s = format!("//?/HID#VID_258A&PID_0049&MI_01&Col{n:02}#9&0&0&0000#");
            p.add(&CString::new(s).unwrap());
        }
        p
    }

    #[test]
    fn all_collections_found() {
        let p = paths(1..=8);
        assert!(p.events.is_some() && p.cmd.is_some() && p.xfer.is_some() && p.perkey.is_some());
    }

    /// `cargo test --lib block_replies -- --ignored --nocapture` (only reads, never writes)
    #[test]
    #[ignore = "needs the keyboard"]
    fn block_replies() {
        let k = K617::open(&HidApi::new().unwrap()).unwrap();
        println!("{}", k.describe_blocks());
    }

    #[test]
    fn short_or_foreign_replies_are_refused() {
        let mut buf = vec![0u8; BLOCK_LEN];
        buf[..3].copy_from_slice(&[0x06, 0x83, 0xB6]); // as captured in issue #1, 262 bytes
        assert!(check_reply(Block::Exec, &buf, 262).is_ok());
        assert!(check_reply(Block::Exec, &buf, 261).is_err());
        assert!(check_reply(Block::Mode, &buf, BLOCK_LEN).is_err());
        buf[..3].copy_from_slice(&[0x06, 0x88, 0x00]); // as read from a K617 with Col08
        assert!(check_reply(Block::Mode, &buf, BLOCK_LEN).is_ok());
        assert!(check_reply(Block::Mode, &buf, 262).is_err());
    }

    /// The revision from issue #1 ends at Col07 (a mouse), which must not be taken for Col08.
    #[test]
    fn revision_without_col08() {
        let p = paths(1..=7);
        assert!(p.events.is_some() && p.cmd.is_some() && p.xfer.is_some());
        assert!(p.perkey.is_none());
    }
}
