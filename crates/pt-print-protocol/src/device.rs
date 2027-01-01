// SPDX-License-Identifier: GPL-3.0-only
//! Device table (spec appendix A).

use bitflags::bitflags;

/// USB vendor ID of all supported devices (Brother).
pub const BROTHER_VENDOR_ID: u16 = 0x04f9;

bitflags! {
    /// Protocol flags of a device (spec appendix A).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DeviceFlags: u16 {
        /// `PB`: raster lines are sent as PackBits runs (`4D 02`).
        const RASTER_PACKBITS = 1 << 0;
        /// `PC`: the device supports `--auto-cut`.
        const HAS_PRECUT = 1 << 1;
        /// `P7`: raster start with `1B 69 61 01` plus status.
        const P700_INIT = 1 << 2;
        /// `IC`: the device needs the print information command.
        const USE_INFO_CMD = 1 << 3;
        /// `DM`: PT-D460BT family specifics.
        const D460BT_MAGIC = 1 << 4;
        /// `PL`: device is in P-Lite mode (not supported).
        const PLITE = 1 << 5;
        /// `UR`: different raster transfer (not supported).
        const UNSUP_RASTER = 1 << 6;
        /// `HR`: high resolution, twice the dpi along the tape (Brother reference 2.3.1,
        /// FR-PRN-07; not in the C version).
        const HIGH_RESOLUTION = 1 << 7;
        /// `HL`: high resolution only on laminated tape, `ESC i z` media type `09` (Ref-P900,
        /// Ref-E5 4 "ESC i z"; FR-PRN-07).
        const HIGH_RESOLUTION_LAMINATED = 1 << 8;
        /// `CA`: `ESC i A`, cut each n labels (Ref-P900, Ref-E5 4 "ESC i A"; FR-OUT-05; not in
        /// the C version's table).
        const CUT_EACH = 1 << 9;
        /// `HC`: half cutter, `ESC i K` bit 2 (Ref. 4, Ref-P900, Ref-E5 "ESC i K"; FR-PRN-09; not
        /// in the C version, which sends it to every model).
        const HALF_CUT = 1 << 10;
        /// `LC`: loses a raster line when it stops to cut with auto cut (measured, spec Q-150;
        /// not in a Brother reference; FR-PRN-10).
        const LOSES_LINE_AT_CUT = 1 << 11;
        /// `SI`: sends no status by itself unless told to (default `01` in Ref-P900, Ref-E5 4
        /// "ESC i !", which is not sent to these models; FR-STS-02, Q-265).
        const SILENT_BY_DEFAULT = 1 << 12;
    }
}

/// Protocol profile of a model (NFR-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Covered by the Brother reference: control codes per Ref. 2.1, wait for "printing
    /// completed" on every transport (E22).
    Reference {
        /// Send `ESC i ! 00` (PT-P710BT only, E27; Ref. 4 "ESC i !").
        auto_status: bool,
    },
    /// Not covered by the reference: commands by device flags like the C version (FR-PRN-02).
    Flags,
}

impl Profile {
    /// Whether the model is covered by the reference (FR-PRN-05: `--margin`, E22: waiting).
    pub fn is_reference(self) -> bool {
        matches!(self, Self::Reference { .. })
    }
}

/// One entry of the device table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceInfo {
    /// USB product ID.
    pub product_id: u16,
    /// Model name, e.g. `PT-P710BT`.
    pub name: &'static str,
    /// Width of the print head in pixels.
    pub max_px: u16,
    /// Resolution in dpi.
    pub dpi: u16,
    /// Protocol flags.
    pub flags: DeviceFlags,
    /// Which control codes the device gets (NFR-13).
    pub profile: Profile,
    /// Shift of the print area in pins.
    pub pin_offset: i16,
    /// Tape the printer feeds at least, margins included, in hundredths of a millimetre
    /// (cutter position, Brother raster reference 2.3.4); `None` without a Brother reference
    /// (spec appendix A, Q-103).
    pub min_tape_cmm: Option<u16>,
    /// Status timeout in seconds when the user gives none, for printers that stay busy longer
    /// than the default of 1 s after a job; `None` = the default (spec appendix A, Q-110).
    pub min_timeout_s: Option<u32>,
    /// Blank tape between cutter and print head in hundredths of a millimetre, which stays at the
    /// start of the first label without auto cut; measured, not in a Brother reference; `None` =
    /// not measured (spec appendix A, E19, Q-198).
    pub blank_start_cmm: Option<u16>,
}

