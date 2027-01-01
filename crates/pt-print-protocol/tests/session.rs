// SPDX-License-Identifier: GPL-3.0-only
//! Print session against the `MockTransport` (NFR-13, NFR-14): annotated byte stream snapshots per
//! profile and per device-flag combination of appendix A, waiting for "printing completed",
//! errors before and during printing, status read errors.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pt_print_protocol::device::{Profile, find_by_name};
use pt_print_protocol::session::{
    AutoCut, NoObserver, Page, PageSettings, PrintError, Session, StatusReadError,
};
use pt_print_protocol::status::{StopReason, error_bit};
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, annotated, fixtures};
use pt_print_protocol::{DeviceFlags, DeviceInfo, Printing, RasterImage};
use pt_print_transport::mock::MockTransport;
use pt_print_transport::{Clock, MockClock};

/// A small label: 3 raster lines, 8 px high, a black frame.
fn label() -> RasterImage {
    RasterImage::from_fn(3, 8, |x, y| x != 1 || y == 0 || y == 7)
}

fn page(image: &RasterImage) -> Page<'_> {
    Page {
        image,
        first: true,
        continued: false,
        settings: PageSettings {
            tape_px: 76,
            media_type: 0x01,
            width_mm: 12,
            ..PageSettings::default()
        },
    }
}

fn device(name: &str) -> DeviceInfo {
    *find_by_name(name).expect("device in table")
}

struct Rig {
    mock: MockTransport,
    clock: MockClock,
}

impl Rig {
    fn new() -> Self {
        let clock = MockClock::new();
        Self {
            mock: MockTransport::new().with_clock(clock.clone()),
            clock,
        }
    }

