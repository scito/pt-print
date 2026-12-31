// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests with `CliRunner` (NFR-14): validations V1–V13, V21, V22 with exact
//! messages and exit codes, syntax errors, positional arguments and the order of print commands.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print::args::{Parsed, parse};
use pt_print_core::{
    Arguments, Auto, Ends, FontSetting, FontSize, Job, Length, Platform, Setting, Switch,
};

fn run(args: &[&str]) -> common::Outcome {
    CliRunner::new().invoke(args.iter().copied())
}

/// With settings that apply from their position on (Q-194).
fn run_multi(args: &[&str]) -> common::Outcome {
    CliRunner::new().multi_label().invoke(args.iter().copied())
}

fn arguments(args: &[&str]) -> Arguments {
    let command_line = std::iter::once("pt-print").chain(args.iter().copied());
    match parse(command_line, Platform::Linux).expect("valid command line") {
        Parsed::Run(arguments) => *arguments,
        other => panic!("unexpected {other:?}"),
    }
}

fn text(lines: &[&str]) -> Job {
    Job::Text(lines.iter().map(|&line| line.to_owned()).collect())
}

/// Target of `-w` for tests that only check the exit code.
const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
const NOT_SUPPORTED: &str = "Operation not supported";
const NOT_FOUND: &str = "No P-Touch printer found on USB (remember to put switch to position E)\n";

#[test]
fn v1_force_tape_width_without_write_png() {
    run(&["--force-tape-width", "76", "-t", "x"])
        .assert_validation("Option --write-png or --preview missing", NOT_SUPPORTED);
}

#[test]
fn v2_force_tape_width_with_info() {
    run(&["--force-tape-width", "76", "-w", "x.png", "--info"]).assert_validation(
        "Options --force-tape-width and --info can't be used together",
        NOT_SUPPORTED,
    );
}

#[test]
fn q_93_cut_alone_with_any_option() {
    // No V3 any more: every combination reaches the cut (no printer here).
    for args in [
        &["-C", "--font-size", "3"][..],
        &["-C", "-M"],
        &["-C", "-a", "c"],
        &["-C", "--timeout", "3", "--debug", "-U"],
    ] {
        assert_eq!(run(args).stderr, NOT_FOUND, "{args:?}");
    }
}

#[test]
fn v4_markdown_with_font_file() {
    let message = "Option --markdown requires a font name, not a font file";
    run(&["-m", "--font", "/usr/share/fonts/a.ttf", "-t", "x"]).assert_einval(message);
    run(&["-m", "--code-font", "Mono.OTF", "-t", "x"]).assert_einval(message);
}

#[test]
fn v5_dropped_more_than_four_lines() {
    // M11.1, Q-135: no limit of 4 lines; the command line is valid, the printer is searched
    for args in [
        &["-t", r"1\n2\n3\n4\n5"][..],
        &["-t", r"1\n---\n2\n3\n4"][..],
        &["-t", r"1\n---\n2\n3\n4", "-m"][..],
    ] {
        assert_eq!(run(args).stderr, NOT_FOUND, "{args:?}");
    }
}

#[test]
fn v6_dropped_more_than_seven_entries() {
    let outcome = run(&["-m", "-t", r"1\n-\n2\n-\n3\n-\n4", "-n", "x"]);
    assert_eq!(outcome.stderr, NOT_FOUND);
}

#[test]
fn v7_transports_exclusive() {
    run(&["-U", "-L", "-t", "x"])
        .assert_einval("Options --usb, --bt-address and --lp are mutually exclusive");
    run(&["-B", "EC:79:49:12:34:56", "-U"])
        .assert_einval("Options --usb, --bt-address and --lp are mutually exclusive");
}

#[test]
fn v8_requires_bluetooth() {
    run(&["-N", "2", "-t", "x"]).assert_einval("Option --bt-channel requires --bt-address");
    run(&["--model", "PT-P710BT"]).assert_einval("Option --model requires --bt-address");
}

#[test]
fn v9_requires_lp() {
    run(&["--lp-dpi", "300"]).assert_einval("Option --lp-dpi requires --lp");
    run(&["--lp-width-px", "100"]).assert_einval("Option --lp-width-px requires --lp");
    run(&["--lp-options", "-d x"]).assert_einval("Option --lp-options requires --lp");
}

#[test]
fn v10_not_with_lp() {
    for option in ["--info", "--chain", "--auto-cut"] {
        run(&["-L", option]).assert_einval(&format!("Option {option} can't be used with --lp"));
    }
    run(&["-L", "--timeout", "2"]).assert_einval("Option --timeout can't be used with --lp");
}

#[test]
fn v11_force_tape_width_with_transport() {
    run(&["--force-tape-width", "76", "-w", "x.png", "-U"])
        .assert_einval("Option --force-tape-width can't be used with --usb, --bt-address or --lp");
}

#[test]
fn v12_invalid_bluetooth_address() {
    run(&["-B", "EC:79:49:12:34"]).assert_einval("invalid bluetooth address 'EC:79:49:12:34'");
}

#[test]
fn v13_unknown_model() {
    run(&["-B", "EC:79:49:12:34:56", "--model", "PT-XYZ"])
        .assert_einval("unknown printer model 'PT-XYZ' (see --list-supported)");
}

#[test]
fn v21_margin_range() {
    for margin in ["1", "128", "0", "1.99", "127.01", "13px", "901px"] {
        run(&["--margin", margin, "-t", "x"])
            .assert_einval("Option --margin must be between 2 and 127 mm or 14 and 900 px");
    }
}

#[test]
fn v22_margin_not_with_lp() {
    let message = "Option --margin can't be used with --lp";
    run(&["--margin", "5", "-L", "-t", "x"]).assert_einval(message);
    run(&["--feed", "20", "-L", "-w", "x.png", "-t", "x"]).assert_einval(message);
}

#[test]
fn fr_cli_11_config_and_no_config() {
    run(&["--config", "x.toml", "--no-config"])
        .assert_einval("Options --config and --no-config can't be used together");
}

#[test]
fn fr_cli_10_strict_numbers() {
    for (option, value) in [
        ("--bt-channel", "0"),
        ("--lp-dpi", "x"),
        ("--lp-width-px", "-5"),
        ("--margin", "5in"),
    ] {
        let outcome = run(&[option, value]);
        assert_eq!(
            outcome.stderr,
            format!("pt-print: invalid value for {option}: '{value}'\n")
        );
        assert_eq!(outcome.code, 1);
    }
}

#[test]
fn fr_cli_01_unknown_option_exits_64() {
    let outcome = run(&["--bogus"]);
    assert_eq!(outcome.code, 64);
    assert!(
        outcome.stderr.starts_with("pt-print: "),
        "{}",
        outcome.stderr
    );
    assert!(
        outcome
            .stderr
            .ends_with("Try 'pt-print --help' or 'pt-print --usage' for more information.\n")
    );
    assert_eq!(run(&["-t"]).code, 64, "missing value");
    assert_eq!(run(&["--no"]).code, 64, "ambiguous abbreviation");
}

#[test]
fn fr_cli_01_positional_arguments_are_text_in_order() {
    let args = arguments(&[
        "Hallo", "-c", "Welt", "-n", "zwei", "-p", "10", "-t", "x", "-p", "2,5", "-p", "30px",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["Hallo"]),
            Job::Cutmark,
            text(&["Welt", "zwei"]),
            Job::Pad(Length::mm(10)),
            text(&["x"]),
            Job::Pad(Length::CentiMm(250)),
            Job::Pad(Length::Px(30)),
        ]
    );
}