impl DeviceInfo {
    /// The same device with the reference profile (NFR-13).
    const fn reference(self, auto_status: bool) -> Self {
        Self {
            profile: Profile::Reference { auto_status },
            ..self
        }
    }

    /// The same device with the minimum tape length in hundredths of a millimetre (Q-103).
    const fn min_tape(self, cmm: u16) -> Self {
        Self {
            min_tape_cmm: Some(cmm),
            ..self
        }
    }

    /// The same device with a minimum status timeout in seconds (Q-110).
    const fn min_timeout(self, seconds: u32) -> Self {
        Self {
            min_timeout_s: Some(seconds),
            ..self
        }
    }

    /// The same device with the blank tape at the start (E19, Q-198).
    const fn blank_start(self, cmm: u16) -> Self {
        Self {
            blank_start_cmm: Some(cmm),
            ..self
        }
    }

    /// Whether a Brother raster reference describes the device: those with a minimum tape length
    /// (2.3.4) also have their tape widths in dots (2.3.2, FR-OUT-08).
    pub fn has_brother_reference(&self) -> bool {
        self.min_tape_cmm.is_some()
    }

    /// Whether the device can be used at all (not P-Lite, no unsupported raster transfer).
    pub fn is_supported(&self) -> bool {
        !self
            .flags
            .intersects(DeviceFlags::PLITE | DeviceFlags::UNSUP_RASTER)
    }
}

const fn device(
    product_id: u16,
    name: &'static str,
    max_px: u16,
    dpi: u16,
    flags: DeviceFlags,
    pin_offset: i16,
) -> DeviceInfo {
    DeviceInfo {
        product_id,
        name,
        max_px,
        dpi,
        flags,
        profile: Profile::Flags,
        pin_offset,
        min_tape_cmm: None,
        min_timeout_s: None,
        blank_start_cmm: None,
    }
}

const PB: DeviceFlags = DeviceFlags::RASTER_PACKBITS;
const PC: DeviceFlags = DeviceFlags::HAS_PRECUT;
const P7: DeviceFlags = DeviceFlags::P700_INIT;
const IC: DeviceFlags = DeviceFlags::USE_INFO_CMD;
const DM: DeviceFlags = DeviceFlags::D460BT_MAGIC;
const PL: DeviceFlags = DeviceFlags::PLITE;
const UR: DeviceFlags = DeviceFlags::UNSUP_RASTER;
const HR: DeviceFlags = DeviceFlags::HIGH_RESOLUTION;
const HL: DeviceFlags = DeviceFlags::HIGH_RESOLUTION_LAMINATED;
const CA: DeviceFlags = DeviceFlags::CUT_EACH;
const HC: DeviceFlags = DeviceFlags::HALF_CUT;
const LC: DeviceFlags = DeviceFlags::LOSES_LINE_AT_CUT;
const SI: DeviceFlags = DeviceFlags::SILENT_BY_DEFAULT;
const NONE: DeviceFlags = DeviceFlags::empty();