    /// Runs `body` on a started session; returns the snapshot of the byte stream.
    fn run(&self, name: &str, body: impl FnOnce(&mut Session<'_>)) -> String {
        let mut transport = self.mock.clone();
        let (mut session, error) =
            Session::start(&mut transport, &self.clock, NoObserver, device(name));
        assert_eq!(error, None);
        body(&mut session);
        session.close().unwrap();
        annotated(&self.mock)
    }

    fn page_completes(&self) {
        self.mock.respond(fixtures::phase_printing());
        self.mock.respond(fixtures::printing_completed());
        self.mock.respond(fixtures::phase_receiving());
    }
}

#[test]
fn nfr_13_profiles() {
    assert_eq!(
        device("PT-P710BT").profile,
        Profile::Reference { auto_status: true }
    );
    assert_eq!(
        device("pt-p750w").profile,
        Profile::Reference { auto_status: false }
    );
    assert_eq!(device("PT-P700").profile, Profile::Flags);
}

#[test]
fn nfr_14_reference_one_page_pt_p710bt() {
    let rig = Rig::new();
    rig.mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    rig.page_completes();
    let image = label();
    let snapshot = rig.run("PT-P710BT", |session| {
        let status = session.request_status(1).unwrap();
        assert_eq!(status.media_width_mm(), 12);
        session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap();
    });
    rig.mock.finish().unwrap();
    insta::assert_snapshot!(snapshot);
}

#[test]
fn nfr_14_reference_three_copies_wait_per_page() {
    let rig = Rig::new();
    rig.mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let image = label();
    let snapshot = rig.run("PT-P710BT", |session| {
        session.request_status(1).unwrap();
        for copy in 0..3 {
            rig.page_completes();
            let page = Page {
                first: copy == 0,
                continued: copy < 2,
                ..page(&image)
            };
            session.print_page(&page).unwrap().wait_completed().unwrap();
        }
    });
    rig.mock.finish().unwrap();
    insta::assert_snapshot!(snapshot);
}

#[test]
fn nfr_14_reference_chain_precut_margin() {
    let rig = Rig::new();
    let image = label();
    let snapshot = rig.run("PT-P710BT", |session| {
        let page = Page {
            settings: PageSettings {
                chain: true,
                auto_cut: AutoCut::EveryPage,
                margin_dots: Some(14),
                ..page(&image).settings
            },
            ..page(&image)
        };
        session.print_page(&page).unwrap().without_waiting();
    });
    insta::assert_snapshot!(snapshot);
}

#[test]
fn fr_prn_08_compressed_raster_lines() {
    // Line 0: top and bottom pixel, line 1: empty (`5A`), line 2: solid; zeros around as runs.
    let image = RasterImage::from_fn(3, 8, |x, y| x == 2 || (x == 0 && (y == 0 || y == 7)));
    let rig = Rig::new();
    let compressed = rig.run("PT-P710BT", |session| {
        let page = Page {
            settings: PageSettings {
                compress: true,
                ..page(&image).settings
            },
            ..page(&image)
        };
        session.print_page(&page).unwrap().without_waiting();
    });
    insta::assert_snapshot!(compressed);
}

#[test]
fn fr_prn_08_flag_profiles_ignore_compress() {
    let image = label();
    for name in ["PT-P700", "PT-2430PC"] {
        let plain = Rig::new().run(name, |session| {
            session.print_page(&page(&image)).unwrap().without_waiting();
        });
        let compressed = Rig::new().run(name, |session| {
            let page = Page {
                settings: PageSettings {
                    compress: true,
                    ..page(&image).settings
                },
                ..page(&image)
            };
            session.print_page(&page).unwrap().without_waiting();
        });
        assert_eq!(plain, compressed, "{name}");
    }
}

#[test]
fn nfr_14_reference_pt_p750w_without_auto_status() {
    let rig = Rig::new();
    rig.page_completes();
    let image = label();
    let snapshot = rig.run("PT-P750W", |session| {
        session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap();
    });
    insta::assert_snapshot!(snapshot);
}

#[test]
fn nfr_14_flag_profiles_one_page() {
    // One model per flag combination of appendix A (without the reference models).
    let models = [
        "PT-9200DX",
        "PT-9700PC",
        "PT-2420PC",
        "PT-2700",
        "PT-1230PC",
        "PT-P700",
        "PT-D450",
        "PT-P900Wc",
        "PT-D410",
        "PT-D460BT",
        "PT-E310BT",
    ];
    let image = label();
    let mut snapshot = String::new();
    for name in models {
        let rig = Rig::new();
        let dev = device(name);
        let tape_px = u32::from(dev.max_px);
        snapshot.push_str("== ");
        snapshot.push_str(name);
        snapshot.push('\n');
        snapshot.push_str(&rig.run(name, |session| {
            let page = Page {
                continued: true,
                settings: PageSettings {
                    tape_px,
                    chain: true,
                    auto_cut: if dev.flags.contains(DeviceFlags::HAS_PRECUT) {
                        AutoCut::EveryPage
                    } else {
                        AutoCut::Unset
                    },
                    ..page(&image).settings
                },
                ..page(&image)
            };
            session.print_page(&page).unwrap().without_waiting();
        }));
    }
    insta::assert_snapshot!(snapshot);
}

#[test]
fn fr_prn_04_finalize() {
    let image = label();
    for (name, continued, end) in [
        ("PT-P700", false, 0x1A),
        ("PT-P700", true, 0x0C),
        // D460BT family always ends with 1A; chain goes via its own command
        ("PT-D460BT", true, 0x1A),
    ] {
        let rig = Rig::new();
        rig.run(name, |session| {
            session
                .print_page(&Page {
                    continued,
                    ..page(&image)
                })
                .unwrap()
                .without_waiting();
        });
        assert_eq!(
            rig.mock.written().last(),
            Some(&end),
            "{name} continued={continued}"
        );
    }
}

#[test]
fn fr_prn_02_p7_status_after_raster_mode_is_dropped() {
    let rig = Rig::new();
    rig.mock
        .respond_after(&[0x1B, 0x69, 0x61, 0x01], fixtures::ready(12));
    let image = label();
    rig.run("PT-P700", |session| {
        session.print_page(&page(&image)).unwrap().without_waiting();
    });
    rig.mock.finish().unwrap();
}

/// Q-265: an error, e.g. of the page before, ends the job before the next page is sent.
#[test]
fn fr_prn_02_p7_error_after_raster_mode_ends_the_job() {
    let image = label();
    for (reply, expected) in [
        (fixtures::error(error_bit::CUTTER_JAM), Some("cutter jam")),
        (fixtures::turned_off(), Some("printer turned off")),
        // error bits in a normal reply, as before the first page (Q-56)
        (
            StatusBuilder::ready().errors(error_bit::CUTTER_JAM).build(),
            Some("cutter jam"),
        ),
        // Ref-E5: "printer in use" and "buffer full", the page before is still printing
        (StatusBuilder::ready().errors(0x0810).build(), None),
        (fixtures::unknown_status_type(), None),
        (fixtures::invalid_header(), None),
        (fixtures::short_16(), None),
    ] {
        let rig = Rig::new();
        rig.mock.respond_after(&[0x1B, 0x69, 0x61, 0x01], reply);
        rig.run("PT-P700", |session| {
            let result = session.print_page(&page(&image));
            let error = result.map(Printing::without_waiting).err();
            let error = error.map(|error| error.to_string());
            assert_eq!(error.as_deref(), expected);
        });
        rig.mock.finish().unwrap();
        let sent = rig.mock.written();
        assert_eq!(sent.last() == Some(&0x1A), expected.is_none());
    }
}

/// Q-265: messages of the page before come first if it was not waited for.
#[test]
fn fr_prn_02_p7_all_statuses_before_the_reply_are_read() {
    let image = label();
    for (last, expected) in [
        (fixtures::ready(12), None),
        (fixtures::error(error_bit::CUTTER_JAM), Some("cutter jam")),
    ] {
        let rig = Rig::new();
        rig.mock.respond(fixtures::phase_printing());
        rig.mock.respond(fixtures::invalid_header());
        rig.mock.respond(last);
        rig.run("PT-P900", |session| {
            let result = session.print_page(&page(&image));
            let error = result.map(Printing::without_waiting).err();
            let error = error.map(|error| error.to_string());
            assert_eq!(error.as_deref(), expected);
        });
        rig.mock.finish().unwrap();
    }
}

#[test]
fn fr_prn_02_image_too_large_sends_nothing() {
    let rig = Rig::new();
    let image = RasterImage::blank(5, 80);
    rig.run("PT-P710BT", |session| {
        let error = session.print_page(&page(&image)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "image is too large (5px x 80px)\nmaximum printing width for this tape is 76px"
        );
    });
    assert_eq!(rig.mock.writes().len(), 1, "only invalidate + initialize");
}

#[test]
fn fr_usb_02_one_packet_of_102_bytes() {
    let rig = Rig::new();
    rig.run("PT-P710BT", |_| {});
    assert_eq!(rig.mock.writes()[0].len(), 102);
}

#[test]
fn fr_usb_03_timeout() {
    let rig = Rig::new();
    rig.run("PT-P710BT", |session| {
        let error = session.request_status(2).unwrap_err();
        assert_eq!(error, StatusReadError::Timeout(2));
        assert_eq!(
            error.to_string(),
            "timeout (2 sec) while waiting for status response"
        );
    });
    // 21 polls of 100 ms
    assert_eq!(rig.clock.now().as_millis(), 2100);
}

#[test]
fn fr_usb_03_short_and_invalid_replies() {
    let rig = Rig::new();
    rig.mock.respond_after(STATUS_REQUEST, fixtures::short_16());
    rig.mock.respond_after(STATUS_REQUEST, fixtures::short(7));
    rig.mock
        .respond_after(STATUS_REQUEST, fixtures::invalid_header());
    rig.mock.respond(vec![0u8; 5]);
    rig.run("PT-P710BT", |session| {
        let short = session.request_status(1).unwrap_err().to_string();
        assert!(
            short.starts_with("got only 16 bytes... wondering what they are:\n0x"),
            "{short}"
        );
        assert!(
            short.ends_with("\nread error: got 16 instead of 32 bytes"),
            "{short}"
        );
        assert_eq!(
            session.request_status(1).unwrap_err(),
            StatusReadError::WrongLength(7)
        );
        let strange = session.request_status(1).unwrap_err().to_string();
        assert!(strange.starts_with("strange status:\n"), "{strange}");
        assert!(
            strange.ends_with("trying to flush junk\ngot another 5 bytes. now try again"),
            "{strange}"
        );
    });
    rig.mock.finish().unwrap();
}

#[test]
fn fr_usb_03_notifications_before_the_reply_are_skipped() {
    let rig = Rig::new();
    rig.mock
        .respond_after(STATUS_REQUEST, fixtures::phase_receiving());
    rig.mock.respond(fixtures::cover_closed());
    rig.mock.respond(fixtures::ready(24));
    rig.run("PT-P710BT", |session| {
        assert_eq!(session.request_status(1).unwrap().media_width_mm(), 24);
    });
    rig.mock.finish().unwrap();
}

#[test]
fn fr_sts_02_error_while_printing() {
    let rig = Rig::new();
    rig.mock.respond(fixtures::phase_printing());
    rig.mock.respond(fixtures::error(error_bit::NO_MEDIA));
    let image = label();
    rig.run("PT-P710BT", |session| {
        let error = session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap_err();
        assert_eq!(
            error,
            PrintError::Status(StopReason::Reported("no media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on".into()))
        );
    });
}

#[test]
fn fr_sts_02_turned_off_and_invalid_type() {
    let image = label();
    for (reply, expected) in [
        (fixtures::turned_off(), "printer turned off"),
        (fixtures::unknown_status_type(), "invalid status type 0x"),
    ] {
        let rig = Rig::new();
        rig.mock.respond(reply);
        rig.run("PT-P710BT", |session| {
            let error = session
                .print_page(&page(&image))
                .unwrap()
                .wait_completed()
                .unwrap_err();
            assert!(error.to_string().starts_with(expected), "{error}");
        });
    }
}

/// FR-USB-03: what is wrong with the status, not its length in any case.
#[test]
fn fr_sts_02_invalid_status_while_printing() {
    let image = label();
    for (reply, expected) in [
        (fixtures::invalid_header(), "invalid status header"),
        (
            fixtures::short_16(),
            "read error: got 16 instead of 32 bytes",
        ),
    ] {
        let rig = Rig::new();
        rig.mock.respond(fixtures::phase_printing());
        rig.mock.respond(reply);
        rig.run("PT-P710BT", |session| {
            let page = session.print_page(&page(&image)).unwrap();
            let error = page.wait_completed().unwrap_err();
            assert_eq!(error.to_string(), expected);
        });
    }
}

#[test]
fn fr_sts_02_timeout_30_s() {
    let rig = Rig::new();
    rig.mock.respond(fixtures::phase_printing());
    let image = label();
    rig.run("PT-P710BT", |session| {
        let error = session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "timeout while waiting for printing to complete"
        );
    });
    assert_eq!(rig.clock.now().as_secs(), 30);
}