#[test]
fn fr_mrk_04_vline_in_order() {
    let line = |px| Job::VLine(Length::Px(px));
    // repeated, and the value only with `=`: `5` stays a text
    let args = arguments(&[
        "A",
        "--vline",
        "--vline",
        "5",
        "--vline=2,5",
        "-p",
        "1",
        "--vline=3px",
        "-n",
        "B",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["A"]),
            line(1),
            line(1),
            text(&["5"]),
            Job::VLine(Length::CentiMm(250)),
            Job::Pad(Length::mm(1)),
            line(3),
            text(&["B"]),
        ]
    );
}

#[test]
fn fr_mrk_04_invalid_values() {
    for value in ["", "x", "-1", "1in", "1.5px"] {
        let outcome = run(&[&format!("--vline={value}")]);
        assert_eq!(outcome.code, 1, "{value}");
        let message = format!("invalid value for --vline: '{value}'");
        assert!(outcome.stderr.contains(&message), "{}", outcome.stderr);
    }
    let outcome = run(&["--vline=0px"]);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome
            .stderr
            .contains("Option --vline must be between 0.1 and 100 mm or 1 and 1000 px"),
        "{}",
        outcome.stderr
    );
}

#[test]
fn fr_cli_01_positional_png_is_an_image_like_capital_i() {
    let image = |path: &str| Job::Image {
        path: path.into(),
        scaled: true,
    };
    let args = arguments(&[
        "logo.png", "-n", "x", "A.PNG", "Raum", "b.Png", "-t", "c.png",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            image("logo.png"),
            text(&["x"]),
            image("A.PNG"),
            text(&["Raum"]),
            image("b.Png"),
            text(&["c.png"]),
        ]
    );
    // -n after a positional image behaves like after -I.
    assert_eq!(
        arguments(&["-I", "logo.png", "-n", "x"]).jobs(),
        vec![image("logo.png"), text(&["x"])]
    );
    // Only the ending counts; also after --.
    assert_eq!(
        arguments(&["png", "x.png.zip", "--", "-.png", ".png"]).jobs(),
        vec![
            text(&["png"]),
            text(&["x.png.zip"]),
            image("-.png"),
            image(".png"),
        ]
    );
}

#[test]
fn fr_cli_01_double_dash() {
    let args = arguments(&["-t", "a", "--", "-5V", "-n"]);
    assert_eq!(
        args.jobs(),
        vec![text(&["a"]), text(&["-5V"]), text(&["-n"])]
    );
}

#[test]
fn fr_cli_01_option_values_may_start_with_dash() {
    let args = arguments(&["-t", "-5V", "-n", "--x"]);
    assert_eq!(args.jobs(), vec![text(&["-5V", "--x"])]);
}

#[test]
fn fr_cli_01_short_forms_and_combined_flags() {
    let args = arguments(&["-tA", "-cM", "--text=B", "-i", "a.png", "-Ib.png", "-c"]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["A"]),
            Job::Cutmark,
            text(&["B"]),
            Job::Image {
                path: "a.png".into(),
                scaled: false
            },
            Job::Image {
                path: "b.png".into(),
                scaled: true
            },
            Job::Cutmark,
        ]
    );
    assert_eq!(args.global.switches.given(Switch::Middlemark), Some(true));
}

#[test]
fn fr_cli_01_abbreviations_and_aliases() {
    let args = arguments(&[
        "--middle",
        "--fontsize",
        "12",
        "--writepng",
        "x.png",
        "--font",
        "F",
    ]);
    assert_eq!(args.global.switches.given(Switch::Middlemark), Some(true));
    assert_eq!(
        args.jobs(),
        [
            Job::Setting(Setting::Font(FontSetting::Size(FontSize::points(12)))),
            Job::Setting(Setting::Font(FontSetting::Font("F".into()))),
        ]
    );
    assert_eq!(args.write_png, Some("x.png".into()));
}

#[test]
fn fr_cli_01_last_global_option_wins() {
    let args = arguments(&["--copies", "2", "--copies", "3"]);
    assert_eq!(args.global.copies, Some(3));
}

#[test]
fn q_91_align_applies_from_its_position() {
    use pt_print_core::Align;
    let args = arguments(&[
        "a", "-n", "b", "-a", "c", "-t", "x", "-n", "y", "z", "--align", "right", "-i", "p.png",
        "-n", "w", "-a", "l",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a", "b"]),
            Job::Setting(Setting::Align(Align::Center)),
            text(&["x", "y"]),
            text(&["z"]),
            Job::Setting(Setting::Align(Align::Right)),
            Job::Image {
                path: "p.png".into(),
                scaled: false
            },
            text(&["w"]),
            Job::Setting(Setting::Align(Align::Left)),
        ]
    );
    // -n after an -a starts a new block when there is no text block to extend.
    assert_eq!(
        arguments(&["-a", "c", "-n", "x"]).jobs(),
        vec![Job::Setting(Setting::Align(Align::Center)), text(&["x"])]
    );
}

#[test]
fn q_212_fonts_apply_from_their_position() {
    let args = arguments(&[
        "--font",
        "A",
        "a",
        "--code-font",
        "M",
        "-s",
        "8",
        "b",
        "--font",
        "B",
        "--font-size",
        "auto",
        "c",
    ]);
    let font = |name: &str| Job::Setting(Setting::Font(FontSetting::Font(name.into())));
    let size = |size| Job::Setting(Setting::Font(FontSetting::Size(size)));
    assert_eq!(
        args.jobs(),
        [
            font("A"),
            text(&["a"]),
            Job::Setting(Setting::Font(FontSetting::CodeFont("M".into()))),
            size(FontSize::points(8)),
            text(&["b"]),
            font("B"),
            size(FontSize::AUTOMATIC),
            text(&["c"]),
        ]
    );
}

#[test]
fn v26_align_inside_a_text_block() {
    let message = "Option --align can't be used between --text and --newline";
    run_multi(&["-t", "a", "-a", "c", "-n", "b"]).assert_einval(message);
    run_multi(&["a", "-a", "c", "-a", "r", "-n", "b"]).assert_einval(message);
}

#[test]
fn fr_txt_07_vertical_options_apply_from_their_position() {
    use pt_print_core::{Length, LineDistribution, LineSpacing, Setting, VAlign};
    let args = arguments(&[
        "a",
        "--valign",
        "top",
        "--line-distribution",
        "stack",
        "-t",
        "b",
        "-n",
        "c",
        "--line-spacing",
        "1,2",
        "--line-gap",
        "3px",
        "d",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::VAlign(VAlign::Top)),
            Job::Setting(Setting::Distribution(LineDistribution::Stack)),
            text(&["b", "c"]),
            Job::Setting(Setting::Spacing(LineSpacing::parse("1.2"))),
            Job::Setting(Setting::Gap(Some(Length::Px(3)))),
            text(&["d"]),
        ]
    );
}

#[test]
fn fr_txt_07_vbox_applies_from_its_position() {
    use pt_print_core::{Setting, VBox};
    let args = arguments(&["a", "--vbox", "measure", "b", "--vbox", "ink", "c"]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::VBox(VBox::Measure)),
            text(&["b"]),
            Job::Setting(Setting::VBox(VBox::Ink)),
            text(&["c"]),
        ]
    );
}

#[test]
fn fr_txt_06_ligatures_apply_from_their_position() {
    // Q-202; FR-CLI-10: abbreviations
    use pt_print_core::{Ligatures, Setting};
    let args = arguments(&["a", "--ligatures", "all", "b", "--ligatures=s", "c"]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::Ligatures(Ligatures::All)),
            text(&["b"]),
            Job::Setting(Setting::Ligatures(Ligatures::Standard)),
            text(&["c"]),
        ]
    );
}

#[test]
fn fr_txt_07_tight_lines_applies_from_its_position() {
    // M11.6: --tight-lines and --no-tight-lines are order-dependent, the last one wins
    use pt_print_core::Setting;
    let args = arguments(&["a", "--tight-lines", "b", "--no-tight-lines", "c"]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::TightLines(true)),
            text(&["b"]),
            Job::Setting(Setting::TightLines(false)),
            text(&["c"]),
        ]
    );
}