/// All known devices; the order is the order of `--list-supported` (spec appendix A).
pub const DEVICES: &[DeviceInfo] = &[
    device(0x2001, "PT-9200DX", 384, 360, PB.union(PC), 0),
    device(0x2002, "PT-9200DX", 384, 360, PB.union(PC), 0),
    device(
        0x203c,
        "PT-9700PC",
        384,
        360,
        PB.union(PC).union(P7).union(IC),
        0,
    ),
    device(0x2004, "PT-2300", 112, 180, PB.union(PC), 0),
    device(0x2007, "PT-2420PC", 128, 180, PB, 0),
    device(0x2011, "PT-2450PC", 128, 180, PB, 0),
    device(0x2019, "PT-1950", 112, 180, PB, 0),
    device(0x201f, "PT-2700", 128, 180, PC, 0),
    device(0x202c, "PT-1230PC", 128, 180, NONE, 0),
    // `PC` as ptouch-print since upstream 54e046f, tested there on the device (Q-108).
    device(0x202d, "PT-2430PC", 128, 180, PC, 0),
    device(0x2030, "PT-1230PC (PLite Mode)", 128, 180, PL, 0),
    device(0x2031, "PT-2430PC (PLite Mode)", 128, 180, PL, 0),
    device(0x2041, "PT-2730", 128, 180, NONE, 0),
    device(0x205e, "PT-H500", 128, 180, PB.union(PC), 0).min_tape(2450),
    device(0x205f, "PT-E500", 128, 180, PB, 0).min_tape(2450),
    device(0x2060, "PT-E550W", 128, 180, UR.union(HR), 0).min_tape(2450),
    device(0x2061, "PT-P700", 128, 180, PB.union(P7).union(PC), 0).min_tape(2450),
    // Ref. 4 "ESC i K" bit 2: half cut, "not used in PT-P710BT".
    device(
        0x2062,
        "PT-P750W",
        128,
        180,
        PB.union(P7).union(HR).union(HC),
        0,
    )
    .reference(false)
    .min_tape(2450),
    device(0x2064, "PT-P700 (PLite Mode)", 128, 180, PL, 0),
    device(0x2065, "PT-P750W (PLite Mode)", 128, 180, PL, 0),
    device(0x2073, "PT-D450", 128, 180, IC, 0),
    device(0x2074, "PT-D600", 128, 180, PB, 0),
    device(
        0x2083,
        "PT-P900",
        560,
        360,
        PB.union(P7)
            .union(IC)
            .union(PC)
            .union(CA)
            .union(HR)
            .union(HL)
            .union(HC),
        -8,
    )
    .min_tape(2700),
    device(
        0x2085,
        "PT-P900Wc",
        560,
        360,
        PB.union(P7)
            .union(IC)
            .union(PC)
            .union(CA)
            .union(HR)
            .union(HL)
            .union(HC),
        -8,
    )
    .min_tape(2700),
    device(
        0x2086,
        "PT-P950NW",
        560,
        360,
        PB.union(P7)
            .union(IC)
            .union(PC)
            .union(CA)
            .union(HR)
            .union(HL)
            .union(HC),
        -8,
    )
    .min_tape(2700),
    device(
        0x20af,
        "PT-P710BT",
        128,
        180,
        PB.union(PC).union(HR).union(LC),
        0,
    )
    .reference(true)
    .min_tape(2450)
    .blank_start(2200),
    device(
        0x20c7,
        "PT-P910BT",
        560,
        360,
        PB.union(P7)
            .union(IC)
            .union(PC)
            .union(CA)
            .union(HC)
            .union(SI),
        -8,
    )
    .min_tape(2700),
    device(0x20df, "PT-D410", 128, 180, IC.union(PC).union(DM), 0),
    device(
        0x20e0,
        "PT-D460BT",
        128,
        180,
        P7.union(IC).union(PC).union(DM),
        0,
    ),
    device(
        0x20e1,
        "PT-D610BT",
        128,
        180,
        P7.union(IC).union(PC).union(DM),
        0,
    ),
    device(
        0x2201,
        "PT-E310BT",
        128,
        180,
        P7.union(IC).union(DM).union(CA).union(HC).union(SI),
        0,
    )
    .min_tape(2470),
    // Busy about 2.2 s after a label (ptouch-print upstream 41c4af0, Q-110).
    device(
        0x2203,
        "PT-E560BT",
        128,
        180,
        P7.union(IC)
            .union(DM)
            .union(CA)
            .union(HR)
            .union(HL)
            .union(HC)
            .union(SI),
        0,
    )
    .min_tape(2470)
    .min_timeout(10),
];

/// Finds a device by USB IDs.
pub fn find_by_usb_id(vendor_id: u16, product_id: u16) -> Option<&'static DeviceInfo> {
    if vendor_id != BROTHER_VENDOR_ID {
        return None;
    }
    DEVICES
        .iter()
        .find(|device| device.product_id == product_id)
}

/// Finds a usable device by name, ignoring case (FR-BT-02, V13).
///
/// P-Lite entries and devices with an unsupported raster transfer are not found.
pub fn find_by_name(name: &str) -> Option<&'static DeviceInfo> {
    DEVICES
        .iter()
        .find(|device| device.is_supported() && device.name.eq_ignore_ascii_case(name))
}

/// The model of a Bluetooth name such as `PT-P710BT1234` (FR-EXT-14): the longest name of
/// [`listed`] that it starts with, ignoring case.
pub fn model_of_bluetooth_name(name: &str) -> Option<&'static str> {
    listed()
        .map(|device| device.name)
        .filter(|model| {
            name.get(..model.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(model))
        })
        .max_by_key(|model| model.len())
}