#[test]
fn e22_missing_phase_change_after_completion_is_no_error() {
    let rig = Rig::new();
    rig.mock.respond(fixtures::printing_completed());
    let image = label();
    rig.run("PT-P710BT", |session| {
        session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap();
    });
}

#[test]
fn fr_cut_blank_line_ref_4() {
    // FR-CUT: one white raster line of print_width, then 1A (E26)
    let rig = Rig::new();
    rig.page_completes();
    let image = RasterImage::blank(1, 76);
    let snapshot = rig.run("PT-P710BT", |session| {
        session
            .print_page(&page(&image))
            .unwrap()
            .wait_completed()
            .unwrap();
    });
    insta::assert_snapshot!(snapshot);
}

/// Which models get auto cut is decided in `core` (`PrintPlan`); the session sends what it is told.
#[test]
fn fr_prn_03_auto_cut_commands() {
    let image = label();
    // both profiles, with and without flag PC
    for name in [
        "PT-P710BT",
        "PT-P750W",
        "PT-P700",
        "PT-2420PC",
        "PT-2700",
        "PT-P900",
    ] {
        for (auto_cut, commands) in [
            (AutoCut::Unset, ""),
            (AutoCut::Off, "1B 69 4D 00"),
            (AutoCut::EveryPage, "1B 69 4D 40"),
            (AutoCut::EachNth(3), "1B 69 4D 40 1B 69 41 03"),
        ] {
            let rig = Rig::new();
            rig.run(name, |session| {
                let settings = PageSettings {
                    auto_cut,
                    ..page(&image).settings
                };
                let page = Page {
                    settings,
                    ..page(&image)
                };
                session.print_page(&page).unwrap().without_waiting();
            });
            let sent = rig.mock.writes().into_iter();
            let cuts = sent.filter(|w| w.starts_with(b"\x1BiM") || w.starts_with(b"\x1BiA"));
            let cuts: Vec<String> = cuts.flatten().map(|byte| format!("{byte:02X}")).collect();
            assert_eq!(cuts.join(" "), commands, "{name}");
        }
    }
}