#[test]
fn fr_cli_08_limits_apply_from_their_position() {
    // M11.7: order-dependent like -a; `none` is no limit (Q-144 (1))
    use pt_print_core::{FontSize, Length, Setting};
    let args = arguments(&[
        "a",
        "--max-length",
        "300px",
        "--max-font-size",
        "9.5",
        "--min-font-size",
        "6",
        "b",
        "--max-length",
        "none",
        "--max-font-size",
        "none",
        "c",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::MaxLen(Some(Length::Px(300)))),
            Job::Setting(Setting::MaxFontSize(FontSize::parse("9.5"))),
            Job::Setting(Setting::MinFontSize(FontSize::points(6))),
            text(&["b"]),
            Job::Setting(Setting::MaxLen(None)),
            Job::Setting(Setting::MaxFontSize(None)),
            text(&["c"]),
        ]
    );
    assert_eq!(
        arguments(&["--max-length", "1000", "--max-length", "14172px", "x"]).jobs()[..2],
        [
            Job::Setting(Setting::MaxLen(Some(Length::mm(1000)))),
            Job::Setting(Setting::MaxLen(Some(Length::Px(14172)))),
        ]
    );
}

#[test]
fn fr_lay_04_fixed_len_applies_from_its_position() {
    // M11.8: order-dependent like -a; `none` is off (Q-145 (1))
    use pt_print_core::{Length, Setting};
    let args = arguments(&[
        "a",
        "--fixed-length",
        "40",
        "b",
        "--fixed-length",
        "none",
        "c",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::FixedLen(Some(Length::mm(40)))),
            text(&["b"]),
            Job::Setting(Setting::FixedLen(None)),
            text(&["c"]),
        ]
    );
}

#[test]
fn fr_lay_05_wrap_applies_from_its_position() {
    // M11.9: -W/--wrap and --no-wrap are order-dependent, the last one wins
    use pt_print_core::Setting;
    let args = arguments(&["a", "-W", "b", "--no-wrap", "c", "--wrap", "d"]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::Wrap(true)),
            text(&["b"]),
            Job::Setting(Setting::Wrap(false)),
            text(&["c"]),
            Job::Setting(Setting::Wrap(true)),
            text(&["d"]),
        ]
    );
}