/// The devices of `--list-supported`: every entry except P-Lite entries, in table order
/// (FR-INF-02); also models that cannot print, see [`DeviceInfo::is_supported`].
pub fn listed() -> impl Iterator<Item = &'static DeviceInfo> {
    DEVICES
        .iter()
        .filter(|device| !device.flags.contains(DeviceFlags::PLITE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appendix_a_has_32_entries() {
        assert_eq!(DEVICES.len(), 32);
    }

    #[test]
    fn p710bt_profile() {
        let device = find_by_usb_id(0x04f9, 0x20af).unwrap();
        assert_eq!(device.name, "PT-P710BT");
        assert_eq!(
            (device.max_px, device.dpi, device.pin_offset),
            (128, 180, 0)
        );
        assert_eq!(
            device.flags,
            DeviceFlags::RASTER_PACKBITS
                | DeviceFlags::HAS_PRECUT
                | DeviceFlags::HIGH_RESOLUTION
                | DeviceFlags::LOSES_LINE_AT_CUT
        );
    }

    #[test]
    fn v13_find_by_name_ignores_case() {
        assert_eq!(
            find_by_name("pt-p710bt").map(|d| d.product_id),
            Some(0x20af)
        );
        assert!(find_by_name("PT-1230PC (PLite Mode)").is_none());
        assert!(find_by_name("PT-E550W").is_none());
        assert!(find_by_name("PT-XYZ").is_none());
    }

    #[test]
    fn fr_inf_02_names_skip_plite() {
        let names: Vec<_> = listed().map(|device| device.name).collect();
        assert_eq!(names.len(), 28);
        assert!(names.iter().all(|name| !name.contains("PLite")));
        assert!(names.contains(&"PT-E550W"));
    }

    #[test]
    fn fr_ext_14_model_of_bluetooth_name() {
        for (name, model) in [
            ("PT-P710BT1234", Some("PT-P710BT")),
            ("pt-p710bt", Some("PT-P710BT")),
            ("PT-P900Wc5678", Some("PT-P900Wc")),
            ("PT-P900W5678", Some("PT-P900")),
            ("PT-P9001234", Some("PT-P900")),
            ("My PT-P710BT", None),
            ("PT-P71", None),
            ("Köpfhörer", None),
            ("", None),
        ] {
            assert_eq!(model_of_bluetooth_name(name), model, "{name}");
        }
    }

    #[test]
    fn p900_family_matches_p900wc() {
        // Brother raster reference PT-P900/P900W/P950NW/P910BT 1.02, appendix A and 2.3.5 (Q-99).
        let p900wc = find_by_usb_id(0x04f9, 0x2085).unwrap();
        for (product_id, name) in [
            (0x2083, "PT-P900"),
            (0x2086, "PT-P950NW"),
            (0x20c7, "PT-P910BT"),
        ] {
            let device = find_by_usb_id(0x04f9, product_id).unwrap();
            assert_eq!(device.name, name);
            // Only the PT-P910BT has no high resolution (FR-PRN-07), but ESC i ! (FR-STS-02).
            let other = DeviceFlags::HIGH_RESOLUTION
                | DeviceFlags::HIGH_RESOLUTION_LAMINATED
                | DeviceFlags::SILENT_BY_DEFAULT;
            assert_eq!(
                (
                    device.max_px,
                    device.dpi,
                    device.flags.difference(other),
                    device.pin_offset
                ),
                (
                    p900wc.max_px,
                    p900wc.dpi,
                    p900wc.flags.difference(other),
                    p900wc.pin_offset
                )
            );
        }
    }

    #[test]
    fn q_103_minimum_tape_per_brother_reference() {
        let min_tape = |product_id| find_by_usb_id(0x04f9, product_id).unwrap().min_tape_cmm;
        for product_id in [0x205e, 0x205f, 0x2060, 0x2061, 0x2062, 0x20af] {
            assert_eq!(min_tape(product_id), Some(2450));
        }
        for product_id in [0x2083, 0x2085, 0x2086, 0x20c7] {
            assert_eq!(min_tape(product_id), Some(2700));
        }
        for product_id in [0x2201, 0x2203] {
            assert_eq!(min_tape(product_id), Some(2470));
        }
        let with_value = DEVICES.iter().filter(|d| d.min_tape_cmm.is_some()).count();
        assert_eq!(with_value, 12);
    }

    #[test]
    fn q_110_minimum_status_timeout() {
        let e560bt = find_by_usb_id(0x04f9, 0x2203).unwrap();
        assert_eq!(e560bt.min_timeout_s, Some(10));
        let with_value = DEVICES.iter().filter(|d| d.min_timeout_s.is_some()).count();
        assert_eq!(with_value, 1);
    }

    #[test]
    fn fr_prn_07_high_resolution_per_brother_reference() {
        let flags = |product_id| find_by_usb_id(0x04f9, product_id).unwrap().flags;
        // Ref-P710: 180 × 360 dpi on every tape.
        for product_id in [0x2060, 0x2062, 0x20af] {
            assert!(flags(product_id).contains(DeviceFlags::HIGH_RESOLUTION));
            assert!(!flags(product_id).contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED));
        }
        // Ref-P900 (not PT-P910BT) and Ref-E5 (not PT-E310BT): laminated tape only.
        for product_id in [0x2083, 0x2085, 0x2086, 0x2203] {
            assert!(
                flags(product_id).contains(
                    DeviceFlags::HIGH_RESOLUTION | DeviceFlags::HIGH_RESOLUTION_LAMINATED
                )
            );
        }
        let with_flag = DEVICES
            .iter()
            .filter(|d| d.flags.contains(DeviceFlags::HIGH_RESOLUTION))
            .count();
        assert_eq!(with_flag, 7);
    }

    #[test]
    fn fr_out_05_cut_each_per_brother_reference() {
        // Ref-P900 and Ref-E5 have ESC i A, Ref-P710 not for the PT-P710BT (Q-121).
        let with_flag: Vec<_> = DEVICES
            .iter()
            .filter(|d| d.flags.contains(DeviceFlags::CUT_EACH))
            .map(|d| d.name)
            .collect();
        assert_eq!(
            with_flag,
            [
                "PT-P900",
                "PT-P900Wc",
                "PT-P950NW",
                "PT-P910BT",
                "PT-E310BT",
                "PT-E560BT"
            ]
        );
    }

    #[test]
    fn fr_sts_02_silent_models_per_brother_reference() {
        // Ref-P900 (only the PT-P910BT has ESC i !) and Ref-E5: default 01, do not notify.
        let with_flag: Vec<_> = DEVICES
            .iter()
            .filter(|d| d.flags.contains(DeviceFlags::SILENT_BY_DEFAULT))
            .map(|d| d.name)
            .collect();
        assert_eq!(with_flag, ["PT-P910BT", "PT-E310BT", "PT-E560BT"]);
    }

    #[test]
    fn fr_prn_10_only_the_measured_model_loses_a_line() {
        let with_flag: Vec<_> = DEVICES
            .iter()
            .filter(|d| d.flags.contains(DeviceFlags::LOSES_LINE_AT_CUT))
            .map(|d| d.name)
            .collect();
        assert_eq!(with_flag, ["PT-P710BT"]);
    }

    #[test]
    fn fr_prn_09_half_cut_per_brother_reference() {
        // Ref. 4: not the PT-P710BT; Ref-P900 and Ref-E5: every model.
        let with_flag: Vec<_> = DEVICES
            .iter()
            .filter(|d| d.flags.contains(DeviceFlags::HALF_CUT))
            .map(|d| d.name)
            .collect();
        assert_eq!(
            with_flag,
            [
                "PT-P750W",
                "PT-P900",
                "PT-P900Wc",
                "PT-P950NW",
                "PT-P910BT",
                "PT-E310BT",
                "PT-E560BT"
            ]
        );
    }

    #[test]
    fn q_108_pt_2430pc_has_precut() {
        let device = find_by_usb_id(0x04f9, 0x202d).unwrap();
        assert_eq!(device.flags, DeviceFlags::HAS_PRECUT);
        // The P-Lite variant was not tested and stays unchanged.
        let plite = find_by_usb_id(0x04f9, 0x2031).unwrap();
        assert_eq!(plite.flags, DeviceFlags::PLITE);
    }

    #[test]
    fn other_vendor_is_unknown() {
        assert!(find_by_usb_id(0x1234, 0x20af).is_none());
    }
}