#[test]
fn fr_prn_07_reference_high_resolution_before_the_margin() {
    // Ref. 2.1: ESC i M, ESC i K 48 (no chain, high resolution; device test H2), ESC i d.
    let rig = Rig::new();
    let image = label();
    let snapshot = rig.run("PT-P710BT", |session| {
        let page = Page {
            settings: PageSettings {
                auto_cut: AutoCut::EveryPage,
                margin_dots: Some(28),
                high_resolution: true,
                ..page(&image).settings
            },
            ..page(&image)
        };
        session.print_page(&page).unwrap().without_waiting();
    });
    insta::assert_snapshot!(snapshot);
}

/// The `ESC i K` commands sent for one page.
fn advanced_modes(name: &str, page: &Page<'_>) -> Vec<Vec<u8>> {
    let rig = Rig::new();
    rig.run(name, |session| {
        session.print_page(page).unwrap().without_waiting();
    });
    let sent = rig.mock.written();
    sent.windows(5)
        .filter(|w| w.starts_with(&[0x1B, 0x69, 0x4B]))
        .map(|w| {
            // The chain command of DM models has 5 bytes (FR-PRN-02 step 8).
            let length = if w == [0x1B, 0x69, 0x4B, 0x00, 0x00] {
                5
            } else {
                4
            };
            w[..length].to_vec()
        })
        .collect()
}