#[test]
fn v16_wrap_per_text_block() {
    // Q-146 (1): after the order-dependent options
    for args in [
        &["-W", "x"][..],
        &["--max-length", "30", "a", "--max-length", "none", "-W", "b"],
    ] {
        run_multi(args).assert_einval("Option --wrap requires --max-length or --fixed-length");
    }
    for args in [
        &["-W", "--max-length", "30", "a"][..],
        &["-W", "--fixed-length", "30", "a"],
        &["-W", "-c"],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn v20_markdown_with_wrap() {
    // Q-146 (1): only for a text block to which -W applies
    run_multi(&["-m", "-W", "--max-length", "30", "x"])
        .assert_einval("Option --markdown can't be combined with --wrap");
    let outcome = run_multi(&[
        "-m",
        "-W",
        "--no-wrap",
        "x",
        "-w",
        NULL_DEVICE,
        "--force-tape-width",
        "76",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_lay_06_rotate_applies_from_its_position() {
    // M11.10: -r, --rotate-repeat and --angle are order-dependent (Q-147 (1)); -90 is 270
    use pt_print_core::{Angle, Setting};
    let args = arguments(&[
        "a",
        "-r",
        "--angle",
        "-90",
        "b",
        "--no-rotate",
        "--rotate-repeat",
        "--angle=180",
        "c",
        "--no-rotate-repeat",
        "d",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::Rotate(true)),
            Job::Setting(Setting::Angle(Angle::ThreeQuarters)),
            text(&["b"]),
            Job::Setting(Setting::Rotate(false)),
            Job::Setting(Setting::RotateRepeat(true)),
            Job::Setting(Setting::Angle(Angle::Half)),
            text(&["c"]),
            Job::Setting(Setting::RotateRepeat(false)),
            text(&["d"]),
        ]
    );
    for value in ["0", "45", "360", "-180", "90deg"] {
        let outcome = run(&["-r", "--angle", value, "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --angle: '{value}'\n")
            )
        );
    }
}

#[test]
fn v15_rotate_with_rotate_repeat() {
    // Q-147 (1): per text block, after the order-dependent options
    run_multi(&["-r", "--rotate-repeat", "--max-length", "30", "x"])
        .assert_einval("Options --rotate and --rotate-repeat are mutually exclusive");
    let outcome = run_multi(&[
        "-r",
        "a",
        "--no-rotate",
        "--rotate-repeat",
        "--max-length",
        "30",
        "b",
        "-w",
        NULL_DEVICE,
        "--force-tape-width",
        "76",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn v16_rotate_repeat_without_length() {
    // Q-147 (4): --rotate-repeat needs a length, -r does not
    for args in [
        &["--rotate-repeat", "x"][..],
        &[
            "--rotate-repeat",
            "--fixed-length",
            "30",
            "a",
            "--fixed-length",
            "none",
            "b",
        ],
    ] {
        run_multi(args)
            .assert_einval("Option --rotate-repeat requires --max-length or --fixed-length");
    }
    for args in [
        &["-r", "x"][..],
        &["--rotate-repeat", "--max-length", "30", "x"],
        &["--rotate-repeat", "-c"],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn v18_wrap_with_rotation() {
    // Q-147 (4): per text block
    for args in [
        &["-W", "-r", "--max-length", "30", "x"][..],
        &["-W", "--rotate-repeat", "--max-length", "30", "x"],
    ] {
        run_multi(args).assert_einval("Text wrap is not implemented for rotated text");
    }
    let outcome = run_multi(&[
        "-W",
        "--max-length",
        "30",
        "a",
        "--no-wrap",
        "-r",
        "b",
        "-w",
        NULL_DEVICE,
        "--force-tape-width",
        "76",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_lay_09_vertical_applies_from_its_position() {
    // M12.4: order-dependent like -r (Q-155)
    use pt_print_core::{Length, Setting};
    let args = arguments(&[
        "a",
        "--vertical",
        "--column-gap=2px",
        "b",
        "--column-gap",
        "auto",
        "--no-vertical",
        "c",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            text(&["a"]),
            Job::Setting(Setting::Upright(true)),
            Job::Setting(Setting::ColumnGap(Some(Length::Px(2)))),
            text(&["b"]),
            Job::Setting(Setting::ColumnGap(None)),
            Job::Setting(Setting::Upright(false)),
            text(&["c"]),
        ]
    );
    for value in ["20.01", "301px", "-1", "x"] {
        let outcome = run(&["--vertical", &format!("--column-gap={value}"), "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --column-gap: '{value}'\n")
            )
        );
    }
}

#[test]
fn v36_vertical_with_other_layout_modes() {
    for (args, option) in [
        (&["-r"][..], "rotate"),
        (&["--rotate-repeat", "--max-length", "30"], "rotate-repeat"),
        (&["-W", "--max-length", "30"], "wrap"),
        (&["-F", "--max-length", "30"], "flag"),
        (&["-m"], "markdown"),
        (&["--latex"], "latex"),
        (&["-m", "--latex"], "markdown"),
    ] {
        run_multi(&[args, &["--vertical", "x"]].concat()).assert_einval(&format!(
            "Option --vertical can't be combined with --{option}"
        ));
    }
    // per text block
    let output = ["-w", NULL_DEVICE, "--force-tape-width", "76"];
    let args = ["-r", "a", "--no-rotate", "--vertical", "b"];
    let outcome = run_multi(&[&args[..], &output].concat());
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn v37_column_gap_without_vertical() {
    for args in [
        &["--column-gap", "1", "x"][..],
        &["--vertical", "--no-vertical", "--column-gap", "1", "x"],
    ] {
        run_multi(args).assert_einval("Option --column-gap can only be used with --vertical");
    }
}

#[test]
fn v38_vertical_upside_down() {
    run(&["--vertical", "--angle", "180", "x"])
        .assert_einval("Option --vertical requires --angle 90 or 270");
    for angle in ["90", "270", "-90"] {
        let outcome = run(&[
            "--vertical",
            "--angle",
            angle,
            "x",
            "-w",
            NULL_DEVICE,
            "--force-tape-width",
            "76",
        ]);
        assert_eq!(outcome.code, 0, "{angle}: {outcome:?}");
    }
}

#[test]
fn v33_angle_without_rotation() {
    // Q-147 (1): --angle on the command line needs a rotated text block somewhere
    for args in [&["--angle", "180", "x"][..], &["x", "--angle", "90"]] {
        run_multi(args)
            .assert_einval("Option --angle requires --rotate, --rotate-repeat or --vertical");
    }
    let outcome = run_multi(&[
        "-r",
        "a",
        "--no-rotate",
        "--angle",
        "180",
        "b",
        "-w",
        NULL_DEVICE,
        "--force-tape-width",
        "76",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_lay_08_flag_applies_from_its_position() {
    // M11.11: -F, --fold-marks and --cable-diameter are order-dependent (Q-148 (1))
    use pt_print_core::{Length, Setting};
    let args = arguments(&[
        "-F",
        "--cable-diameter",
        "5",
        "--no-fold-marks",
        "a",
        "--fold-marks",
        "--cable-diameter",
        "none",
        "--no-flag",
        "b",
    ]);
    assert_eq!(
        args.jobs(),
        vec![
            Job::Setting(Setting::Flag(true)),
            Job::Setting(Setting::CableDiameter(Some(Length::mm(5)))),
            Job::Setting(Setting::FoldMarks(false)),
            text(&["a"]),
            Job::Setting(Setting::FoldMarks(true)),
            Job::Setting(Setting::CableDiameter(None)),
            Job::Setting(Setting::Flag(false)),
            text(&["b"]),
        ]
    );
    for value in ["0", "51", "709px", "abc"] {
        let outcome = run(&["-F", "--max-length", "60", "--cable-diameter", value, "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --cable-diameter: '{value}'\n")
            )
        );
    }
}

#[test]
fn v16_v17_v34_flag_per_text_block() {
    // V16, V17, V34 (Q-148 (1)): after the order-dependent options
    for (args, message) in [
        (
            &["-F", "x"][..],
            "Option --flag requires --max-length or --fixed-length",
        ),
        (
            &["-F", "--rotate-repeat", "--max-length", "30", "x"],
            "Option --flag can't be used with --rotate-repeat",
        ),
        (
            &["-r", "--angle", "180", "a", "-F", "--max-length", "30", "b"],
            "Option --angle can't be used with --flag",
        ),
    ] {
        run_multi(args).assert_einval(message);
    }
    for args in [
        &["-F", "--max-length", "30", "x"][..],
        &["-F", "--fixed-length", "30", "-r", "x"],
        &[
            "-F",
            "--max-length",
            "30",
            "a",
            "--no-flag",
            "--rotate-repeat",
            "b",
        ],
        &["-F", "-c"],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn v19_flag_options_without_flag() {
    // Q-148 (1): on the command line, only if no text block is a flag label
    for (args, option) in [
        (&["--cable-diameter", "5", "x"][..], "cable-diameter"),
        (&["x", "--no-fold-marks"], "no-fold-marks"),
        (&["--fold-marks", "x"], "fold-marks"),
    ] {
        run(args).assert_einval(&format!("Option --{option} can only be used with --flag"));
    }
    let outcome = run(&[
        "--cable-diameter",
        "5",
        "a",
        "-F",
        "--max-length",
        "30",
        "b",
        "-w",
        NULL_DEVICE,
        "--force-tape-width",
        "76",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn v32_fixed_len_with_max_len() {
    // Q-145 (3): per text block, after the order-dependent options
    for args in [
        &["--fixed-length", "40", "--max-length", "30", "x"][..],
        &["--max-length", "30", "a", "--fixed-length", "40", "b"],
    ] {
        run_multi(args).assert_einval("--fixed-length cannot be combined with --max-length");
    }
    for args in [
        &[
            "--fixed-length",
            "40",
            "a",
            "--fixed-length",
            "none",
            "--max-length",
            "30",
            "b",
        ][..],
        &["--fixed-length", "40", "--max-length", "30", "-c"],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn v31_min_font_size_above_max_font_size() {
    // Q-144 (3): per text block, after the order-dependent options; also with the default 4
    for (args, message) in [
        (
            &["--min-font-size", "10", "--max-font-size", "9", "x"][..],
            "10 is larger than --max-font-size 9",
        ),
        (
            &["--max-font-size", "3.5", "x"],
            "4 is larger than --max-font-size 3.5",
        ),
        (
            &["--max-font-size", "9", "a", "--min-font-size", "9.5", "b"],
            "9.5 is larger than --max-font-size 9",
        ),
    ] {
        run_multi(args).assert_einval(&format!("--min-font-size {message}"));
    }
    for args in [
        &["--max-font-size", "3", "-c", "--min-font-size", "3", "x"][..],
        &[
            "--min-font-size",
            "10",
            "a",
            "--min-font-size",
            "4",
            "--max-font-size",
            "9",
            "b",
        ],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn v30_tight_lines_with_line_spacing() {
    // Q-143 (4): per text block, after the order-dependent options
    for args in [
        &["--tight-lines", "--line-spacing", "1.2", "x"][..],
        &["--line-gap", "1", "a", "--tight-lines", "b"],
        &["-m", "--tight-lines", "--line-gap", "2px", "x"],
    ] {
        run_multi(args)
            .assert_einval("--tight-lines cannot be combined with --line-spacing or --line-gap");
    }
    for args in [
        &[
            "--tight-lines",
            "a",
            "--no-tight-lines",
            "--line-spacing",
            "1.2",
            "b",
        ][..],
        &[
            "--line-gap",
            "1",
            "a",
            "--line-gap",
            "auto",
            "--tight-lines",
            "b",
        ],
        &["--tight-lines", "--line-gap", "1", "-c"],
    ] {
        let outcome = run_multi(&[args, &["-w", NULL_DEVICE, "--force-tape-width", "76"]].concat());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    }
}

#[test]
fn q_138_auto_values() {
    use pt_print_core::Setting;
    let args = arguments(&["--line-spacing", "auto", "--line-gap", "a", "x"]);
    assert_eq!(
        args.jobs(),
        vec![
            Job::Setting(Setting::Spacing(None)),
            Job::Setting(Setting::Gap(None)),
            text(&["x"]),
        ]
    );
    // not a value of --valign: center is its reset
    let outcome = run(&["--valign", "auto", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "pt-print: invalid value for --valign: 'auto'\n")
    );
}

#[test]
fn fr_txt_07_invalid_values() {
    for (option, value) in [
        ("--valign", "middle"),
        ("--valign", "Top"),
        ("--vbox", "x-height"),
        ("--vbox", "Cap"),
        ("--line-distribution", "spread"),
        ("--line-spacing", "0.49"),
        ("--line-spacing", "5.01"),
        ("--line-spacing", "1.234"),
        ("--line-spacing", "1px"),
        ("--line-gap", "20.01"),
        ("--line-gap", "301px"),
        ("--line-gap", "-1"),
        ("--vmargin", "-1"),
        ("--vmargin", "1:2:3"),
        ("--vmargin", "1:"),
        ("--vmargin", "1in"),
        ("--max-length", "0"),
        ("--max-length", "1000.01"),
        ("--max-length", "14173px"),
        ("--max-length", "0px"),
        ("--max-length", "auto"),
        ("--line-gap", "normal"),
        ("--column-gap", "normal"),
        ("--ligatures", "none"),
        ("--ligatures", "All"),
        ("--fixed-length", "0"),
        ("--fixed-length", "1001"),
        ("--fixed-length", "14173px"),
        ("--fixed-length", "auto"),
        ("--max-font-size", "0"),
        ("--max-font-size", "144.01"),
        ("--max-font-size", "9.255"),
        ("--min-font-size", "none"),
        ("--min-font-size", "0"),
    ] {
        let outcome = run(&[option, value, "-t", "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for {option}: '{value}'\n")
            ),
            "{option} {value}"
        );
    }
}

#[test]
fn q_141_measure_extra_values() {
    let long = "Ä".repeat(101);
    for value in [long.as_str(), "Ä\nÖ"] {
        let outcome = run(&["--measure-extra", value, "-t", "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --measure-extra: '{value}'\n")
            ),
        );
    }
}

#[test]
fn v26_vertical_options_inside_a_text_block() {
    // M11.2: the first option after the block is named
    for (args, option) in [
        (&["-t", "a", "--valign", "top", "-n", "b"][..], "valign"),
        (&["-t", "a", "--vbox", "cap", "-n", "b"], "vbox"),
        (&["-t", "a", "--vmargin", "1", "-n", "b"], "vmargin"),
        (&["-t", "a", "--row-gap", "1", "-n", "b"], "row-gap"),
        (&["-t", "a", "--tight-lines", "-n", "b"], "tight-lines"),
        (&["-t", "a", "--max-length", "20", "-n", "b"], "max-length"),
        (
            &["-t", "a", "--fixed-length", "none", "-n", "b"],
            "fixed-length",
        ),
        (&["-t", "a", "-W", "-n", "b"], "wrap"),
        (&["-t", "a", "--no-wrap", "-n", "b"], "no-wrap"),
        (&["-t", "a", "-r", "-n", "b"], "rotate"),
        (&["-t", "a", "--no-rotate", "-n", "b"], "no-rotate"),
        (&["-t", "a", "--rotate-repeat", "-n", "b"], "rotate-repeat"),
        (
            &["-t", "a", "--no-rotate-repeat", "-n", "b"],
            "no-rotate-repeat",
        ),
        (&["-t", "a", "--angle", "180", "-n", "b"], "angle"),
        (&["-t", "a", "-F", "-n", "b"], "flag"),
        (&["-t", "a", "--no-flag", "-n", "b"], "no-flag"),
        (&["-t", "a", "--invert", "-n", "b"], "invert"),
        (&["-t", "a", "--no-invert", "-n", "b"], "no-invert"),
        (&["-t", "a", "--frame", "-n", "b"], "frame"),
        (&["-t", "a", "--no-frame", "-n", "b"], "no-frame"),
        (
            &["-t", "a", "--frame-stroke", "1", "-n", "b"],
            "frame-stroke",
        ),
        (&["-t", "a", "--vertical", "-n", "b"], "vertical"),
        (&["-t", "a", "--no-vertical", "-n", "b"], "no-vertical"),
        (&["-t", "a", "--column-gap", "1", "-n", "b"], "column-gap"),
        (&["-t", "a", "--ligatures", "all", "-n", "b"], "ligatures"),
        // the options of the font apply from this line on (Q-214), but do not hide another one
        (
            &["-t", "a", "-s", "8", "--font", "X", "-a", "c", "-n", "b"],
            "align",
        ),
        (&["-t", "a", "--fold-marks", "-n", "b"], "fold-marks"),
        (&["-t", "a", "--no-fold-marks", "-n", "b"], "no-fold-marks"),
        (
            &["-t", "a", "--cable-diameter", "5", "-n", "b"],
            "cable-diameter",
        ),
        (
            &["-t", "a", "--max-font-size", "none", "-n", "b"],
            "max-font-size",
        ),
        (
            &["-t", "a", "--min-font-size", "6", "-n", "b"],
            "min-font-size",
        ),
        (
            &["-t", "a", "--no-tight-lines", "-n", "b"],
            "no-tight-lines",
        ),
        (&["a", "--line-gap", "1", "-a", "c", "-n", "b"], "line-gap"),
        (&["a", "-a", "c", "--line-spacing", "2", "-n", "b"], "align"),
        (
            &["a", "--line-distribution", "stack", "-n", "b"],
            "line-distribution",
        ),
    ] {
        run_multi(args).assert_einval(&format!(
            "Option --{option} can't be used between --text and --newline"
        ));
    }
}

#[test]
fn fr_cfg_03_switch_and_no_switch_last_wins() {
    assert_eq!(
        arguments(&["-m", "--no-markdown"])
            .global
            .switches
            .given(Switch::Markdown),
        Some(false)
    );
    assert_eq!(
        arguments(&["--no-markdown", "-m"])
            .global
            .switches
            .given(Switch::Markdown),
        Some(true)
    );
    assert_eq!(
        arguments(&["-t", "x"])
            .global
            .switches
            .given(Switch::Markdown),
        None
    );
}

#[test]
fn fr_cli_02_font_size_with_decimals() {
    // M9.11, Q-129: `.` or `,`, up to two decimal places, 0 or 0.01–144
    for (value, size) in [
        ("8.5", FontSize::centi_points(850)),
        ("8,25", FontSize::centi_points(825)),
        ("0.01", FontSize::centi_points(1)),
        ("144", FontSize::MAX),
    ] {
        let args = arguments(&["--font-size", value, "-t", "x"]);
        assert_eq!(
            args.jobs().first(),
            Some(&Job::Setting(Setting::Font(FontSetting::Size(size)))),
            "{value}"
        );
    }
}

#[test]
fn fr_cli_02_strict_numbers() {
    // No strtol any more (Q-96): invalid values and values out of range are an error.
    for (option, value) in [
        ("--font-size", "12pt"),
        ("--font-size", "-3"),
        ("--font-size", "8.555"),
        ("--font-size", "8."),
        ("--font-size", "144.01"),
        ("--font-size", "8 "),
        // the value as given (D4)
        ("--copies", "00"),
        ("--text-threshold", "0101"),
        ("--image-threshold", "0101"),
        ("--copies", "0"),
        ("--copies", "+2"),
        ("--copies", "abc"),
        ("--timeout", "-1"),
        ("--timeout", " 1"),
        ("--force-tape-width", "0"),
        ("--force-tape-width", "76px"),
        // Q-249
        ("--force-tape-width", "1001"),
        ("--force-tape-width", "4294967295"),
        ("--lp-width-px", "0"),
        ("--lp-width-px", "2401"),
        ("--lp-width-px", "4294967295"),
        ("--lp-dpi", "0"),
        ("--lp-dpi", "2401"),
        ("--lp-dpi", "4294967295"),
    ] {
        let outcome = run(&[option, value]);
        assert_eq!(
            outcome.stderr,
            format!("pt-print: invalid value for {option}: '{value}'\n"),
            "{option} {value}"
        );
        assert_eq!(outcome.code, 1);
    }
    let args = arguments(&[
        "--font-size",
        "0",
        "--copies",
        "2",
        "--timeout",
        "0",
        "-t",
        "x",
    ]);
    assert_eq!(
        (args.jobs().first(), args.global.copies, args.global.timeout),
        (
            Some(&Job::Setting(Setting::Font(FontSetting::Size(
                FontSize::AUTOMATIC
            )))),
            Some(2),
            Some(Auto::Fixed(0))
        )
    );
}

#[test]
fn q_187_abbreviated_words() {
    for (option, short, long) in [
        ("--align", "r", "right"),
        ("--valign", "t", "top"),
        ("--line-distribution", "ev", "evenly"),
        ("--vbox", "c", "cap"),
        ("--max-length", "n", "none"),
        ("--fixed-length", "no", "none"),
        ("--max-font-size", "n", "none"),
        ("--line-spacing", "a", "auto"),
        ("--draw-viewbox", "n", "none"),
        ("--pad", "1.5cm", "15"),
        ("--vmargin", "0.1cm:2mm", "1:2"),
    ] {
        let jobs = |value| arguments(&[option, value, "-t", "x"]).jobs();
        assert_eq!(jobs(short), jobs(long), "{option} {short}");
    }
    let frame = |value: &str| arguments(&[&format!("--frame={value}"), "x"]).jobs();
    assert_eq!(frame("r"), frame("round"));
    // a whole word wins over the longer one it starts
    assert_ne!(frame("thick-thin"), frame("thick-thin-round"));
    for value in ["low", "l", "L", "LOW"] {
        let args = arguments(&["--qr-ecc", value, "x"]);
        assert_eq!(args.global.qr_ecc, Some(pt_print_core::QrEcc::L), "{value}");
    }
    // ambiguous (Q-188 (2)), empty, unknown, or `auto` as one of two values (Q-188 (4))
    for (option, value) in [
        ("--frame", "d"),
        ("--frame", "thick"),
        ("--align", ""),
        ("--align", "L"),
        ("--font-size", ""),
        ("--font-size", "none"),
        ("--timeout", "x"),
        ("--margin", "auto:5"),
        ("--feed", "auto"),
    ] {
        let outcome = run(&[&format!("{option}={value}"), "-t", "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!(
                    "pt-print: invalid value for {option}: '{value}'
"
                )
            )
        );
    }
}

/// FR-CFG-03: for every switch the command line wins, then the file counts, else it is off.
#[test]
fn fr_cfg_03_the_command_line_wins_for_every_switch() {
    use pt_print_core::{parse_config, resolve};
    for switch in Switch::ALL.iter().copied() {
        let on = switch.option();
        let off = on.switched_off().unwrap();
        for in_file in [None, Some(false), Some(true)] {
            let file = in_file.map_or(String::new(), |value| format!("{} = {value}", on.long()));
            let file = parse_config("c.toml".as_ref(), &file, Platform::Linux).unwrap();
            for given in [None, Some(false), Some(true)] {
                let option = given.map(|given| if given { on } else { off }.to_string());
                let args: Vec<&str> = option.as_deref().into_iter().chain(["x"]).collect();
                let request = resolve(&arguments(&args), &file).unwrap();
                let expected = given.or(in_file).unwrap_or(false);
                let result = request.settings.switches.is_on(switch);
                assert_eq!(result, expected, "{in_file:?} {args:?}");
            }
        }
    }
}

/// The value of the command line, `auto` included, replaces the one of the file (Q-187 (3)).
#[test]
fn q_187_auto_and_none_replace_the_configuration() {
    use pt_print_core::{ConfigValues, GlobalOptions, resolve};
    let mut config = ConfigValues {
        global: GlobalOptions {
            text_threshold: Some(Auto::Fixed(60)),
            margin: Some(Auto::Fixed(Ends::both(Length::mm(5)))),
            timeout: Some(Auto::Fixed(7)),
            cut_every: Some(2),
            ..GlobalOptions::default()
        },
        ..ConfigValues::default()
    };
    config.job.fonts.size = FontSize::points(8);
    let settings = |args: &[&str]| resolve(&arguments(args), &config).unwrap().settings;
    let file = settings(&["x"]);
    assert_eq!((file.text_threshold, file.timeout), (Some(60), Some(7)));
    assert_eq!(file.margin, Some(Ends::both(Length::mm(5))));
    let own = settings(&[
        "--text-threshold=auto",
        "--margin=a",
        "--timeout=auto",
        "--cut-every=none",
        "x",
    ]);
    // --font-size stands before the text and so replaces the value of the file (Q-212)
    let request = resolve(&arguments(&["x", "--font-size=a"]), &config).unwrap();
    assert_eq!(
        request.sections,
        [vec![
            Job::Setting(Setting::Font(FontSetting::Size(FontSize::AUTOMATIC))),
            text(&["x"])
        ]]
    );
    assert_eq!(
        (own.text_threshold, own.margin, own.timeout),
        (None, None, None)
    );
    assert_eq!(own.cut_every, 0);
    assert_eq!(settings(&["--timeout", "n", "x"]).timeout, Some(0));
    // the later one of --margin and --feed wins
    assert_eq!(
        settings(&["--margin", "auto", "--feed", "20", "x"]).margin,
        Some(Ends::both(Length::Px(20)))
    );
    assert_eq!(
        settings(&["--feed", "20", "--margin", "auto", "x"]).margin,
        None
    );
}

#[test]
fn v29_font_margin_removed() {
    for option in ["--font-margin", "--fontmargin"] {
        run(&[option, "3", "-t", "x"])
            .assert_einval("Option --font-margin was removed, use --vmargin");
    }
}

#[test]
fn fr_cli_13_pad_and_margin_values() {
    // No strtol any more for -p (Q-94): invalid values are an error.
    for (option, value) in [
        ("-p", "abc"),
        ("--pad", "2.555"),
        ("--pad", "-3"),
        ("--pad", "2.5px"),
        ("--margin", "5in"),
        ("--margin", "-3"),
        ("--margin", "2 mm"),
        ("--margin", "2:"),
        ("--margin", "2:3:4"),
    ] {
        let outcome = run(&[option, value]);
        let long = if option == "-p" { "--pad" } else { option };
        assert_eq!(
            outcome.stderr,
            format!("pt-print: invalid value for {long}: '{value}'\n"),
            "{value}"
        );
        assert_eq!(outcome.code, 1);
    }
    let args = arguments(&["--margin", "2,25", "-t", "x"]);
    assert_eq!(
        args.global.margin,
        Some(Auto::Fixed(Ends::both(Length::CentiMm(225))))
    );
    // Q-142: two values
    let args = arguments(&["--margin", "3mm:14px", "-t", "x"]);
    assert_eq!(
        args.global.margin,
        Some(Auto::Fixed(Ends {
            first: Length::mm(3),
            second: Length::Px(14)
        }))
    );
}

#[test]
fn v27_pad_range() {
    for pad in ["0", "0.09", "100.01", "0px", "1001px"] {
        run(&["-p", pad])
            .assert_einval("Option --pad must be between 0.1 and 100 mm or 1 and 1000 px");
    }
}

#[test]
fn q_96_unknown_alignment_is_an_error() {
    let outcome = run(&["-a", "middle", "-t", "x"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (1, "", "pt-print: invalid value for --align: 'middle'\n")
    );
}

#[test]
fn fr_cli_05_list_supported_has_precedence() {
    let outcome = run(&["-U", "-L", "--list-supported"]);
    assert_eq!(outcome.code, 0);
    assert!(
        outcome
            .stdout
            .starts_with("Supported printers (some might have quirks)\nPT-9200DX\t")
    );
    assert!(outcome.stdout.contains("PT-P710BT"));
    assert!(!outcome.stdout.contains("PLite"));
    assert!(outcome.stdout.ends_with('\n'));
}

/// FR-CLI-05: of several lists the first one in this order is shown, wherever its option is;
/// `--usage` comes after them.
#[test]
fn fr_cli_05_one_of_several_lists() {
    let order = [
        "--list-supported",
        "--list-symbols",
        "--list-fonts",
        "--list-connected-usb",
        "--list-ports",
        "--list-bluetooth",
        "--usage",
    ];
    for platform in [Platform::Linux, Platform::Windows] {
        let shown = |args: &[&str]| {
            let runner = CliRunner::new().platform(platform);
            let outcome = runner.invoke(args.iter().copied());
            (outcome.code, outcome.stdout, outcome.stderr)
        };
        for (place, first) in order.iter().enumerate() {
            let alone = shown(&[first]);
            for second in &order[place + 1..] {
                assert_ne!(alone, shown(&[second]), "{first} {second}");
                assert_eq!(alone, shown(&[second, first]), "{first} {second}");
            }
        }
    }
    // V58 before V25, and the version before both
    let runner = CliRunner::new().platform(Platform::Linux);
    let outcome = runner.invoke(["--list-ports", "-q", "-v"]);
    outcome.assert_einval("Options --quiet and --verbose can't be used together");
    let outcome = runner.invoke(["--list-ports", "-q", "-v", "--version"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_inf_03_list_symbols() {
    // Q-221: before all validations; every word has to match
    let outcome = run(&["-U", "-L", "--list-symbols", "battery"]);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.stdout,
        "🔋\t\\u{1F50B}\tbattery\tObjects\n🪫\t\\u{1FAAB}\tlow battery\tObjects\n"
    );
    let low = "🪫\t\\u{1FAAB}\tlow battery\tObjects\n";
    for args in [
        &["--list-symbols", "low", "battery", "-q"][..],
        &["--list-symbols", "low battery"],
        &["--list-symbols=Low Batt"],
    ] {
        assert_eq!(run(args).stdout, low, "{args:?}");
    }
    let marks = run(&["--list-symbols", "check marks and crosses"]).stdout;
    assert!(
        marks.starts_with("☐\t\\u2610\tballot box\tCheck marks and crosses\n"),
        "{marks}"
    );
    assert_eq!(marks.lines().count(), 12);

    for args in [&["--list-symbols"][..], &["--list-symbols", ""]] {
        let groups = run(args);
        assert_eq!(groups.code, 0);
        assert!(
            groups
                .stdout
                .starts_with("Groups of built-in symbols\n   12  Check marks and crosses\n"),
            "{groups:?}"
        );
    }

    // Q-235: all symbols with -f, which changes nothing with a word
    for args in [&["--list-symbols", "-f"][..], &["-f", "--list-symbols", ""]] {
        let all = run(args);
        assert_eq!(all.code, 0);
        assert!(all.stdout.starts_with(&marks), "{args:?}");
        assert_eq!(all.stdout.lines().count(), 2338);
    }
    assert_eq!(run(&["--list-symbols", "low battery", "-f"]).stdout, low);

    let nothing = run(&["--list-symbols", "Strom", "x"]);
    assert_eq!(nothing.code, 1);
    assert_eq!(nothing.stderr, "no symbol found for 'Strom x'\n");
    assert_eq!(nothing.stdout, "");
}

#[test]
fn fr_ext_19_version_verbose() {
    // -v before or after -V, also in one cluster
    let plain = run(&["-V"]).stdout;
    assert_eq!(plain.lines().count(), 1, "{plain}");
    for args in [&["-V", "-v"][..], &["-v", "--version"], &["-Vv"]] {
        let outcome = CliRunner::new()
            .config_path("/home/x/.config/pt-print/config.toml")
            .invoke(args.iter().copied());
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        let lines: Vec<&str> = outcome.stdout.lines().collect();
        assert_eq!(lines[0], plain.trim_end());
        let keys: Vec<&str> = lines[1..]
            .iter()
            .map(|line| line.split(": ").next().unwrap())
            .collect();
        assert_eq!(
            keys,
            [
                "commit",
                "target",
                "rustc",
                "fonts",
                "unicode",
                "config file"
            ]
        );
        // `<hash> (<date>)`; `unknown` without Git and outside a source archive (Q-254)
        let commit = lines[1].strip_prefix("commit: ").unwrap();
        if commit != "unknown" {
            let (hash, date) = commit.split_once(' ').unwrap();
            assert!(hash.len() >= 40, "{commit}");
            assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{commit}");
            assert_eq!(date.len(), "(2026-12-31)".len(), "{commit}");
        }
        assert!(
            lines[4].starts_with("fonts: Roboto 3.016, Roboto Mono "),
            "{}",
            lines[4]
        );
        assert_eq!(
            lines[6],
            "config file: /home/x/.config/pt-print/config.toml"
        );
    }
    // without a home directory
    let outcome = run(&["-V", "-v"]);
    assert!(
        outcome
            .stdout
            .ends_with("config file: unknown, no home directory\n"),
        "{}",
        outcome.stdout
    );
    // -h comes first, a syntax error too (-V is executed after parsing)
    assert!(run(&["-V", "-h"]).stdout.contains("Usage:"));
    assert_eq!(run(&["-V", "--bogus"]).code, 64);
}

#[test]
fn fr_inf_02_verbose() {
    // FR-EXT-19: one line per model with its properties, no P-Lite entries
    let outcome = run(&["--list-supported", "-v"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    let lines: Vec<&str> = outcome.stdout.lines().collect();
    assert_eq!(lines[0], "Supported printers (some might have quirks)");
    assert_eq!(lines.len(), 29, "{}", outcome.stdout);
    assert!(!outcome.stdout.contains("PLite"));
    assert!(
        lines
            .iter()
            .all(|line| line.split('\t').count() == 6 || line == &lines[0])
    );
    for line in [
        "PT-P710BT\t04f9:20af\t180 dpi\t128 px\tminimum 20.6 mm\t--auto-cut, \
         --high-resolution, --compress, --compensate-cut, --margin",
        "PT-P900\t04f9:2083\t360 dpi\t560 px\tminimum 25.0 mm\t--auto-cut, --halfcut, \
         --high-resolution (laminated)",
        "PT-E550W\t04f9:2060\t180 dpi\t128 px\tminimum 20.6 mm\tunsupported",
        "PT-1230PC\t04f9:202c\t180 dpi\t128 px\t-\t-",
    ] {
        assert!(lines.contains(&line), "{line}\n{}", outcome.stdout);
    }
    // the same order as without -v
    let plain = run(&["--list-supported"]).stdout;
    let names: Vec<&str> = plain
        .lines()
        .skip(1)
        .flat_map(str::split_whitespace)
        .collect();
    let verbose: Vec<&str> = lines[1..]
        .iter()
        .map(|line| line.split('\t').next().unwrap())
        .collect();
    assert_eq!(names, verbose);
}

#[test]
fn fr_inf_03_verbose() {
    // Q-235: the search words, "-" without any
    for args in [
        &["--list-symbols", "battery", "-v"][..],
        &["--verbose", "--list-symbols", "battery"],
    ] {
        assert_eq!(
            run(args).stdout,
            "🔋\t\\u{1F50B}\tbattery\tObjects\t-\n\
             🪫\t\\u{1FAAB}\tlow battery\tObjects\tbattery, drained, electronic, energy, low, \
             power\n",
            "{args:?}"
        );
    }
    // no effect anywhere else, without a message
    for args in [
        &["--list-symbols"][..],
        &["--tape-width", "12"],
        &["--pad", "x"],
    ] {
        let verbose = run(&[args, &["-v"]].concat());
        let plain = run(args);
        assert_eq!(
            (verbose.code, verbose.stdout, verbose.stderr),
            (plain.code, plain.stdout, plain.stderr),
            "{args:?}"
        );
    }
}

/// The first column of a list.
fn names(list: &str) -> Vec<&str> {
    let names = list.lines().map(|line| line.split('\t').next());
    names.map(Option::unwrap).collect()
}

#[test]
fn fr_ext_13_list_fonts() {
    // Q-229: before all validations; every word anywhere in the name
    let outcome = run(&["-U", "-L", "--list-fonts", "ROBOTO"]);
    assert_eq!(outcome.code, 0);
    // Q-235, Q-236: name, characters, group, widths, weights, source
    let line = |start: &str| {
        let line = outcome.stdout.lines().find(|line| line.starts_with(start));
        line.unwrap().split('\t').collect::<Vec<_>>()
    };
    assert_eq!(names(&outcome.stdout), ["Roboto", "Roboto Mono"]);
    let roboto = line("Roboto\t");
    assert_eq!((roboto[3], roboto[5]), ("proportional", "installed"));
    assert_eq!(roboto[4], "regular,bold,italic");
    assert!(roboto[1].starts_with("latin,greek,cyrillic"), "{roboto:?}");
    assert_eq!(roboto.len(), 6);
    assert_eq!(line("Roboto Mono\t")[3], "mono");
    assert_eq!(outcome.stderr, "");
    for args in [
        &["--list-fonts", "mono", "robo", "-q"][..],
        &["--list-fonts=boto mono"],
    ] {
        assert_eq!(names(&run(args).stdout), ["Roboto Mono"], "{args:?}");
    }
    let all = run(&["--list-fonts"]);
    assert_eq!(all.code, 0);
    let found = names(&all.stdout);
    assert!(found.ends_with(&["Roboto", "Roboto Mono"]), "{found:?}");
    // the families of the test fonts have no members with names of their own
    assert_eq!(run(&["--list-fonts", "-f"]).stdout, all.stdout);
    // the file with -v
    let verbose = run(&["--list-fonts", "roboto mono", "-v"]).stdout;
    let file = verbose.trim_end().rsplit('\t').next().unwrap();
    assert!(file.ends_with("RobotoMono-Regular.ttf"), "{verbose}");

    // Q-235: filters
    for (words, expected) in [
        (&["robo", ":mono"][..], &["Roboto Mono"][..]),
        (&["robo :Proportional", ":bold"], &["Roboto"]),
        (&[":dingbats", ":emoji"], &["Noto Emoji"]),
        (
            &[":emoji,cyrillic", ":regular"],
            &["Noto Emoji", "Roboto", "Roboto Mono"],
        ),
        (&[":chars=Ä🔋,"], &[]),
        (&["noto", ":chars=🔋"], &["Noto Emoji"]),
        (&[r":chars=\u03a9ß", ":mono"], &["Roboto Mono"]),
    ] {
        let found = run(&[&["--list-fonts"], words].concat());
        assert_eq!(names(&found.stdout), expected, "{words:?}");
        assert_eq!(found.code, u8::from(expected.is_empty()), "{words:?}");
    }
    let thai = run(&["--list-fonts", "Roboto", ":thai,lao"]);
    assert_eq!(thai.stderr, "no font found for 'Roboto :thai,lao'\n");
    let unknown = run(&["--list-fonts", ":mono,wide"]);
    assert_eq!((unknown.code, unknown.stdout.as_str()), (1, ""));
    let start = "pt-print: unknown property ':wide' for --list-fonts, use :latin, :greek, ";
    assert!(unknown.stderr.starts_with(start), "{unknown:?}");

    let nothing = run(&["--list-fonts", "Comic", "x"]);
    assert_eq!(nothing.code, 1);
    assert_eq!(nothing.stderr, "no font found for 'Comic x'\n");
    assert_eq!(nothing.stdout, "");
}

#[test]
fn fr_cli_05_help_usage_version() {
    let help = run(&["--help", "--bogus-is-ignored-after-help"]);
    assert_eq!(help.code, 0);
    assert!(
        help.stdout.contains(
            "pt-print is a command line tool to print labels on Brother P-Touch printers."
        )
    );
    assert!(help.stdout.contains("config.toml"));
    assert!(help.stdout.contains(r"pt-print -t $'foo\nbar\nbaz'"));
    let usage = run(&["--usage"]);
    assert_eq!(usage.code, 0);
    assert!(usage.stdout.contains("pt-print"));
    let version = run(&["-V"]);
    assert_eq!(version.code, 0);
    assert!(
        version.stdout.starts_with("pt-print "),
        "{}",
        version.stdout
    );
}

#[test]
fn v40_stdin_only_once() {
    for args in [
        ["-I", "-", "--text-file", "-"],
        ["-i", "-", "-I", "-"],
        ["--text-file", "-", "--text-file", "-"],
        ["-I", "-", "--", "-"],
        ["-a", "l", "-", "-"],
    ] {
        run(&args).assert_einval("standard input can only be read once");
    }
}

/// The positional `-` does not wait for input from a terminal (Q-178).
#[test]
fn v41_stdin_is_a_terminal() {
    let terminal = CliRunner::new().terminal(true);
    terminal
        .invoke(["-"])
        .assert_einval("standard input is a terminal, use -t - to print a dash");
    let args = ["--force-tape-width", "76", "-w", "/no/such/dir/x.png"];
    let dash = terminal.invoke(args.into_iter().chain(["-t", "-"]));
    assert!(!dash.stderr.contains("terminal"), "{dash:?}");
}

/// Text files by their ending, in any case; `--text-file` is never Markdown (Q-178).
#[test]
fn fr_cli_01_positional_text_files() {
    use pt_print_core::TextFileKind::{Detect, Markdown, Text};
    let files = |args: &[&str]| -> Vec<_> {
        let entries = arguments(args).entries;
        entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| Some((index, entry.file()?)))
            .map(|(index, file)| (index, file.path.to_str().unwrap().to_owned(), file.kind))
            .collect()
    };
    let file = |job, path: &str, kind| (job, path.to_owned(), kind);
    assert_eq!(
        files(&[
            "a.txt",
            "A",
            "b.TXT",
            "c.Md",
            "-",
            "--text-file",
            "d.md",
            "-t",
            "e.md"
        ]),
        [
            file(0, "a.txt", Text),
            file(2, "b.TXT", Text),
            file(3, "c.Md", Markdown),
            file(4, "-", Detect),
            file(5, "d.md", Text),
        ]
    );
    for ending in ["markdown", "mdown", "mdwn", "mkd", "mkdn", "mkdown"] {
        let name = format!("a.{ending}");
        assert_eq!(files(&[&name]), [file(0, &name, Markdown)]);
    }
    for text in ["txt", "md", "a.txt.", "a.txt b", "1.5", "--text=-"] {
        assert_eq!(files(&[text]), [], "{text}");
    }
}

/// The help of `-i`, `-I` and `--text-file` mentions `-` for stdin (FR-IMG-03, FR-TXT-08).
#[test]
fn fr_img_03_help_mentions_stdin() {
    let help = run(&["-h"]).stdout;
    let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        words.matches("; - reads it from stdin").count(),
        3,
        "{help}"
    );
}

/// The groups of `--help` follow the way to the label, on every platform (Q-159).
#[test]
fn fr_cli_05_help_groups() {
    for platform in Platform::ALL {
        let outcome = CliRunner::new().platform(platform).invoke(["--help"]);
        let groups: Vec<&str> = outcome
            .stdout
            .lines()
            .take_while(|line| !line.starts_with("Configuration file:"))
            .filter(|line| !line.starts_with(' '))
            .filter_map(|line| line.strip_suffix(':'))
            .collect();
        assert_eq!(
            groups,
            [
                "content (printed in the order given)",
                "text format",
                "text layout (for all texts, with --multi-label for the following ones)",
                "label",
                "printing and cutting",
                "output and preview",
                "printer connection",
                "configuration",
                "information and messages",
            ],
            "{platform:?}"
        );
    }
}

/// `--feed` (C name) works but is not in the help (Q-205).
#[test]
fn fr_cli_05_help_without_feed() {
    for platform in Platform::ALL {
        for option in ["-h", "--help"] {
            let help = CliRunner::new().platform(platform).invoke([option]).stdout;
            assert!(!help.contains("--feed"), "{help}");
            assert!(help.contains("--margin <length>"), "{help}");
        }
    }
}

#[test]
fn fr_cli_05_help_wins_over_validation() {
    assert_eq!(run(&["-U", "-L", "-h"]).code, 0);
}

#[test]
fn nfr_07_readme_lists_the_supported_printers() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md"))
        .expect("README.md");
    let list = run(&["--list-supported"]).stdout;
    assert!(
        readme.contains(list.trim_end()),
        "README is out of date:\n{list}"
    );
}
