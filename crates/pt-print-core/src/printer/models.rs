// SPDX-License-Identifier: GPL-3.0-only
//! The models of `--list-supported -v` (FR-INF-02, FR-EXT-19).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::{DeviceInfo, Profile};

use super::events::{Event, Reporter};
use super::margins::minimum_label;
use crate::OptionId;
use crate::preview::MinimumLength;

/// A model of `--list-supported -v` (FR-INF-02, FR-EXT-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrinterModel {
    /// Name, e.g. `PT-P710BT`.
    pub name: &'static str,
    /// USB vendor ID, always Brother (`04f9`).
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// Resolution in dpi.
    pub dpi: u16,
    /// Width of the print head in pixels.
    pub print_head_px: u16,
    /// The shortest label without blank tape after it, with the default margins (FR-INF-01).
    pub minimum: Option<MinimumLength>,
    /// The options that only some models support, those of this one (FR-PRN-05, FR-PRN-07 to
    /// FR-PRN-10, FR-PRN-03); empty for an unsupported model.
    pub options: Vec<OptionId>,
    /// `--high-resolution` only on laminated tape (`HL`, FR-PRN-07).
    pub high_resolution_laminated: bool,
    /// Whether the model can print at all: not with another raster transfer (`UR`).
    pub supported: bool,
}

/// The models of `--list-supported -v` in the order of the device table, without P-Lite entries
/// (FR-INF-02, FR-EXT-19).
pub fn supported_models() -> Vec<PrinterModel> {
    pt_print_protocol::device::DEVICES
        .iter()
        .filter(|device| !device.flags.contains(DeviceFlags::PLITE))
        .map(|device| {
            let supported = device.is_supported();
            PrinterModel {
                name: device.name,
                vendor_id: pt_print_protocol::device::BROTHER_VENDOR_ID,
                product_id: device.product_id,
                dpi: device.dpi,
                print_head_px: device.max_px,
                minimum: minimum_label(device, None, u32::from(device.dpi)),
                options: MODEL_OPTIONS
                    .into_iter()
                    .filter(|option| supported && supports(device, *option))
                    .collect(),
                high_resolution_laminated: device
                    .flags
                    .contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED),
                supported,
            }
        })
        .collect()
}

/// The options of `--list-supported -v`: those that only some models support.
const MODEL_OPTIONS: [OptionId; 6] = [
    OptionId::AutoCut,
    OptionId::Halfcut,
    OptionId::HighResolution,
    OptionId::Compress,
    OptionId::CompensateCut,
    OptionId::Margin,
];

/// Whether `device` can do what `option` asks for; options that do not depend on the model are
/// supported by all.
pub(super) fn supports(device: &DeviceInfo, option: OptionId) -> bool {
    let has = |flag| device.flags.contains(flag);
    match option {
        OptionId::AutoCut => has(DeviceFlags::HAS_PRECUT),
        OptionId::Halfcut => has(DeviceFlags::HALF_CUT),
        OptionId::HighResolution => has(DeviceFlags::HIGH_RESOLUTION),
        OptionId::CompensateCut => has(DeviceFlags::LOSES_LINE_AT_CUT),
        // models with the reference profile (FR-PRN-05, FR-PRN-08)
        OptionId::Compress | OptionId::Margin => Profile::of(device).is_reference(),
        // the tape widths in dots are known (FR-OUT-08)
        OptionId::FullWidth => device.has_brother_reference(),
        _ => true,
    }
}

/// `given` if `device` supports `option`; otherwise a warning that it is ignored.
pub(super) fn if_supported(
    given: bool,
    option: OptionId,
    device: &DeviceInfo,
    reporter: &mut dyn Reporter,
) -> bool {
    let supported = supports(device, option);
    if given && !supported {
        reporter.report(Event::OptionIgnored {
            option,
            model: device.name,
        });
    }
    given && supported
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-INF-02, FR-EXT-19: the options and properties of `--list-supported -v` follow the
    /// device table (appendix A).
    #[test]
    fn fr_inf_02_supported_models() {
        let models = supported_models();
        assert_eq!(models.len(), 28, "33 entries without the 5 in P-Lite mode");
        let model = |name: &str| models.iter().find(|model| model.name == name).unwrap();
        let p710 = model("PT-P710BT");
        assert_eq!((p710.vendor_id, p710.product_id), (0x04f9, 0x20af));
        assert_eq!((p710.dpi, p710.print_head_px), (180, 128));
        assert_eq!(p710.minimum.map(|minimum| minimum.px), Some(146));
        assert_eq!(
            p710.options,
            [
                OptionId::AutoCut,
                OptionId::HighResolution,
                OptionId::Compress,
                OptionId::CompensateCut,
                OptionId::Margin
            ]
        );
        let p900 = model("PT-P900");
        assert!(p900.high_resolution_laminated);
        assert_eq!(p900.minimum.map(|minimum| minimum.px), Some(355));
        assert_eq!(model("PT-E560BT").minimum.map(|m| m.px), Some(173));
        assert_eq!(model("PT-2300").minimum, None);
        assert_eq!(model("PT-1230PC").options, Vec::<OptionId>::new());
        let e550 = model("PT-E550W");
        assert!(!e550.supported && e550.options.is_empty());
    }
}