#[test]
fn fr_prn_07_chain_bit() {
    let image = label();
    for (name, chain, expected) in [
        ("PT-P710BT", false, vec![vec![0x1B, 0x69, 0x4B, 0x48]]),
        ("PT-P710BT", true, vec![vec![0x1B, 0x69, 0x4B, 0x40]]),
        // DM model: ESC i K replaces the 5-byte chain command.
        ("PT-E560BT", true, vec![vec![0x1B, 0x69, 0x4B, 0x40]]),
        ("PT-E560BT", false, vec![vec![0x1B, 0x69, 0x4B, 0x48]]),
        ("PT-P900", false, vec![vec![0x1B, 0x69, 0x4B, 0x48]]),
    ] {
        let page = Page {
            continued: chain,
            settings: PageSettings {
                chain,
                high_resolution: true,
                ..page(&image).settings
            },
            ..page(&image)
        };
        assert_eq!(
            advanced_modes(name, &page),
            expected,
            "{name} chain {chain}"
        );
    }
    // Without high resolution: reference models get ESC i K too (Q-255), DM models their chain
    // command, others none.
    let page = Page {
        continued: true,
        settings: PageSettings {
            chain: true,
            ..page(&image).settings
        },
        ..page(&image)
    };
    assert_eq!(
        advanced_modes("PT-P710BT", &page),
        vec![vec![0x1B, 0x69, 0x4B, 0x00]]
    );
    assert_eq!(advanced_modes("PT-P900", &page), Vec::<Vec<u8>>::new());
    assert_eq!(
        advanced_modes("PT-E560BT", &page),
        vec![vec![0x1B, 0x69, 0x4B, 0x00, 0x00]]
    );
}

#[test]
fn fr_prn_05_default_margin() {
    // Ref. 2.1, 2.3.3: 14 dots in every page of the reference models; none with high resolution
    // (Q-255 (2)) and for the other models.
    let image = label();
    for (name, high_resolution, margin_dots, expected) in [
        ("PT-P710BT", false, None, Some([0x0E, 0x00])),
        ("PT-P750W", false, None, Some([0x0E, 0x00])),
        ("PT-P710BT", false, Some(60), Some([0x3C, 0x00])),
        ("PT-P710BT", true, None, None),
        ("PT-P710BT", true, Some(28), Some([0x1C, 0x00])),
        ("PT-P700", false, None, None),
        ("PT-P900", false, Some(60), None),
    ] {
        let rig = Rig::new();
        rig.run(name, |session| {
            let page = Page {
                settings: PageSettings {
                    high_resolution,
                    margin_dots,
                    ..page(&image).settings
                },
                ..page(&image)
            };
            session.print_page(&page).unwrap().without_waiting();
        });
        let sent = rig.mock.writes().into_iter();
        let margins: Vec<_> = sent.filter(|w| w.starts_with(b"\x1Bid")).collect();
        let expected: Vec<_> = expected
            .map(|[low, high]| vec![0x1B, 0x69, 0x64, low, high])
            .into_iter()
            .collect();
        assert_eq!(
            margins, expected,
            "{name} {high_resolution} {margin_dots:?}"
        );
    }
}

#[test]
fn fr_prn_07_media_type_09_on_laminated_only_models() {
    // Ref-P900, Ref-E5 4 "ESC i z": n2 = 09 for high resolution.
    let image = label();
    for (name, high_resolution, media_type) in [
        ("PT-P900", true, 0x09),
        ("PT-E560BT", true, 0x09),
        ("PT-E560BT", false, 0x00),
    ] {
        let rig = Rig::new();
        rig.run(name, |session| {
            let page = Page {
                settings: PageSettings {
                    high_resolution,
                    ..page(&image).settings
                },
                ..page(&image)
            };
            session.print_page(&page).unwrap().without_waiting();
        });
        let sent = rig.mock.written();
        let at = sent
            .windows(3)
            .position(|w| w == [0x1B, 0x69, 0x7A])
            .expect("ESC i z");
        assert_eq!(sent[at + 4], media_type, "{name} {high_resolution}");
    }
}

/// The printer sends nothing while it prints: a page may take 1 s per 10 mm longer than 30 s.
#[test]
fn fr_sts_02_a_long_page_may_take_longer() {
    for (length, high_resolution, seconds) in
        [(1, false, 30), (7086, false, 130), (14_172, true, 130)]
    {
        let rig = Rig::new();
        rig.mock.respond(fixtures::phase_printing());
        let image = RasterImage::blank(length, 76);
        rig.run("PT-P710BT", |session| {
            let page = page(&image);
            let settings = PageSettings {
                high_resolution,
                ..page.settings
            };
            let printing = session.print_page(&Page { settings, ..page }).unwrap();
            assert_eq!(printing.wait_completed(), Err(PrintError::Timeout));
        });
        let waited = rig.clock.now().as_secs();
        assert!(waited.abs_diff(seconds) <= 1, "{length}: {waited} s");
    }
}
